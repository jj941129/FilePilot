use std::{
    fs,
    path::{Path, PathBuf},
};
use thiserror::Error;

#[derive(Debug, Clone)]
pub struct AuthorizedDirectory {
    root: PathBuf,
    include_subdirectories: bool,
    excluded_paths: Vec<PathBuf>,
}

impl AuthorizedDirectory {
    pub fn new(root: impl AsRef<Path>, include_subdirectories: bool) -> Result<Self, AccessError> {
        let root = root.as_ref();
        if !root.is_absolute() {
            return Err(AccessError::NotAbsolute(root.to_path_buf()));
        }
        if !root.is_dir() {
            return Err(AccessError::NotDirectory(root.to_path_buf()));
        }
        Ok(Self {
            root: fs::canonicalize(root)?,
            include_subdirectories,
            excluded_paths: Vec::new(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn exclude(&mut self, path: impl AsRef<Path>) -> Result<(), AccessError> {
        let path = fs::canonicalize(path)?;
        if path == self.root || !path.starts_with(&self.root) {
            return Err(AccessError::InvalidExclusion(path));
        }
        if !self.excluded_paths.contains(&path) {
            self.excluded_paths.push(path);
        }
        Ok(())
    }

    pub fn authorize_existing(&self, path: impl AsRef<Path>) -> Result<PathBuf, AccessError> {
        let path = fs::canonicalize(path)?;
        if !path.starts_with(&self.root) {
            return Err(AccessError::OutsideAuthorizedRoot(path));
        }
        if self
            .excluded_paths
            .iter()
            .any(|excluded| path.starts_with(excluded))
        {
            return Err(AccessError::Excluded(path));
        }
        if !self.include_subdirectories && path.parent() != Some(self.root.as_path()) {
            return Err(AccessError::SubdirectoryNotAllowed(path));
        }
        Ok(path)
    }
}

#[derive(Debug, Error)]
pub enum AccessError {
    #[error("authorized directory must be absolute: {0}")]
    NotAbsolute(PathBuf),
    #[error("authorized directory is not a directory: {0}")]
    NotDirectory(PathBuf),
    #[error("excluded path must be inside and different from the authorized root: {0}")]
    InvalidExclusion(PathBuf),
    #[error("path is outside the authorized root: {0}")]
    OutsideAuthorizedRoot(PathBuf),
    #[error("path belongs to an excluded directory: {0}")]
    Excluded(PathBuf),
    #[error("subdirectory access is disabled for this path: {0}")]
    SubdirectoryNotAllowed(PathBuf),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
