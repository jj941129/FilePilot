use filepilot_core::FileSnapshot;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryRecord {
    pub id: String,
    pub root_path: String,
    pub include_subdirectories: bool,
    pub enabled: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskRecord {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub progress: f64,
    pub error_message: Option<String>,
    pub created_at: String,
    pub finished_at: Option<String>,
    pub total_items: u32,
    pub completed_items: u32,
    pub failed_items: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRecord {
    pub id: String,
    pub task_item_id: Option<String>,
    pub operation_kind: String,
    pub source_path: Option<String>,
    pub target_path: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub undone_at: Option<String>,
    #[serde(skip)]
    pub target_snapshot: Option<FileSnapshot>,
}

#[derive(Debug, Clone)]
pub struct NewOperation {
    pub task_id: String,
    pub operation_kind: String,
    pub source_path: String,
    pub target_path: String,
    pub status: String,
    pub error_message: Option<String>,
    pub source_snapshot: Option<FileSnapshot>,
    pub target_snapshot: Option<FileSnapshot>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceCounts {
    pub monitored_directories: u32,
    pub today_organized_items: u32,
    pub active_tasks: u32,
    pub completed_tasks: u32,
    pub recoverable_operations: u32,
}
