use crate::{
    DirectoryMoveReceipt, MovePlan, OperationReceipt, PlannedAction, SafeFileError,
    SafeFileOperations,
};
use filepilot_core::FileSnapshot;
use sha2::{Digest, Sha256};
use std::{
    fmt::Write as _,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

impl LocalSafeFileOperations {
    pub fn execute_directory_move(
        &self,
        plan: MovePlan,
        progress: &mut dyn FnMut(u64),
    ) -> Result<DirectoryMoveReceipt, SafeFileError> {
        if plan.action == PlannedAction::Skip {
            return Err(SafeFileError::SkippedPlan);
        }
        match move_without_overwrite(&plan.source, &plan.destination) {
            Ok(()) => Ok(DirectoryMoveReceipt {
                source: plan.source,
                destination: plan.destination,
                source_removed: true,
            }),
            Err(error) if is_cross_device(&error) => cross_volume_directory_move(&plan, progress),
            Err(error) => Err(io_failure("moving directory without replacement", error)),
        }
    }
}

pub struct LocalSafeFileOperations;

impl SafeFileOperations for LocalSafeFileOperations {
    fn execute_move(&self, plan: MovePlan) -> Result<OperationReceipt, SafeFileError> {
        self.execute_move_with_progress(plan, &mut |_| {})
    }

    fn execute_move_with_progress(
        &self,
        plan: MovePlan,
        progress: &mut dyn FnMut(u64),
    ) -> Result<OperationReceipt, SafeFileError> {
        if plan.action == PlannedAction::Skip {
            return Err(SafeFileError::SkippedPlan);
        }
        let source_snapshot = snapshot_file(&plan.source)?;
        match move_without_overwrite(&plan.source, &plan.destination) {
            Ok(()) => Ok(OperationReceipt {
                operation_id: plan.operation_id,
                source: plan.source,
                destination: plan.destination.clone(),
                source_removed: true,
                snapshot: snapshot_file(&plan.destination)?,
            }),
            Err(error) if is_cross_device(&error) => {
                cross_volume_move(&plan, &source_snapshot, progress)
            }
            Err(error) => Err(io_failure("moving file without replacement", error)),
        }
    }
}

pub fn snapshot_file(path: &Path) -> Result<FileSnapshot, SafeFileError> {
    let metadata =
        fs::metadata(path).map_err(|error| io_failure("reading file metadata", error))?;
    let modified_unix_ms = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .and_then(|duration| i64::try_from(duration.as_millis()).ok());
    Ok(FileSnapshot {
        path: path.to_path_buf(),
        size_bytes: metadata.len(),
        modified_unix_ms,
        sha256: None,
    })
}

fn cross_volume_move(
    plan: &MovePlan,
    source_snapshot: &FileSnapshot,
    progress: &mut dyn FnMut(u64),
) -> Result<OperationReceipt, SafeFileError> {
    let file_name = plan
        .destination
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let temporary = plan
        .destination
        .with_file_name(format!(".{file_name}.filepilot-{}.tmp", plan.operation_id));
    let result = copy_and_verify(&plan.source, &temporary, source_snapshot, progress);
    let sha256 = match result {
        Ok(sha256) => sha256,
        Err(error) => {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
    };
    move_without_overwrite(&temporary, &plan.destination)
        .map_err(|error| io_failure("committing verified copy", error))?;
    let mut snapshot = snapshot_file(&plan.destination)?;
    snapshot.sha256 = Some(sha256);
    let source_removed = match fs::remove_file(&plan.source) {
        Ok(()) => true,
        Err(error) => {
            log::warn!("verified destination was kept because source removal failed: {error}");
            false
        }
    };
    Ok(OperationReceipt {
        operation_id: plan.operation_id,
        source: plan.source.clone(),
        destination: plan.destination.clone(),
        source_removed,
        snapshot,
    })
}

fn copy_and_verify(
    source_path: &Path,
    destination: &Path,
    source_snapshot: &FileSnapshot,
    progress: &mut dyn FnMut(u64),
) -> Result<String, SafeFileError> {
    let mut source =
        File::open(source_path).map_err(|error| io_failure("opening source", error))?;
    let mut target = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(|error| io_failure("creating temporary output", error))?;
    let mut source_hasher = Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    let mut copied_bytes = 0_u64;
    loop {
        let read = source
            .read(&mut buffer)
            .map_err(|error| io_failure("reading source during copy", error))?;
        if read == 0 {
            break;
        }
        target
            .write_all(&buffer[..read])
            .map_err(|error| io_failure("writing temporary output", error))?;
        source_hasher.update(&buffer[..read]);
        copied_bytes = copied_bytes.saturating_add(read as u64);
        progress(copied_bytes);
    }
    target
        .sync_all()
        .map_err(|error| io_failure("flushing temporary output", error))?;
    drop(target);
    let mut source_hash = String::with_capacity(64);
    for byte in source_hasher.finalize() {
        write!(&mut source_hash, "{byte:02x}").expect("writing to a string cannot fail");
    }
    let target_hash = sha256_file(destination)?;
    if source_hash != target_hash {
        return Err(SafeFileError::VerificationFailed);
    }
    let current_source = snapshot_file(source_path)?;
    if current_source.size_bytes != source_snapshot.size_bytes
        || current_source.modified_unix_ms != source_snapshot.modified_unix_ms
    {
        return Err(SafeFileError::SourceChanged);
    }
    Ok(target_hash)
}

struct DirectoryFile {
    source: PathBuf,
    relative: PathBuf,
    snapshot: FileSnapshot,
}

fn cross_volume_directory_move(
    plan: &MovePlan,
    progress: &mut dyn FnMut(u64),
) -> Result<DirectoryMoveReceipt, SafeFileError> {
    let (directories, files) = collect_directory_contents(&plan.source)?;
    let file_name = plan
        .destination
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("directory");
    let temporary = plan
        .destination
        .with_file_name(format!(".{file_name}.filepilot-{}.tmp", plan.operation_id));
    fs::create_dir(&temporary)
        .map_err(|error| io_failure("creating directory staging area", error))?;
    let result = (|| -> Result<(), SafeFileError> {
        for relative in directories {
            fs::create_dir_all(temporary.join(relative))
                .map_err(|error| io_failure("creating staged subdirectory", error))?;
        }
        let mut completed_bytes = 0_u64;
        for file in files {
            let file_size = file.snapshot.size_bytes;
            let mut file_progress = |current_file_bytes: u64| {
                progress(completed_bytes.saturating_add(current_file_bytes));
            };
            copy_and_verify(
                &file.source,
                &temporary.join(file.relative),
                &file.snapshot,
                &mut file_progress,
            )?;
            completed_bytes = completed_bytes.saturating_add(file_size);
            progress(completed_bytes);
        }
        move_without_overwrite(&temporary, &plan.destination)
            .map_err(|error| io_failure("committing verified directory", error))?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&temporary);
        return Err(error);
    }
    let source_removed = match fs::remove_dir_all(&plan.source) {
        Ok(()) => true,
        Err(error) => {
            log::warn!(
                "verified destination directory was kept because source removal failed: {error}"
            );
            false
        }
    };
    Ok(DirectoryMoveReceipt {
        source: plan.source.clone(),
        destination: plan.destination.clone(),
        source_removed,
    })
}

fn collect_directory_contents(
    root: &Path,
) -> Result<(Vec<PathBuf>, Vec<DirectoryFile>), SafeFileError> {
    let mut pending = vec![root.to_path_buf()];
    let mut directories = Vec::new();
    let mut files = Vec::new();
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory)
            .map_err(|error| io_failure("reading source directory", error))?
        {
            let entry =
                entry.map_err(|error| io_failure("reading source directory entry", error))?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .map_err(|error| io_failure("reading source entry type", error))?;
            if file_type.is_symlink() {
                return Err(SafeFileError::Execution(format!(
                    "文件夹包含链接，为避免移动链接目标，已停止：{}",
                    path.display()
                )));
            }
            let relative = path
                .strip_prefix(root)
                .map_err(|error| SafeFileError::Execution(error.to_string()))?
                .to_path_buf();
            if file_type.is_dir() {
                directories.push(relative);
                pending.push(path);
            } else if file_type.is_file() {
                let snapshot = snapshot_file(&path)?;
                files.push(DirectoryFile {
                    source: path,
                    relative,
                    snapshot,
                });
            }
        }
    }
    Ok((directories, files))
}

fn sha256_file(path: &Path) -> Result<String, SafeFileError> {
    let mut file =
        File::open(path).map_err(|error| io_failure("opening file for hashing", error))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 128 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| io_failure("hashing file", error))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let mut encoded = String::with_capacity(64);
    for byte in hasher.finalize() {
        write!(&mut encoded, "{byte:02x}").expect("writing to a string cannot fail");
    }
    Ok(encoded)
}

fn io_failure(operation: &str, source: io::Error) -> SafeFileError {
    SafeFileError::Io {
        operation: operation.into(),
        source,
    }
}

#[cfg(windows)]
fn move_without_overwrite(source: &Path, destination: &Path) -> io::Result<()> {
    use std::{iter, os::windows::ffi::OsStrExt};

    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(existing: *const u16, target: *const u16, flags: u32) -> i32;
    }

    let source: Vec<u16> = source
        .as_os_str()
        .encode_wide()
        .chain(iter::once(0))
        .collect();
    let destination: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(iter::once(0))
        .collect();
    let result = unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0x0000_0008) };
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn move_without_overwrite(source: &Path, destination: &Path) -> io::Result<()> {
    fs::hard_link(source, destination)?;
    fs::remove_file(source)
}

#[cfg(windows)]
fn is_cross_device(error: &io::Error) -> bool {
    error.raw_os_error() == Some(17)
}

#[cfg(not(windows))]
fn is_cross_device(error: &io::Error) -> bool {
    error.raw_os_error() == Some(18)
}
