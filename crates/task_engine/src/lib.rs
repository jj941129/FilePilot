use filepilot_core::{OperationKind, TaskId, TaskStatus};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub parent_id: Option<TaskId>,
    pub kind: OperationKind,
    pub status: TaskStatus,
    pub progress: f32,
    pub retry_count: u32,
    pub error: Option<TaskError>,
}

impl Task {
    pub fn new(kind: OperationKind) -> Self {
        Self {
            id: TaskId::new(),
            parent_id: None,
            kind,
            status: TaskStatus::Pending,
            progress: 0.0,
            retry_count: 0,
            error: None,
        }
    }

    pub fn with_parent(mut self, parent_id: TaskId) -> Self {
        self.parent_id = Some(parent_id);
        self
    }

    pub fn can_transition_to(&self, next: TaskStatus) -> bool {
        use TaskStatus as Status;
        self.status == next
            || matches!(
                (self.status, next),
                (
                    Status::Pending,
                    Status::Running | Status::Skipped | Status::Cancelled
                ) | (
                    Status::Running,
                    Status::Completed
                        | Status::PartiallyCompleted
                        | Status::Failed
                        | Status::Cancelled
                ) | (
                    Status::PartiallyCompleted,
                    Status::Pending | Status::Running | Status::Completed | Status::Failed
                ) | (
                    Status::Failed,
                    Status::Pending | Status::Skipped | Status::Cancelled
                ) | (Status::Skipped | Status::Cancelled, Status::Pending)
                    | (Status::Completed, Status::UndoPending | Status::UndoExpired)
                    | (Status::UndoPending, Status::Undone | Status::Completed)
            )
    }

    pub fn transition_to(&mut self, next: TaskStatus) -> Result<(), TaskTransitionError> {
        if !self.can_transition_to(next) {
            return Err(TaskTransitionError::InvalidTransition {
                from: self.status,
                to: next,
            });
        }
        self.status = next;
        Ok(())
    }

    pub fn set_progress(&mut self, progress: f32) -> Result<(), TaskTransitionError> {
        if !progress.is_finite() || !(0.0..=100.0).contains(&progress) {
            return Err(TaskTransitionError::InvalidProgress(progress));
        }
        if !matches!(self.status, TaskStatus::Pending | TaskStatus::Running) {
            return Err(TaskTransitionError::NotProgressable(self.status));
        }
        self.progress = progress;
        Ok(())
    }

    pub fn complete(&mut self) -> Result<(), TaskTransitionError> {
        self.set_progress(100.0)?;
        self.transition_to(TaskStatus::Completed)
    }

    pub fn retry(&mut self) -> Result<(), TaskTransitionError> {
        self.transition_to(TaskStatus::Pending)?;
        self.retry_count += 1;
        self.progress = 0.0;
        self.error = None;
        Ok(())
    }
}

#[derive(Debug, Error, PartialEq)]
pub enum TaskTransitionError {
    #[error("cannot transition task from {from:?} to {to:?}")]
    InvalidTransition { from: TaskStatus, to: TaskStatus },
    #[error("task progress must be between 0 and 100, got {0}")]
    InvalidProgress(f32),
    #[error("cannot update progress while task is {0:?}")]
    NotProgressable(TaskStatus),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_happy_path() {
        let mut task = Task::new(OperationKind::Organize);
        task.transition_to(TaskStatus::Running).unwrap();
        task.set_progress(45.0).unwrap();
        task.complete().unwrap();
        assert_eq!(task.status, TaskStatus::Completed);
        assert_eq!(task.progress, 100.0);
    }

    #[test]
    fn retries_failed_tasks_without_losing_the_count() {
        let mut task = Task::new(OperationKind::Move);
        task.transition_to(TaskStatus::Running).unwrap();
        task.transition_to(TaskStatus::Failed).unwrap();
        task.retry().unwrap();
        assert_eq!(task.status, TaskStatus::Pending);
        assert_eq!(task.retry_count, 1);
    }

    #[test]
    fn rejects_invalid_transitions_and_progress() {
        let mut task = Task::new(OperationKind::Move);
        assert!(task.complete().is_err());
        assert!(task.set_progress(101.0).is_err());
        assert!(task.set_progress(f32::NAN).is_err());
        task.transition_to(TaskStatus::Running).unwrap();
        task.transition_to(TaskStatus::Completed).unwrap();
        assert!(task.transition_to(TaskStatus::Running).is_err());
    }

    #[test]
    fn completed_tasks_can_be_undone() {
        let mut task = Task::new(OperationKind::Move);
        task.transition_to(TaskStatus::Running).unwrap();
        task.transition_to(TaskStatus::Completed).unwrap();
        task.transition_to(TaskStatus::UndoPending).unwrap();
        task.transition_to(TaskStatus::Undone).unwrap();
        assert_eq!(task.status, TaskStatus::Undone);
    }
}
