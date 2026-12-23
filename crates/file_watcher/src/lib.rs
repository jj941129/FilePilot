use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchEventKind {
    Created,
    Modified,
    Renamed,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchEvent {
    pub kind: WatchEventKind,
    pub path: PathBuf,
    pub previous_path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct WatchRequest {
    pub root: PathBuf,
    pub include_subdirectories: bool,
}

pub trait FileWatcher {
    type Error;

    fn watch(&mut self, request: WatchRequest) -> Result<(), Self::Error>;
    fn unwatch(&mut self, root: &std::path::Path) -> Result<(), Self::Error>;
    fn next_event(&mut self) -> Result<Option<WatchEvent>, Self::Error>;
}
