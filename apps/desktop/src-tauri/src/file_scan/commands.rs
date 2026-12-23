use super::{drives, file_actions, model::*, scan, FileScanState};
use crate::{
    organizing::{perform, ApiError},
    AppDiagnostics,
};
use filepilot_safe_file_ops::snapshot_file;
use filepilot_storage::{Database, NewOperation};
use std::{collections::HashSet, path::PathBuf};
use tauri::{AppHandle, Emitter, State};

pub const FILE_SCAN_EVENT: &str = "file-scan-progress";

#[tauri::command]
pub fn list_scan_drives(
    diagnostics: State<'_, AppDiagnostics>,
) -> Result<Vec<DriveRecord>, ApiError> {
    perform(
        &diagnostics,
        "DRIVE_LIST_FAILED",
        "无法读取可用盘符。",
        drives::list_drives,
    )
}

#[tauri::command]
pub fn start_file_scan(
    app: AppHandle,
    state: State<'_, FileScanState>,
    database: State<'_, Database>,
    diagnostics: State<'_, AppDiagnostics>,
    request: ScanRequest,
) -> Result<FileScanResponse, ApiError> {
    perform(
        &diagnostics,
        "FILE_SCAN_START_FAILED",
        "无法启动文件扫描，请查看日志。",
        || {
            let prepared = scan::prepare(&database, request)?;
            let task_id = prepared.task_id.clone();
            let initial = prepared.initial_response();
            let cancelled = state.begin(initial.clone()).inspect_err(|_| {
                let _ = database.finish_scan_task(
                    &task_id,
                    "cancelled",
                    0.0,
                    0,
                    0,
                    Some("新扫描未启动：已有扫描任务正在进行。"),
                );
            })?;
            let thread_state = state.inner().clone();
            let thread_database = database.inner().clone();
            let thread_app = app.clone();
            let thread_task_id = task_id.clone();
            let error_fallback = initial.clone();
            std::thread::spawn(move || {
                let result = scan::execute(&thread_database, prepared, cancelled, |response| {
                    thread_state.publish(response.clone());
                    if let Err(error) = thread_app.emit(FILE_SCAN_EVENT, response) {
                        log::warn!(target: "filepilot::scan", "failed to publish scan progress: {error}");
                    }
                });
                if let Err(error) = result {
                    log::error!(target: "filepilot::scan", "scan {thread_task_id} failed: {error}");
                    let mut response = thread_state
                        .latest()
                        .filter(|response| response.task_id == thread_task_id)
                        .unwrap_or(error_fallback);
                    response.status = "failed".into();
                    response.phase = "finished".into();
                    response.current_path.clear();
                    response.error_message = Some(error.clone());
                    let total_items = response.scanned_files.min(u32::MAX as u64) as u32;
                    let failed_items = response
                        .skipped_files
                        .saturating_add(response.skipped_directories);
                    let _ = thread_database.finish_scan_task(
                        &thread_task_id,
                        "failed",
                        response.progress,
                        total_items,
                        failed_items,
                        Some(&error),
                    );
                    thread_state.publish(response.clone());
                    let _ = thread_app.emit(FILE_SCAN_EVENT, &response);
                }
            });
            Ok(initial)
        },
    )
}

#[tauri::command]
pub fn current_file_scan(state: State<'_, FileScanState>) -> Option<FileScanResponse> {
    state.latest()
}

#[tauri::command]
pub fn cancel_file_scan(
    app: AppHandle,
    state: State<'_, FileScanState>,
    diagnostics: State<'_, AppDiagnostics>,
    task_id: String,
) -> Result<FileScanResponse, ApiError> {
    let response = perform(
        &diagnostics,
        "FILE_SCAN_CANCEL_FAILED",
        "无法停止扫描，请刷新任务状态后重试。",
        || state.request_cancel(&task_id),
    )?;
    let _ = app.emit(FILE_SCAN_EVENT, &response);
    Ok(response)
}

#[tauri::command]
pub fn reveal_scanned_file(
    state: State<'_, FileScanState>,
    diagnostics: State<'_, AppDiagnostics>,
    task_id: String,
    path: String,
) -> Result<(), ApiError> {
    perform(
        &diagnostics,
        "FILE_REVEAL_FAILED",
        "无法打开文件所在文件夹。",
        || {
            let paths = state.result_paths(&task_id, false)?;
            if !paths.contains(&path) {
                return Err("该文件不属于当前扫描结果。".into());
            }
            let path = PathBuf::from(path);
            if !path.is_file() {
                return Err("文件已不存在或不是普通文件，请重新扫描。".into());
            }
            file_actions::reveal_file(&path)
        },
    )
}

#[tauri::command(async)]
pub fn delete_scanned_files(
    app: AppHandle,
    window: tauri::Window,
    state: State<'_, FileScanState>,
    database: State<'_, Database>,
    diagnostics: State<'_, AppDiagnostics>,
    request: FileCleanupRequest,
) -> Result<FileCleanupResponse, ApiError> {
    perform(
        &diagnostics,
        "FILE_CLEANUP_FAILED",
        "文件清理未能完成，请查看任务记录和日志。",
        || {
            let allowed_paths = state.result_paths(&request.task_id, true)?;
            if request.paths.is_empty() {
                return Err("请至少勾选一个需要删除的文件。".into());
            }
            let mut unique_paths = HashSet::new();
            let mut paths = Vec::new();
            for path in request.paths {
                if !allowed_paths.contains(&path) {
                    return Err(format!("文件不在当前扫描结果中，已阻止操作：{path}"));
                }
                if unique_paths.insert(path.clone()) {
                    paths.push(path);
                }
            }
            #[cfg(windows)]
            let owner = Some(window.hwnd().map_err(|error| error.to_string())?.0 as isize);
            #[cfg(not(windows))]
            let owner = None;
            let cleanup_task_id = database
                .create_task("file_cleanup")
                .map_err(|error| error.to_string())?;
            let mut deleted_paths = Vec::new();
            let mut deleted_bytes = 0_u64;
            let mut failures = Vec::new();
            for path in paths {
                let source = PathBuf::from(&path);
                let outcome = snapshot_file(&source)
                    .map_err(|error| error.to_string())
                    .and_then(|snapshot| {
                        file_actions::recycle_file(&source, owner)
                            .map(|()| snapshot)
                            .map_err(|error| error.to_string())
                    });
                let (status, error_message, source_snapshot) = match outcome {
                    Ok(snapshot) => {
                        deleted_paths.push(path.clone());
                        deleted_bytes = deleted_bytes.saturating_add(snapshot.size_bytes);
                        ("completed", None, Some(snapshot))
                    }
                    Err(error) => {
                        failures.push(FileCleanupFailure {
                            path: path.clone(),
                            error: error.clone(),
                        });
                        ("failed", Some(error), None)
                    }
                };
                database
                    .record_operation(NewOperation {
                        task_id: cleanup_task_id.clone(),
                        operation_kind: "recycle".into(),
                        source_path: path,
                        target_path: "Windows 回收站".into(),
                        status: status.into(),
                        error_message,
                        source_snapshot,
                        target_snapshot: None,
                    })
                    .map_err(|error| error.to_string())?;
            }
            let status = if failures.is_empty() {
                "completed"
            } else if deleted_paths.is_empty() {
                "failed"
            } else {
                "partially_completed"
            };
            let summary = (!failures.is_empty())
                .then(|| format!("{} 个文件未能移入回收站。", failures.len()));
            database
                .finish_task(&cleanup_task_id, status, summary.as_deref())
                .map_err(|error| error.to_string())?;
            let deleted_set: HashSet<String> = deleted_paths.iter().cloned().collect();
            if !deleted_set.is_empty() {
                if let Some(response) = state.remove_deleted_files(&request.task_id, &deleted_set) {
                    let _ = app.emit(FILE_SCAN_EVENT, &response);
                }
            }
            log::info!(target: "filepilot::cleanup", "cleanup {cleanup_task_id} finished: {} recycled, {} failed", deleted_paths.len(), failures.len());
            Ok(FileCleanupResponse {
                cleanup_task_id,
                status: status.into(),
                deleted_paths,
                deleted_bytes,
                failures,
            })
        },
    )
}
