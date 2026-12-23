use filepilot_core::FileSnapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoBlocker {
    OutputMissing,
    OutputChanged,
    OriginalLocationOccupied,
    BackupUnavailable,
    ActiveTaskConflict,
}

pub struct UndoPrecheck {
    pub expected_output: FileSnapshot,
    pub current_output: Option<FileSnapshot>,
    pub original_location_occupied: bool,
    pub backup_verified: bool,
    pub active_task_conflict: bool,
}

impl UndoPrecheck {
    pub fn blockers(&self) -> Vec<UndoBlocker> {
        let mut blockers = Vec::new();
        match &self.current_output {
            None => blockers.push(UndoBlocker::OutputMissing),
            Some(current) if !matches_expected(&self.expected_output, current) => {
                blockers.push(UndoBlocker::OutputChanged);
            }
            _ => {}
        }
        if self.original_location_occupied {
            blockers.push(UndoBlocker::OriginalLocationOccupied);
        }
        if !self.backup_verified {
            blockers.push(UndoBlocker::BackupUnavailable);
        }
        if self.active_task_conflict {
            blockers.push(UndoBlocker::ActiveTaskConflict);
        }
        blockers
    }

    pub fn is_safe(&self) -> bool {
        self.blockers().is_empty()
    }
}

fn matches_expected(expected: &FileSnapshot, current: &FileSnapshot) -> bool {
    expected.path == current.path
        && expected.size_bytes == current.size_bytes
        && match (&expected.sha256, &current.sha256) {
            (Some(expected), Some(current)) => expected == current,
            _ => expected.modified_unix_ms == current.modified_unix_ms,
        }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn snapshot(size_bytes: u64) -> FileSnapshot {
        FileSnapshot {
            path: PathBuf::from("output.txt"),
            size_bytes,
            modified_unix_ms: Some(1),
            sha256: None,
        }
    }

    #[test]
    fn never_undoes_over_changed_or_conflicting_files() {
        let check = UndoPrecheck {
            expected_output: snapshot(10),
            current_output: Some(snapshot(20)),
            original_location_occupied: true,
            backup_verified: true,
            active_task_conflict: false,
        };
        assert_eq!(
            check.blockers(),
            vec![
                UndoBlocker::OutputChanged,
                UndoBlocker::OriginalLocationOccupied
            ]
        );
        assert!(!check.is_safe());
    }
}
