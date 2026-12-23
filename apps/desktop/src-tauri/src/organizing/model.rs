use filepilot_core::TaskId;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddDirectoryRequest {
    pub root_path: String,
    pub include_subdirectories: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRequest {
    pub root_paths: Vec<String>,
    pub output_root: String,
}

#[derive(Debug, Clone)]
pub struct PlannedItem {
    pub id: String,
    pub source_root: PathBuf,
    pub source_path: PathBuf,
    pub target_path: PathBuf,
    pub size_bytes: u64,
    pub is_directory: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewItem {
    pub id: String,
    pub rule_name: String,
    pub source_path: String,
    pub target_path: String,
    pub size_bytes: u64,
    pub is_directory: bool,
    pub file_count: u32,
    pub destination_status: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResponse {
    pub preview_id: String,
    pub root_paths: Vec<String>,
    pub output_root: String,
    pub items: Vec<PreviewItem>,
    pub ignored_files: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationSettings {
    pub output_root: String,
    pub auto_organize: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoOrganizeRequest {
    pub enabled: bool,
    pub output_root: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteRequest {
    pub preview_id: String,
    pub item_ids: Vec<String>,
    pub conflict_policy: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteResponse {
    pub task_id: String,
    pub completed: u32,
    pub partially_completed: u32,
    pub failed: u32,
    pub skipped: u32,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationProgress {
    pub task_id: String,
    pub automatic: bool,
    pub status: String,
    pub total_items: u32,
    pub processed_items: u32,
    pub total_bytes: u64,
    pub processed_bytes: u64,
    pub current_file: String,
    pub completed: u32,
    pub partially_completed: u32,
    pub failed: u32,
    pub skipped: u32,
    pub errors: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoRequest {
    pub history_id: String,
}

pub fn new_id() -> String {
    TaskId::new().to_string()
}
