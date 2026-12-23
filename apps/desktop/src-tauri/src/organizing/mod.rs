mod auto;
mod commands;
mod execute;
mod model;
mod preview;
mod undo;

pub use auto::start_auto_organizer;
pub use commands::*;

use model::{OrganizationProgress, PlannedItem};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[derive(Clone)]
struct StoredPreview {
    source_roots: Vec<PathBuf>,
    output_root: PathBuf,
    items: Vec<PlannedItem>,
}

#[derive(Clone, Default)]
pub struct OrganizerState {
    previews: Arc<Mutex<HashMap<String, StoredPreview>>>,
    progress: Arc<Mutex<Option<OrganizationProgress>>>,
}

impl OrganizerState {
    fn begin_progress(&self, progress: OrganizationProgress) -> Result<(), String> {
        let mut current = self
            .progress
            .lock()
            .map_err(|_| "整理进度状态不可用。".to_string())?;
        if current
            .as_ref()
            .is_some_and(|progress| progress.status == "running")
        {
            return Err("已有整理任务正在执行，请等待完成。".into());
        }
        *current = Some(progress);
        Ok(())
    }

    fn publish_progress(&self, progress: OrganizationProgress) -> Result<(), String> {
        *self
            .progress
            .lock()
            .map_err(|_| "整理进度状态不可用。".to_string())? = Some(progress);
        Ok(())
    }

    pub fn current_progress(&self) -> Option<OrganizationProgress> {
        self.progress.lock().ok()?.clone()
    }

    pub(crate) fn discard_preview(&self, preview_id: &str) {
        if let Ok(mut previews) = self.previews.lock() {
            previews.remove(preview_id);
        }
    }
}
