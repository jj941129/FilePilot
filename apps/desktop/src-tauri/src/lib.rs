use filepilot_storage::Database;
use serde::Serialize;
use std::{fs, path::PathBuf};
use tauri::Manager;

mod directory_picker;
mod file_scan;
mod organizing;
mod preferences;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceOverview {
    product_name: &'static str,
    version: &'static str,
    schema_version: u32,
    log_path: String,
    auto_organize_enabled: bool,
    counts: filepilot_storage::WorkspaceCounts,
}

struct AppDiagnostics {
    log_path: PathBuf,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CommandError {
    code: &'static str,
    message: &'static str,
    detail: String,
    log_path: String,
}

#[tauri::command]
fn workspace_overview(
    database: tauri::State<'_, Database>,
    diagnostics: tauri::State<'_, AppDiagnostics>,
) -> Result<WorkspaceOverview, CommandError> {
    let schema_version = database.schema_version().map_err(|error| {
        log::error!(target: "filepilot::database", "failed to read schema version: {error}");
        CommandError {
            code: "STORAGE_READ_FAILED",
            message: "无法读取本地数据库，请查看日志后重试。",
            detail: error.to_string(),
            log_path: diagnostics.log_path.display().to_string(),
        }
    })?;
    let counts = database.workspace_counts().map_err(|error| CommandError {
        code: "STORAGE_READ_FAILED",
        message: "无法读取工作区统计，请查看日志后重试。",
        detail: error.to_string(),
        log_path: diagnostics.log_path.display().to_string(),
    })?;
    let auto_organize_enabled = database
        .auto_organize_enabled()
        .map_err(|error| CommandError {
            code: "STORAGE_READ_FAILED",
            message: "无法读取自动整理状态，请查看日志后重试。",
            detail: error.to_string(),
            log_path: diagnostics.log_path.display().to_string(),
        })?;
    Ok(WorkspaceOverview {
        product_name: "FilePilot",
        version: env!("CARGO_PKG_VERSION"),
        schema_version,
        log_path: diagnostics.log_path.display().to_string(),
        auto_organize_enabled,
        counts,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let data_directory = std::env::var_os("FILEPILOT_DATA_DIR").map(PathBuf::from);
    let mut context = tauri::generate_context!();
    let custom_window = data_directory.as_ref().and_then(|directory| {
        let mut windows = std::mem::take(&mut context.config_mut().app.windows);
        if windows.is_empty() {
            None
        } else {
            Some((windows.remove(0), directory.join("WebView2")))
        }
    });
    let result = tauri::Builder::default()
        .setup(move |app| {
            let data_directory = match data_directory {
                Some(path) => path,
                None => app.path().app_data_dir()?,
            };
            fs::create_dir_all(&data_directory)?;
            let log_path = filepilot_logging::init(data_directory.join("logs"))?;
            log::info!(target: "filepilot::startup", "starting FilePilot {}", env!("CARGO_PKG_VERSION"));
            let database = Database::open(data_directory.join("filepilot.db"))?;
            let interrupted_scans = database.cancel_interrupted_scan_tasks()?;
            if interrupted_scans > 0 {
                log::info!(target: "filepilot::scan", "marked {interrupted_scans} interrupted scan tasks as cancelled");
            }
            log::info!(target: "filepilot::database", "database initialized at schema {}", database.schema_version()?);
            app.manage(AppDiagnostics { log_path });
            let organizer_state = organizing::OrganizerState::default();
            organizing::start_auto_organizer(
                app.handle().clone(),
                database.clone(),
                organizer_state.clone(),
            );
            app.manage(database);
            app.manage(organizer_state);
            app.manage(file_scan::FileScanState::default());
            if let Some((window_config, webview_data_directory)) = custom_window {
                tauri::WebviewWindowBuilder::from_config(app, &window_config)?
                    .data_directory(webview_data_directory)
                    .build()?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            workspace_overview,
            preferences::auto_launch_enabled,
            preferences::set_auto_launch,
            organizing::add_authorized_directory,
            organizing::pick_organization_directories,
            organizing::organization_settings,
            organizing::set_auto_organize,
            organizing::preview_organization,
            organizing::execute_organization,
            organizing::current_organization_progress,
            organizing::undo_operation,
            organizing::list_operation_tasks,
            organizing::list_operation_history,
            organizing::list_authorized_directories,
            organizing::remove_authorized_directory,
            file_scan::list_scan_drives,
            file_scan::start_file_scan,
            file_scan::current_file_scan,
            file_scan::cancel_file_scan,
            file_scan::reveal_scanned_file,
            file_scan::delete_scanned_files
        ])
        .run(context);

    if let Err(error) = result {
        let message = error.to_string();
        log::error!(target: "filepilot::startup", "application stopped: {message}");
        let log_path = filepilot_logging::emergency(&message);
        show_fatal_error(&format!(
            "FilePilot 无法启动。\n\n{message}\n\n启动日志：{}",
            log_path.display()
        ));
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn show_fatal_error(message: &str) {
    use std::{
        ffi::{c_void, OsStr},
        iter,
        os::windows::ffi::OsStrExt,
        ptr,
    };

    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            window: *mut c_void,
            text: *const u16,
            caption: *const u16,
            kind: u32,
        ) -> i32;
    }

    let message: Vec<u16> = OsStr::new(message)
        .encode_wide()
        .chain(iter::once(0))
        .collect();
    let title: Vec<u16> = OsStr::new("FilePilot")
        .encode_wide()
        .chain(iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            0x0004_0010,
        );
    }
}

#[cfg(not(windows))]
fn show_fatal_error(message: &str) {
    eprintln!("FilePilot failed to start: {message}");
}
