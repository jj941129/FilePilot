use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveRecord {
    pub root_path: String,
    pub label: String,
    pub kind: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanRequest {
    pub drive_roots: Vec<String>,
    pub find_duplicates: bool,
    pub find_large_files: bool,
    pub duplicate_min_size_mb: u64,
    pub large_file_min_size_mb: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateFileGroup {
    pub id: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub paths: Vec<String>,
    pub reclaimable_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LargeFileRecord {
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileScanResponse {
    pub task_id: String,
    pub drive_roots: Vec<String>,
    pub status: String,
    pub phase: String,
    pub current_path: String,
    pub progress: f64,
    pub scanned_files: u64,
    pub scanned_bytes: u64,
    pub skipped_files: u32,
    pub skipped_directories: u32,
    pub duplicate_candidates: u32,
    pub processed_candidate_groups: u32,
    pub hashed_files: u64,
    pub duplicates_truncated: bool,
    pub duplicate_groups: Vec<DuplicateFileGroup>,
    pub large_files: Vec<LargeFileRecord>,
    pub warning_count: u32,
    pub warnings: Vec<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileCleanupRequest {
    pub task_id: String,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileCleanupFailure {
    pub path: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileCleanupResponse {
    pub cleanup_task_id: String,
    pub status: String,
    pub deleted_paths: Vec<String>,
    pub deleted_bytes: u64,
    pub failures: Vec<FileCleanupFailure>,
}
