use filepilot_core::TaskId;
use std::path::{Path, PathBuf};
use thiserror::Error;

mod local;

pub use local::{snapshot_file, LocalSafeFileOperations};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    AutoRename,
    Skip,
    Fail,
}

#[derive(Debug, Clone)]
pub struct MoveRequest {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub conflict_policy: ConflictPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlannedAction {
    Move,
    Skip,
}

#[derive(Debug, Clone)]
pub struct MovePlan {
    pub operation_id: TaskId,
    pub source: PathBuf,
    pub destination: PathBuf,
    pub action: PlannedAction,
}

impl MovePlan {
    pub fn prepare(request: MoveRequest) -> Result<Self, SafeFileError> {
        if !request.source.is_absolute() || !request.destination.is_absolute() {
            return Err(SafeFileError::AbsolutePathsRequired);
        }
        if request.source == request.destination {
            return Err(SafeFileError::SourceEqualsDestination);
        }
        if !request.source.is_file() {
            return Err(SafeFileError::SourceNotFile(request.source));
        }
        if !request.destination.parent().is_some_and(Path::is_dir) {
            return Err(SafeFileError::DestinationDirectoryMissing);
        }

        let mut action = PlannedAction::Move;
        let mut destination = request.destination;
        if destination.exists() {
            match request.conflict_policy {
                ConflictPolicy::Fail => return Err(SafeFileError::DestinationExists(destination)),
                ConflictPolicy::Skip => action = PlannedAction::Skip,
                ConflictPolicy::AutoRename => destination = available_destination(&destination)?,
            }
        }
        Ok(Self {
            operation_id: TaskId::new(),
            source: request.source,
            destination,
            action,
        })
    }
}

impl MovePlan {
    pub fn prepare_directory(request: MoveRequest) -> Result<Self, SafeFileError> {
        if !request.source.is_absolute() || !request.destination.is_absolute() {
            return Err(SafeFileError::AbsolutePathsRequired);
        }
        if request.source == request.destination {
            return Err(SafeFileError::SourceEqualsDestination);
        }
        if !request.source.is_dir() {
            return Err(SafeFileError::SourceNotDirectory(request.source));
        }
        if request.destination.starts_with(&request.source) {
            return Err(SafeFileError::Execution(
                "不能将文件夹移动到其自身内部。".into(),
            ));
        }
        if !request.destination.parent().is_some_and(Path::is_dir) {
            return Err(SafeFileError::DestinationDirectoryMissing);
        }
        let mut action = PlannedAction::Move;
        let mut destination = request.destination;
        if destination.exists() {
            match request.conflict_policy {
                ConflictPolicy::Fail => return Err(SafeFileError::DestinationExists(destination)),
                ConflictPolicy::Skip => action = PlannedAction::Skip,
                ConflictPolicy::AutoRename => destination = available_destination(&destination)?,
            }
        }
        Ok(Self {
            operation_id: TaskId::new(),
            source: request.source,
            destination,
            action,
        })
    }
}

fn available_destination(destination: &Path) -> Result<PathBuf, SafeFileError> {
    for sequence in 1..=9_999 {
        let candidate = numbered_destination(destination, sequence);
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err(SafeFileError::NoAvailableDestination(
        destination.to_path_buf(),
    ))
}

pub fn numbered_destination(destination: &Path, sequence: u32) -> PathBuf {
    let stem = destination
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("file");
    let extension = destination
        .extension()
        .and_then(|extension| extension.to_str());
    let file_name = match extension {
        Some(extension) => format!("{stem} ({sequence}).{extension}"),
        None => format!("{stem} ({sequence})"),
    };
    destination.with_file_name(file_name)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationReceipt {
    pub operation_id: TaskId,
    pub source: PathBuf,
    pub destination: PathBuf,
    pub source_removed: bool,
    pub snapshot: filepilot_core::FileSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryMoveReceipt {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub source_removed: bool,
}

pub trait SafeFileOperations {
    fn execute_move(&self, plan: MovePlan) -> Result<OperationReceipt, SafeFileError>;

    fn execute_move_with_progress(
        &self,
        plan: MovePlan,
        _progress: &mut dyn FnMut(u64),
    ) -> Result<OperationReceipt, SafeFileError> {
        self.execute_move(plan)
    }
}

#[derive(Debug, Error)]
pub enum SafeFileError {
    #[error("source and destination must be absolute paths")]
    AbsolutePathsRequired,
    #[error("source and destination must differ")]
    SourceEqualsDestination,
    #[error("source is not a regular file: {0}")]
    SourceNotFile(PathBuf),
    #[error("source is not a directory: {0}")]
    SourceNotDirectory(PathBuf),
    #[error("destination directory does not exist")]
    DestinationDirectoryMissing,
    #[error("destination already exists: {0}")]
    DestinationExists(PathBuf),
    #[error("could not find an available destination for {0}")]
    NoAvailableDestination(PathBuf),
    #[error("safe file operation failed: {0}")]
    Execution(String),
    #[error("skipped plans cannot be executed")]
    SkippedPlan,
    #[error("source file changed while it was being copied")]
    SourceChanged,
    #[error("copied file verification failed")]
    VerificationFailed,
    #[error("I/O error during {operation}: {source}")]
    Io {
        operation: String,
        #[source]
        source: std::io::Error,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_rename_never_selects_an_existing_file() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("source.pdf");
        let destination = directory.path().join("report.pdf");
        let numbered = directory.path().join("report (1).pdf");
        std::fs::write(&source, "source").unwrap();
        std::fs::write(&destination, "existing").unwrap();
        std::fs::write(&numbered, "also existing").unwrap();

        let plan = MovePlan::prepare(MoveRequest {
            source,
            destination,
            conflict_policy: ConflictPolicy::AutoRename,
        })
        .unwrap();
        assert_eq!(plan.destination, directory.path().join("report (2).pdf"));
    }

    #[test]
    fn fail_policy_rejects_conflicts() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("source.txt");
        let destination = directory.path().join("target.txt");
        std::fs::write(&source, "source").unwrap();
        std::fs::write(&destination, "target").unwrap();

        let result = MovePlan::prepare(MoveRequest {
            source,
            destination,
            conflict_policy: ConflictPolicy::Fail,
        });
        assert!(matches!(result, Err(SafeFileError::DestinationExists(_))));
    }
}
