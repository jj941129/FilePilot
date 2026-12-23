use super::{execute, model::*, preview, undo, OrganizerState};
use crate::AppDiagnostics;
use filepilot_storage::{Database, DirectoryRecord, HistoryRecord, TaskRecord};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, State};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    code: &'static str,
    message: &'static str,
    detail: String,
    log_path: String,
}

pub(crate) fn perform<T>(
    diagnostics: &AppDiagnostics,
    code: &'static str,
    message: &'static str,
    action: impl FnOnce() -> Result<T, String>,
) -> Result<T, ApiError> {
    action().map_err(|detail| {
        log::error!(target: "filepilot::api", "{code}: {detail}");
        ApiError {
            code,
            message,
            detail,
            log_path: diagnostics.log_path.display().to_string(),
        }
    })
}

#[tauri::command]
pub fn add_authorized_directory(
    database: State<'_, Database>,
    diagnostics: State<'_, AppDiagnostics>,
    request: AddDirectoryRequest,
) -> Result<DirectoryRecord, ApiError> {
    perform(
        &diagnostics,
        "DIRECTORY_ADD_FAILED",
        "无法添加整理目录，请检查路径和权限。",
        || {
            let authorized = filepilot_file_system::AuthorizedDirectory::new(
                &request.root_path,
                request.include_subdirectories,
            )
            .map_err(|error| error.to_string())?;
            database
                .authorize_directory(authorized.root(), request.include_subdirectories)
                .map_err(|error| error.to_string())
        },
    )
}

#[tauri::command(async)]
pub fn pick_organization_directories(
    window: tauri::Window,
    diagnostics: State<'_, AppDiagnostics>,
    allow_multiple: bool,
) -> Result<Vec<String>, ApiError> {
    perform(
        &diagnostics,
        "DIRECTORY_PICKER_FAILED",
        "无法打开目录选择窗口。",
        || {
            #[cfg(windows)]
            let owner = Some(window.hwnd().map_err(|error| error.to_string())?.0 as isize);
            #[cfg(not(windows))]
            let owner = None;
            crate::directory_picker::pick_directories(allow_multiple, owner)
        },
    )
}

#[tauri::command]
pub fn organization_settings(
    database: State<'_, Database>,
    diagnostics: State<'_, AppDiagnostics>,
) -> Result<OrganizationSettings, ApiError> {
    perform(
        &diagnostics,
        "SETTINGS_READ_FAILED",
        "无法读取整理设置。",
        || {
            Ok(OrganizationSettings {
                output_root: database
                    .organization_output()
                    .map_err(|error| error.to_string())?
                    .unwrap_or_default(),
                auto_organize: database
                    .auto_organize_enabled()
                    .map_err(|error| error.to_string())?,
            })
        },
    )
}

#[tauri::command]
pub fn set_auto_organize(
    database: State<'_, Database>,
    diagnostics: State<'_, AppDiagnostics>,
    request: AutoOrganizeRequest,
) -> Result<OrganizationSettings, ApiError> {
    perform(
        &diagnostics,
        "AUTO_ORGANIZE_SETTING_FAILED",
        "无法更改自动整理设置，请检查来源目录和输出目录。",
        || {
            if request.enabled {
                let requested_output = PathBuf::from(request.output_root.trim());
                if !requested_output.is_absolute() {
                    return Err("开启自动整理前，请选择完整的输出目录路径。".into());
                }
                let directories = database
                    .list_directories()
                    .map_err(|error| error.to_string())?
                    .into_iter()
                    .filter(|directory| directory.enabled)
                    .collect::<Vec<_>>();
                if directories.is_empty() {
                    return Err("开启自动整理前，请至少添加一个来源目录。".into());
                }
                if directories.len() > 20 {
                    return Err("自动整理最多同时监控 20 个来源目录。".into());
                }
                for (index, directory) in directories.iter().enumerate() {
                    let root = Path::new(&directory.root_path);
                    if directories[..index].iter().any(|other| {
                        let other = Path::new(&other.root_path);
                        root.starts_with(other) || other.starts_with(root)
                    }) {
                        return Err(
                            "自动整理的来源目录之间不能存在包含关系，请先移除重复或嵌套目录。"
                                .into(),
                        );
                    }
                }
                fs::create_dir_all(&requested_output).map_err(|error| error.to_string())?;
                let output_root =
                    fs::canonicalize(&requested_output).map_err(|error| error.to_string())?;
                if directories
                    .iter()
                    .any(|directory| Path::new(&directory.root_path) == output_root)
                {
                    return Err("输出目录不能与来源目录相同。".into());
                }
                database
                    .save_organization_output(&output_root)
                    .map_err(|error| error.to_string())?;
            }
            database
                .save_auto_organize(request.enabled)
                .map_err(|error| error.to_string())?;
            Ok(OrganizationSettings {
                output_root: database
                    .organization_output()
                    .map_err(|error| error.to_string())?
                    .unwrap_or_default(),
                auto_organize: request.enabled,
            })
        },
    )
}

#[tauri::command(async)]
pub fn preview_organization(
    state: State<'_, OrganizerState>,
    database: State<'_, Database>,
    diagnostics: State<'_, AppDiagnostics>,
    request: PreviewRequest,
) -> Result<PreviewResponse, ApiError> {
    perform(
        &diagnostics,
        "PREVIEW_FAILED",
        "无法生成整理预览，请检查目录和权限。",
        || preview::create_preview(&state, &database, request),
    )
}

#[tauri::command(async)]
pub fn execute_organization(
    app: AppHandle,
    state: State<'_, OrganizerState>,
    database: State<'_, Database>,
    diagnostics: State<'_, AppDiagnostics>,
    request: ExecuteRequest,
) -> Result<ExecuteResponse, ApiError> {
    perform(
        &diagnostics,
        "ORGANIZE_FAILED",
        "整理任务未能完成，请查看任务记录和日志。",
        || execute::execute(&state, &database, request, &app),
    )
}

#[tauri::command]
pub fn current_organization_progress(
    state: State<'_, OrganizerState>,
) -> Option<OrganizationProgress> {
    state.current_progress()
}

#[tauri::command]
pub fn undo_operation(
    database: State<'_, Database>,
    diagnostics: State<'_, AppDiagnostics>,
    request: UndoRequest,
) -> Result<(), ApiError> {
    perform(
        &diagnostics,
        "UNDO_FAILED",
        "无法撤销此操作，文件保持原状。",
        || undo::undo(&database, request),
    )
}

#[tauri::command]
pub fn list_operation_tasks(
    database: State<'_, Database>,
    diagnostics: State<'_, AppDiagnostics>,
) -> Result<Vec<TaskRecord>, ApiError> {
    perform(
        &diagnostics,
        "TASK_LIST_FAILED",
        "无法读取任务记录。",
        || database.list_tasks().map_err(|error| error.to_string()),
    )
}

#[tauri::command]
pub fn list_operation_history(
    database: State<'_, Database>,
    diagnostics: State<'_, AppDiagnostics>,
) -> Result<Vec<HistoryRecord>, ApiError> {
    perform(
        &diagnostics,
        "HISTORY_LIST_FAILED",
        "无法读取操作历史。",
        || database.list_history().map_err(|error| error.to_string()),
    )
}

#[tauri::command]
pub fn list_authorized_directories(
    database: State<'_, Database>,
    diagnostics: State<'_, AppDiagnostics>,
) -> Result<Vec<DirectoryRecord>, ApiError> {
    perform(
        &diagnostics,
        "DIRECTORY_LIST_FAILED",
        "无法读取授权目录。",
        || {
            database
                .list_directories()
                .map_err(|error| error.to_string())
        },
    )
}

#[tauri::command]
pub fn remove_authorized_directory(
    id: String,
    database: State<'_, Database>,
    diagnostics: State<'_, AppDiagnostics>,
) -> Result<(), ApiError> {
    perform(
        &diagnostics,
        "DIRECTORY_REMOVE_FAILED",
        "无法移除授权目录。",
        || {
            database
                .remove_directory(&id)
                .map_err(|error| error.to_string())
        },
    )
}
