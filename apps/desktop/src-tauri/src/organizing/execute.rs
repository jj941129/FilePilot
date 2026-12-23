use super::{model::*, OrganizerState};
use filepilot_file_system::AuthorizedDirectory;
use filepilot_safe_file_ops::{
    snapshot_file, ConflictPolicy, LocalSafeFileOperations, MovePlan, MoveRequest, PlannedAction,
    SafeFileOperations,
};
use filepilot_storage::{Database, NewOperation};
use std::{
    collections::HashSet,
    fs,
    path::Path,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};

pub const ORGANIZATION_EVENT: &str = "organization-progress";
const REPORT_INTERVAL: Duration = Duration::from_millis(200);

pub fn execute(
    state: &OrganizerState,
    database: &Database,
    request: ExecuteRequest,
    app: &AppHandle,
) -> Result<ExecuteResponse, String> {
    execute_with_mode(state, database, request, app, false)
}

pub fn execute_automatic(
    state: &OrganizerState,
    database: &Database,
    request: ExecuteRequest,
    app: &AppHandle,
) -> Result<ExecuteResponse, String> {
    execute_with_mode(state, database, request, app, true)
}

fn execute_with_mode(
    state: &OrganizerState,
    database: &Database,
    request: ExecuteRequest,
    app: &AppHandle,
    automatic: bool,
) -> Result<ExecuteResponse, String> {
    let conflict_policy = match request.conflict_policy.as_str() {
        "auto_rename" => ConflictPolicy::AutoRename,
        "skip" => ConflictPolicy::Skip,
        "fail" => ConflictPolicy::Fail,
        _ => return Err("未知的同名冲突策略。".into()),
    };
    let selected_ids: HashSet<String> = request.item_ids.into_iter().collect();
    let stored = state
        .previews
        .lock()
        .map_err(|_| "preview store is unavailable".to_string())?
        .get(&request.preview_id)
        .cloned()
        .ok_or_else(|| "整理预览已失效，请重新扫描。".to_string())?;
    let items: Vec<_> = stored
        .items
        .into_iter()
        .filter(|item| selected_ids.contains(&item.id))
        .collect();
    if items.is_empty() {
        return Err("请至少选择一个需要整理的文件或文件夹。".into());
    }
    let directory_authorized = database
        .list_directories()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|directory| directory.enabled)
        .map(|directory| Path::new(&directory.root_path).to_path_buf())
        .collect::<Vec<_>>();
    if !stored.source_roots.iter().all(|root| {
        directory_authorized
            .iter()
            .any(|authorized| authorized == root)
    }) {
        return Err("一个或多个来源目录的授权已移除，请重新扫描。".into());
    }
    fs::create_dir_all(&stored.output_root).map_err(|error| error.to_string())?;
    let output_root = fs::canonicalize(&stored.output_root).map_err(|error| error.to_string())?;
    if output_root != stored.output_root {
        return Err("输出目录在预览后已变化，请重新扫描。".into());
    }
    let task_id = database
        .create_task("organize")
        .map_err(|error| error.to_string())?;
    let mut response = ExecuteResponse {
        task_id: task_id.clone(),
        completed: 0,
        partially_completed: 0,
        failed: 0,
        skipped: 0,
        errors: Vec::new(),
    };
    let mut progress = OrganizationProgress {
        task_id: task_id.clone(),
        automatic,
        status: "running".into(),
        total_items: items.len().min(u32::MAX as usize) as u32,
        processed_items: 0,
        total_bytes: items
            .iter()
            .fold(0_u64, |total, item| total.saturating_add(item.size_bytes)),
        processed_bytes: 0,
        current_file: "整理任务已在后台启动。".into(),
        completed: 0,
        partially_completed: 0,
        failed: 0,
        skipped: 0,
        errors: Vec::new(),
    };
    if let Err(error) = state.begin_progress(progress.clone()) {
        let _ = database.finish_task(
            &task_id,
            "cancelled",
            Some("新整理未启动：已有整理任务正在进行。"),
        );
        return Err(error);
    }
    let mut last_report = Instant::now() - REPORT_INTERVAL;
    publish(state, app, &mut progress, &response, true, &mut last_report)?;
    let operator = LocalSafeFileOperations;
    let mut completed_bytes = 0_u64;
    let outcome = (|| -> Result<ExecuteResponse, String> {
        for item in items {
            progress.current_file = item.source_path.to_string_lossy().into_owned();
            publish(
                state,
                app,
                &mut progress,
                &response,
                false,
                &mut last_report,
            )?;
            let mut status = "failed";
            let mut operation_kind = if item.is_directory {
                "move_directory"
            } else {
                "move"
            };
            let mut error_message = None;
            let mut target_path = item.target_path.clone();
            let mut target_snapshot = None;
            let mut source_snapshot = None;
            let result = (|| -> Result<(), String> {
                let authorized = AuthorizedDirectory::new(&item.source_root, true)
                    .map_err(|error| error.to_string())?;
                let source = authorized
                    .authorize_existing(&item.source_path)
                    .map_err(|error| error.to_string())?;
                if !item.target_path.starts_with(&stored.output_root) {
                    return Err("目标路径超出整理输出目录。".into());
                }
                let parent = item.target_path.parent().ok_or("目标路径缺少父目录。")?;
                fs::create_dir_all(parent).map_err(|error| error.to_string())?;
                let parent = fs::canonicalize(parent).map_err(|error| error.to_string())?;
                if !parent.starts_with(&stored.output_root) {
                    return Err("目标目录包含指向输出目录之外的链接。".into());
                }
                let file_name = item.target_path.file_name().ok_or("目标路径缺少名称。")?;
                let destination = parent.join(file_name);
                target_path = destination.clone();
                let plan = if item.is_directory {
                    MovePlan::prepare_directory(MoveRequest {
                        source,
                        destination,
                        conflict_policy,
                    })
                } else {
                    let current_source =
                        snapshot_file(&source).map_err(|error| error.to_string())?;
                    if current_source.size_bytes != item.size_bytes {
                        return Err("文件大小已在预览后变化，请重新扫描。".into());
                    }
                    source_snapshot = Some(current_source);
                    MovePlan::prepare(MoveRequest {
                        source,
                        destination,
                        conflict_policy,
                    })
                }
                .map_err(|error| error.to_string())?;
                if plan.action == PlannedAction::Skip {
                    status = "skipped";
                    return Ok(());
                }
                let base_bytes = completed_bytes;
                let mut copy_progress = |copied_bytes: u64| {
                    progress.processed_bytes = base_bytes.saturating_add(copied_bytes);
                    let _ = publish(
                        state,
                        app,
                        &mut progress,
                        &response,
                        false,
                        &mut last_report,
                    );
                };
                if item.is_directory {
                    operation_kind = "move_directory";
                    let receipt = operator
                        .execute_directory_move(plan, &mut copy_progress)
                        .map_err(|error| error.to_string())?;
                    target_path = receipt.destination;
                    if receipt.source_removed {
                        status = "completed";
                    } else {
                        status = "partially_completed";
                        error_message = Some("目标文件夹已创建，但源文件夹未能完全删除。".into());
                    }
                } else {
                    let receipt = operator
                        .execute_move_with_progress(plan, &mut copy_progress)
                        .map_err(|error| error.to_string())?;
                    target_path = receipt.destination;
                    target_snapshot = Some(receipt.snapshot);
                    if receipt.source_removed {
                        status = "completed";
                    } else {
                        status = "partially_completed";
                        error_message = Some("目标文件已创建，但源文件未能删除。".into());
                    }
                }
                Ok(())
            })();
            if let Err(error) = result {
                error_message = Some(error);
            }
            if let Some(error) = &error_message {
                if status == "failed" {
                    response
                        .errors
                        .push(format!("{}：{error}", item.source_path.display()));
                }
            }
            match status {
                "completed" => response.completed += 1,
                "partially_completed" => response.partially_completed += 1,
                "skipped" => response.skipped += 1,
                _ => response.failed += 1,
            }
            database
                .record_operation(NewOperation {
                    task_id: task_id.clone(),
                    operation_kind: operation_kind.into(),
                    source_path: item.source_path.to_string_lossy().into_owned(),
                    target_path: target_path.to_string_lossy().into_owned(),
                    status: status.into(),
                    error_message: error_message.clone(),
                    source_snapshot,
                    target_snapshot,
                })
                .map_err(|error| error.to_string())?;
            if status != "failed" {
                completed_bytes = completed_bytes.saturating_add(item.size_bytes);
            }
            progress.processed_bytes = completed_bytes;
            progress.processed_items = progress.processed_items.saturating_add(1);
            publish(state, app, &mut progress, &response, true, &mut last_report)?;
            if let Some(error) = error_message {
                log::warn!(target: "filepilot::organizer", "{}: {}", item.source_path.display(), error);
            }
        }
        let final_status = if response.partially_completed > 0
            || (response.failed > 0 && response.completed + response.skipped > 0)
        {
            "partially_completed"
        } else if response.failed > 0 {
            "failed"
        } else {
            "completed"
        };
        let summary = if response.errors.is_empty() {
            None
        } else {
            Some(response.errors.join("\n"))
        };
        database
            .finish_task(&task_id, final_status, summary.as_deref())
            .map_err(|error| error.to_string())?;
        state
            .previews
            .lock()
            .map_err(|_| "preview store is unavailable".to_string())?
            .remove(&request.preview_id);
        progress.status = final_status.into();
        progress.current_file.clear();
        publish(state, app, &mut progress, &response, true, &mut last_report)?;
        log::info!(target: "filepilot::organizer", "task {task_id} finished with status {final_status}");
        Ok(response)
    })();
    if let Err(error) = &outcome {
        progress.status = "failed".into();
        progress.current_file.clear();
        progress.errors.push(error.clone());
        let _ = state.publish_progress(progress.clone());
        let _ = app.emit(ORGANIZATION_EVENT, &progress);
        let _ = database.finish_task(&task_id, "failed", Some(error));
    }
    outcome
}

fn publish(
    state: &OrganizerState,
    app: &AppHandle,
    progress: &mut OrganizationProgress,
    response: &ExecuteResponse,
    force: bool,
    last_report: &mut Instant,
) -> Result<(), String> {
    if !force && last_report.elapsed() < REPORT_INTERVAL {
        return Ok(());
    }
    progress.completed = response.completed;
    progress.partially_completed = response.partially_completed;
    progress.failed = response.failed;
    progress.skipped = response.skipped;
    progress.errors = response.errors.clone();
    state.publish_progress(progress.clone())?;
    if let Err(error) = app.emit(ORGANIZATION_EVENT, progress.clone()) {
        log::warn!(target: "filepilot::organizer", "failed to publish organization progress: {error}");
    }
    *last_report = Instant::now();
    Ok(())
}
