use super::model::FileScanResponse;
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

struct ActiveScan {
    task_id: String,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
struct ScanStateInner {
    active: Option<ActiveScan>,
    latest: Option<FileScanResponse>,
}

#[derive(Clone, Default)]
pub struct FileScanState {
    inner: Arc<Mutex<ScanStateInner>>,
}

impl FileScanState {
    pub fn begin(&self, response: FileScanResponse) -> Result<Arc<AtomicBool>, String> {
        let mut inner = self.inner.lock().map_err(|_| "扫描状态锁已损坏。")?;
        if let Some(active) = &inner.active {
            return Err(format!(
                "扫描任务 {} 仍在进行，请先停止或等待完成。",
                active.task_id
            ));
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        inner.active = Some(ActiveScan {
            task_id: response.task_id.clone(),
            cancelled: cancelled.clone(),
        });
        inner.latest = Some(response);
        Ok(cancelled)
    }

    pub fn publish(&self, response: FileScanResponse) {
        if let Ok(mut inner) = self.inner.lock() {
            let finished = !matches!(response.status.as_str(), "running" | "cancelling");
            if finished
                && inner
                    .active
                    .as_ref()
                    .is_some_and(|active| active.task_id == response.task_id)
            {
                inner.active = None;
            }
            inner.latest = Some(response);
        }
    }

    pub fn request_cancel(&self, task_id: &str) -> Result<FileScanResponse, String> {
        let mut inner = self.inner.lock().map_err(|_| "扫描状态锁已损坏。")?;
        let active = inner
            .active
            .as_ref()
            .filter(|active| active.task_id == task_id)
            .ok_or("该扫描任务已结束或不存在，请刷新结果。")?;
        active.cancelled.store(true, Ordering::Relaxed);
        let response = inner.latest.as_mut().ok_or("扫描进度暂不可用。")?;
        response.status = "cancelling".into();
        response.current_path = "正在停止，当前文件处理完成后立即结束。".into();
        Ok(response.clone())
    }

    pub fn latest(&self) -> Option<FileScanResponse> {
        self.inner.lock().ok()?.latest.clone()
    }

    pub fn result_paths(
        &self,
        task_id: &str,
        require_finished: bool,
    ) -> Result<HashSet<String>, String> {
        let inner = self.inner.lock().map_err(|_| "扫描状态锁已损坏。")?;
        let response = inner
            .latest
            .as_ref()
            .filter(|response| response.task_id == task_id)
            .ok_or("扫描结果已不可用，请重新扫描。")?;
        if require_finished && matches!(response.status.as_str(), "running" | "cancelling") {
            return Err("扫描仍在进行，请等待完成或停止后再删除文件。".into());
        }
        let mut paths = HashSet::new();
        for group in &response.duplicate_groups {
            paths.extend(group.paths.iter().cloned());
        }
        paths.extend(response.large_files.iter().map(|file| file.path.clone()));
        Ok(paths)
    }

    pub fn remove_deleted_files(
        &self,
        task_id: &str,
        deleted_paths: &HashSet<String>,
    ) -> Option<FileScanResponse> {
        let mut inner = self.inner.lock().ok()?;
        let response = inner
            .latest
            .as_mut()
            .filter(|response| response.task_id == task_id)?;
        response
            .large_files
            .retain(|file| !deleted_paths.contains(&file.path));
        for group in &mut response.duplicate_groups {
            group.paths.retain(|path| !deleted_paths.contains(path));
            group.reclaimable_bytes = group
                .size_bytes
                .saturating_mul(group.paths.len().saturating_sub(1) as u64);
        }
        response
            .duplicate_groups
            .retain(|group| group.paths.len() > 1);
        Some(response.clone())
    }
}
