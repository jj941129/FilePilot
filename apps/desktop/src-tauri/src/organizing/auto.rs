use super::{
    execute,
    model::{ExecuteRequest, PreviewRequest},
    preview, OrganizerState,
};
use filepilot_file_intake::has_temporary_extension;
use filepilot_storage::Database;
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant, SystemTime},
};
use tauri::AppHandle;

const POLL_INTERVAL: Duration = Duration::from_secs(2);
const QUIET_PERIOD: Duration = Duration::from_secs(4);

#[derive(Clone, Debug, PartialEq, Eq)]
struct SourceConfiguration {
    root: PathBuf,
    include_subdirectories: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MonitorConfiguration {
    sources: Vec<SourceConfiguration>,
    output_root: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct EntryState {
    path: PathBuf,
    is_directory: bool,
    size_bytes: u64,
    modified_at: Option<SystemTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snapshot {
    configuration: MonitorConfiguration,
    entries: Vec<EntryState>,
}

impl Snapshot {
    fn capture(configuration: MonitorConfiguration) -> Result<Self, String> {
        let mut entries = Vec::new();
        for source in &configuration.sources {
            let directory = fs::read_dir(&source.root)
                .map_err(|error| format!("无法监控来源目录 {}：{error}", source.root.display()))?;
            for entry in directory {
                let entry = entry.map_err(|error| error.to_string())?;
                let path = entry.path();
                if path.starts_with(&configuration.output_root)
                    || configuration.output_root.starts_with(&path)
                {
                    continue;
                }
                let file_type = entry.file_type().map_err(|error| error.to_string())?;
                if file_type.is_symlink() {
                    continue;
                }
                let is_directory = file_type.is_dir();
                if is_directory && !source.include_subdirectories {
                    continue;
                }
                if !is_directory && !file_type.is_file() {
                    continue;
                }
                if !is_directory && has_temporary_extension(&path) {
                    continue;
                }
                let metadata = entry.metadata().map_err(|error| error.to_string())?;
                entries.push(EntryState {
                    path,
                    is_directory,
                    size_bytes: if is_directory { 0 } else { metadata.len() },
                    modified_at: metadata.modified().ok(),
                });
            }
        }
        entries.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(Self {
            configuration,
            entries,
        })
    }
}

pub fn start_auto_organizer(app: AppHandle, database: Database, state: OrganizerState) {
    let spawn = thread::Builder::new()
        .name("filepilot-auto-organizer".into())
        .spawn(move || run(app, database, state));
    if let Err(error) = spawn {
        log::error!(target: "filepilot::auto_organizer", "failed to start automatic organization monitor: {error}");
    }
}

fn run(app: AppHandle, database: Database, state: OrganizerState) {
    let mut pending: Option<(Snapshot, Instant)> = None;
    let mut last_attempt: Option<Snapshot> = None;
    let mut last_error: Option<String> = None;
    loop {
        thread::sleep(POLL_INTERVAL);
        let configuration = match load_configuration(&database) {
            Ok(Some(configuration)) => {
                last_error = None;
                configuration
            }
            Ok(None) => {
                pending = None;
                last_attempt = None;
                last_error = None;
                continue;
            }
            Err(error) => {
                report_error(&mut last_error, error);
                continue;
            }
        };
        let snapshot = match Snapshot::capture(configuration) {
            Ok(snapshot) => {
                last_error = None;
                snapshot
            }
            Err(error) => {
                report_error(&mut last_error, error);
                pending = None;
                continue;
            }
        };
        if last_attempt.as_ref() == Some(&snapshot) {
            continue;
        }
        let changed_at = match &pending {
            Some((previous, changed_at)) if previous == &snapshot => *changed_at,
            _ => {
                pending = Some((snapshot.clone(), Instant::now()));
                continue;
            }
        };
        if changed_at.elapsed() < QUIET_PERIOD
            || state
                .current_progress()
                .is_some_and(|progress| progress.status == "running")
        {
            continue;
        }
        let preview = match preview::create_preview(
            &state,
            &database,
            PreviewRequest {
                root_paths: snapshot
                    .configuration
                    .sources
                    .iter()
                    .map(|source| source.root.to_string_lossy().into_owned())
                    .collect(),
                output_root: snapshot
                    .configuration
                    .output_root
                    .to_string_lossy()
                    .into_owned(),
            },
        ) {
            Ok(preview) => preview,
            Err(error) => {
                report_error(&mut last_error, error);
                last_attempt = Some(snapshot);
                pending = None;
                continue;
            }
        };
        if preview.items.is_empty() {
            state.discard_preview(&preview.preview_id);
            last_attempt = Some(snapshot);
            continue;
        }
        match load_configuration(&database) {
            Ok(Some(current)) if current == snapshot.configuration => {}
            Ok(_) => {
                state.discard_preview(&preview.preview_id);
                pending = None;
                last_attempt = None;
                continue;
            }
            Err(error) => {
                report_error(&mut last_error, error);
                state.discard_preview(&preview.preview_id);
                pending = None;
                continue;
            }
        }
        let item_count = preview.items.len();
        let preview_id = preview.preview_id.clone();
        let request = ExecuteRequest {
            preview_id: preview.preview_id,
            item_ids: preview.items.into_iter().map(|item| item.id).collect(),
            conflict_policy: "auto_rename".into(),
        };
        log::info!(target: "filepilot::auto_organizer", "automatic organization started for {item_count} stable items");
        match execute::execute_automatic(&state, &database, request, &app) {
            Ok(response) => {
                log::info!(target: "filepilot::auto_organizer", "automatic organization finished: {} completed, {} partially completed, {} failed", response.completed, response.partially_completed, response.failed);
                last_attempt = Some(snapshot);
            }
            Err(error) if error.contains("已有整理任务") => {
                state.discard_preview(&preview_id);
                pending = Some((snapshot, Instant::now()));
                continue;
            }
            Err(error) => {
                report_error(&mut last_error, error);
                last_attempt = Some(snapshot);
            }
        }
        state.discard_preview(&preview_id);
        pending = None;
    }
}

fn load_configuration(database: &Database) -> Result<Option<MonitorConfiguration>, String> {
    if !database
        .auto_organize_enabled()
        .map_err(|error| error.to_string())?
    {
        return Ok(None);
    }
    let Some(output_root) = database
        .organization_output()
        .map_err(|error| error.to_string())?
        .filter(|root| !root.trim().is_empty())
    else {
        return Ok(None);
    };
    let sources = database
        .list_directories()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|directory| directory.enabled)
        .map(|directory| SourceConfiguration {
            root: PathBuf::from(directory.root_path),
            include_subdirectories: directory.include_subdirectories,
        })
        .collect::<Vec<_>>();
    if sources.is_empty() {
        return Ok(None);
    }
    if sources.len() > 20 {
        return Err("自动整理最多同时监控 20 个来源目录。".into());
    }
    Ok(Some(MonitorConfiguration {
        sources,
        output_root: PathBuf::from(output_root),
    }))
}

fn report_error(last_error: &mut Option<String>, error: String) {
    if last_error.as_deref() != Some(&error) {
        log::warn!(target: "filepilot::auto_organizer", "{error}");
        *last_error = Some(error);
    }
}
