use super::{drives, model::*};
use filepilot_duplicate_detector::{
    cancellable_sha256, quick_fingerprint, FileEntry, ScanHashError, SizeCandidateIndex,
};
use filepilot_storage::Database;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

const RESULT_LIMIT: usize = 100;
const WARNING_LIMIT: usize = 50;
const REPORT_INTERVAL: Duration = Duration::from_millis(300);

type ScanUpdate<'a> = dyn FnMut(&FileScanResponse, bool) + 'a;

pub struct PreparedScan {
    pub task_id: String,
    roots: Vec<PathBuf>,
    request: ScanRequest,
}

impl PreparedScan {
    pub fn initial_response(&self) -> FileScanResponse {
        initial_response(&self.task_id, &self.roots)
    }
}

pub fn prepare(database: &Database, request: ScanRequest) -> Result<PreparedScan, String> {
    if !request.find_duplicates && !request.find_large_files {
        return Err("请至少选择重复文件或大文件查找。".into());
    }
    if request.drive_roots.is_empty() {
        return Err("请至少勾选一个盘符。".into());
    }
    if request.find_large_files && request.large_file_min_size_mb == 0 {
        return Err("大文件大小阈值必须大于 0。".into());
    }
    let available = drives::list_drives()?;
    let mut roots = Vec::new();
    for requested in &request.drive_roots {
        let drive = available
            .iter()
            .find(|drive| &drive.root_path == requested)
            .ok_or_else(|| format!("盘符 {requested} 当前不可用，请刷新盘符列表。"))?;
        let root = PathBuf::from(&drive.root_path);
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
    let task_id = database
        .create_task("file_scan")
        .map_err(|error| error.to_string())?;
    Ok(PreparedScan {
        task_id,
        roots,
        request,
    })
}

pub fn execute(
    database: &Database,
    prepared: PreparedScan,
    cancelled: Arc<AtomicBool>,
    mut on_update: impl FnMut(&FileScanResponse),
) -> Result<FileScanResponse, String> {
    let PreparedScan {
        task_id,
        roots,
        request,
    } = prepared;
    let duplicate_minimum = request
        .duplicate_min_size_mb
        .checked_mul(1024 * 1024)
        .ok_or("重复文件大小阈值过大。")?;
    let large_minimum = request
        .large_file_min_size_mb
        .checked_mul(1024 * 1024)
        .ok_or("大文件大小阈值过大。")?;
    let mut response = initial_response(&task_id, &roots);
    let mut last_report = Instant::now() - REPORT_INTERVAL;
    let mut report = |response: &FileScanResponse, force: bool| {
        if force || last_report.elapsed() >= REPORT_INTERVAL {
            on_update(response);
            last_report = Instant::now();
        }
    };
    report(&response, true);
    let (candidates, traversal_cancelled) = scan_roots(
        &roots,
        &request,
        duplicate_minimum,
        large_minimum,
        &cancelled,
        &mut response,
        &mut report,
    );
    if traversal_cancelled {
        return finish(database, response, "cancelled", &mut report);
    }
    if request.find_duplicates {
        response.phase = "duplicates".into();
        response.progress = 0.0;
        response.current_path = "正在快速筛选同大小文件，仅对高概率重复组计算完整哈希。".into();
        report(&response, true);
        if confirm_duplicates(candidates, &cancelled, &mut response, &mut report) {
            return finish(database, response, "cancelled", &mut report);
        }
    }
    let status = if cancelled.load(Ordering::Relaxed) {
        "cancelled"
    } else {
        "completed"
    };
    finish(database, response, status, &mut report)
}

fn initial_response(task_id: &str, roots: &[PathBuf]) -> FileScanResponse {
    FileScanResponse {
        task_id: task_id.into(),
        drive_roots: roots
            .iter()
            .map(|root| root.to_string_lossy().into_owned())
            .collect(),
        status: "running".into(),
        phase: "scanning".into(),
        current_path: "扫描已在后台启动，切换页面不会停止。".into(),
        progress: 0.0,
        scanned_files: 0,
        scanned_bytes: 0,
        skipped_files: 0,
        skipped_directories: 0,
        duplicate_candidates: 0,
        processed_candidate_groups: 0,
        hashed_files: 0,
        duplicates_truncated: false,
        duplicate_groups: Vec::new(),
        large_files: Vec::new(),
        warning_count: 0,
        warnings: Vec::new(),
        error_message: None,
    }
}

fn scan_roots(
    roots: &[PathBuf],
    request: &ScanRequest,
    duplicate_minimum: u64,
    large_minimum: u64,
    cancelled: &AtomicBool,
    response: &mut FileScanResponse,
    report: &mut ScanUpdate<'_>,
) -> (SizeCandidateIndex, bool) {
    let mut candidates = SizeCandidateIndex::default();
    let mut large_files = BinaryHeap::new();
    for root in roots {
        let canonical_root = match fs::canonicalize(root) {
            Ok(root) => root,
            Err(error) => {
                response.skipped_directories = response.skipped_directories.saturating_add(1);
                warn(response, format!("{}：{error}", root.display()));
                continue;
            }
        };
        let mut stack = vec![canonical_root];
        while let Some(directory) = stack.pop() {
            if cancelled.load(Ordering::Relaxed) {
                sync_large_files(&large_files, response);
                return (candidates, true);
            }
            response.current_path = directory.to_string_lossy().into_owned();
            report(response, false);
            let entries = match fs::read_dir(&directory) {
                Ok(entries) => entries,
                Err(error) => {
                    response.skipped_directories = response.skipped_directories.saturating_add(1);
                    warn(response, format!("{}：{error}", directory.display()));
                    continue;
                }
            };
            for entry in entries {
                if cancelled.load(Ordering::Relaxed) {
                    sync_large_files(&large_files, response);
                    return (candidates, true);
                }
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error) => {
                        warn(response, format!("{}：{error}", directory.display()));
                        continue;
                    }
                };
                let path = entry.path();
                let file_type = match entry.file_type() {
                    Ok(file_type) => file_type,
                    Err(error) => {
                        response.skipped_files = response.skipped_files.saturating_add(1);
                        warn(response, format!("{}：{error}", path.display()));
                        continue;
                    }
                };
                if file_type.is_symlink() {
                    continue;
                }
                if file_type.is_dir() {
                    stack.push(path);
                    continue;
                }
                if !file_type.is_file() {
                    continue;
                }
                let metadata = match entry.metadata() {
                    Ok(metadata) => metadata,
                    Err(error) => {
                        response.skipped_files = response.skipped_files.saturating_add(1);
                        warn(response, format!("{}：{error}", path.display()));
                        continue;
                    }
                };
                let size_bytes = metadata.len();
                response.scanned_files = response.scanned_files.saturating_add(1);
                response.scanned_bytes = response.scanned_bytes.saturating_add(size_bytes);
                if request.find_duplicates && size_bytes > 0 && size_bytes >= duplicate_minimum {
                    candidates.insert(FileEntry {
                        path: path.clone(),
                        size_bytes,
                    });
                }
                if request.find_large_files && size_bytes >= large_minimum {
                    large_files.push(Reverse((size_bytes, path)));
                    if large_files.len() > RESULT_LIMIT {
                        large_files.pop();
                    }
                    sync_large_files(&large_files, response);
                }
                report(response, false);
            }
        }
    }
    sync_large_files(&large_files, response);
    (candidates, false)
}

fn sync_large_files(heap: &BinaryHeap<Reverse<(u64, PathBuf)>>, response: &mut FileScanResponse) {
    response.large_files = heap
        .iter()
        .map(|Reverse((size_bytes, path))| LargeFileRecord {
            path: path.to_string_lossy().into_owned(),
            size_bytes: *size_bytes,
        })
        .collect();
    response.large_files.sort_by(|left, right| {
        right
            .size_bytes
            .cmp(&left.size_bytes)
            .then_with(|| left.path.cmp(&right.path))
    });
}

fn confirm_duplicates(
    index: SizeCandidateIndex,
    cancelled: &AtomicBool,
    response: &mut FileScanResponse,
    report: &mut ScanUpdate<'_>,
) -> bool {
    let mut candidates = index.into_groups();
    candidates.sort_by_key(|group| Reverse(group.size_bytes));
    let candidate_count = candidates.len();
    response.duplicate_candidates = candidate_count.min(u32::MAX as usize) as u32;
    for (candidate_index, candidate) in candidates.into_iter().enumerate() {
        if cancelled.load(Ordering::Relaxed) {
            return true;
        }
        if response.duplicate_groups.len() >= RESULT_LIMIT {
            response.duplicates_truncated = candidate_index < candidate_count;
            break;
        }
        let mut quick_groups: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for path in candidate.paths {
            response.current_path = path.to_string_lossy().into_owned();
            match quick_fingerprint(&path, candidate.size_bytes, cancelled) {
                Ok(hash) => quick_groups.entry(hash).or_default().push(path),
                Err(ScanHashError::Cancelled) => return true,
                Err(ScanHashError::Io(error)) => {
                    response.skipped_files = response.skipped_files.saturating_add(1);
                    warn(response, format!("{}：{error}", path.display()));
                }
            }
            response.hashed_files = response.hashed_files.saturating_add(1);
            report(response, false);
        }
        for paths in quick_groups.into_values().filter(|paths| paths.len() > 1) {
            let mut hash_groups: HashMap<String, Vec<String>> = HashMap::new();
            for path in paths {
                response.current_path = path.to_string_lossy().into_owned();
                match cancellable_sha256(&path, cancelled) {
                    Ok(hash) => hash_groups
                        .entry(hash)
                        .or_default()
                        .push(path.to_string_lossy().into_owned()),
                    Err(ScanHashError::Cancelled) => return true,
                    Err(ScanHashError::Io(error)) => {
                        response.skipped_files = response.skipped_files.saturating_add(1);
                        warn(response, format!("{}：{error}", path.display()));
                    }
                }
                response.hashed_files = response.hashed_files.saturating_add(1);
                report(response, false);
            }
            for (sha256, mut paths) in hash_groups {
                if paths.len() < 2 {
                    continue;
                }
                paths.sort();
                response.duplicate_groups.push(DuplicateFileGroup {
                    id: format!("{sha256}:{}", candidate.size_bytes),
                    sha256,
                    size_bytes: candidate.size_bytes,
                    reclaimable_bytes: candidate
                        .size_bytes
                        .saturating_mul((paths.len() - 1) as u64),
                    paths,
                });
                response.duplicate_groups.sort_by(|left, right| {
                    right
                        .reclaimable_bytes
                        .cmp(&left.reclaimable_bytes)
                        .then_with(|| left.id.cmp(&right.id))
                });
                report(response, true);
            }
        }
        response.processed_candidate_groups = (candidate_index + 1).min(u32::MAX as usize) as u32;
        response.progress = ((candidate_index + 1) as f64 / candidate_count as f64) * 100.0;
        report(response, false);
    }
    if response.duplicate_groups.len() > RESULT_LIMIT {
        response.duplicates_truncated = true;
        response.duplicate_groups.truncate(RESULT_LIMIT);
    }
    false
}

fn finish(
    database: &Database,
    mut response: FileScanResponse,
    status: &str,
    report: &mut ScanUpdate<'_>,
) -> Result<FileScanResponse, String> {
    response.status = status.into();
    response.phase = "finished".into();
    response.current_path.clear();
    if status == "completed" {
        response.progress = 100.0;
    }
    let total_items = response.scanned_files.min(u32::MAX as u64) as u32;
    let failed_items = response
        .skipped_files
        .saturating_add(response.skipped_directories);
    let task_message = if status == "cancelled" {
        Some("扫描已停止，已保留当前找到的部分结果。".to_string())
    } else if response.warning_count > 0 {
        Some(format!(
            "扫描完成，{} 个项目无法读取或校验。",
            response.warning_count
        ))
    } else {
        None
    };
    response.error_message = task_message.clone();
    database
        .finish_scan_task(
            &response.task_id,
            status,
            response.progress,
            total_items,
            failed_items,
            task_message.as_deref(),
        )
        .map_err(|error| error.to_string())?;
    report(&response, true);
    log::info!(target: "filepilot::scan", "scan {} {}: {} files, {} duplicate groups, {} large files", response.task_id, status, response.scanned_files, response.duplicate_groups.len(), response.large_files.len());
    Ok(response)
}

fn warn(response: &mut FileScanResponse, message: String) {
    response.warning_count = response.warning_count.saturating_add(1);
    if response.warnings.len() < WARNING_LIMIT {
        log::warn!(target: "filepilot::scan", "{message}");
        response.warnings.push(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_confirmed_results_and_publishes_progress() {
        let directory = tempfile::tempdir().unwrap();
        let duplicate = vec![7_u8; 2 * 1024 * 1024];
        fs::write(directory.path().join("first.bin"), &duplicate).unwrap();
        fs::write(directory.path().join("second.bin"), &duplicate).unwrap();
        fs::write(
            directory.path().join("large.bin"),
            vec![8_u8; 3 * 1024 * 1024],
        )
        .unwrap();
        let database = Database::in_memory().unwrap();
        let task_id = database.create_task("file_scan").unwrap();
        let prepared = PreparedScan {
            task_id,
            roots: vec![directory.path().to_path_buf()],
            request: ScanRequest {
                drive_roots: Vec::new(),
                find_duplicates: true,
                find_large_files: true,
                duplicate_min_size_mb: 0,
                large_file_min_size_mb: 1,
            },
        };
        let mut update_count = 0;
        let response = execute(
            &database,
            prepared,
            Arc::new(AtomicBool::new(false)),
            |_| {
                update_count += 1;
            },
        )
        .unwrap();
        assert_eq!(response.status, "completed");
        assert_eq!(response.scanned_files, 3);
        assert_eq!(response.duplicate_groups.len(), 1);
        assert_eq!(response.large_files.len(), 3);
        assert!(update_count >= 2);
        assert_eq!(database.list_tasks().unwrap()[0].status, "completed");
    }

    #[test]
    fn cancellation_finishes_the_database_task() {
        let directory = tempfile::tempdir().unwrap();
        let database = Database::in_memory().unwrap();
        let task_id = database.create_task("file_scan").unwrap();
        let prepared = PreparedScan {
            task_id,
            roots: vec![directory.path().to_path_buf()],
            request: ScanRequest {
                drive_roots: Vec::new(),
                find_duplicates: true,
                find_large_files: true,
                duplicate_min_size_mb: 1,
                large_file_min_size_mb: 1,
            },
        };
        let response =
            execute(&database, prepared, Arc::new(AtomicBool::new(true)), |_| {}).unwrap();
        assert_eq!(response.status, "cancelled");
        assert_eq!(database.list_tasks().unwrap()[0].status, "cancelled");
    }
}
