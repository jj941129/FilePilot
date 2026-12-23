use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fmt,
    fmt::Write as _,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

const SAMPLE_BYTES: usize = 64 * 1024;
const HASH_BUFFER_BYTES: usize = 1024 * 1024;

#[derive(Debug)]
pub enum ScanHashError {
    Io(std::io::Error),
    Cancelled,
}

impl fmt::Display for ScanHashError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(formatter),
            Self::Cancelled => formatter.write_str("文件校验已取消"),
        }
    }
}

impl std::error::Error for ScanHashError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Cancelled => None,
        }
    }
}

impl From<std::io::Error> for ScanHashError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

pub fn quick_fingerprint(
    path: &Path,
    size_bytes: u64,
    cancelled: &AtomicBool,
) -> Result<String, ScanHashError> {
    ensure_running(cancelled)?;
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    hasher.update(size_bytes.to_le_bytes());
    let first_length = SAMPLE_BYTES.min(size_bytes as usize);
    let mut buffer = vec![0_u8; first_length];
    file.read_exact(&mut buffer)?;
    hasher.update(&buffer);
    ensure_running(cancelled)?;
    if size_bytes > SAMPLE_BYTES as u64 {
        file.seek(SeekFrom::Start(size_bytes - SAMPLE_BYTES as u64))?;
        buffer.resize(SAMPLE_BYTES, 0);
        file.read_exact(&mut buffer)?;
        hasher.update(&buffer);
    }
    ensure_running(cancelled)?;
    Ok(encode_hash(hasher))
}

pub fn cancellable_sha256(path: &Path, cancelled: &AtomicBool) -> Result<String, ScanHashError> {
    ensure_running(cancelled)?;
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; HASH_BUFFER_BYTES];
    loop {
        ensure_running(cancelled)?;
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    ensure_running(cancelled)?;
    Ok(encode_hash(hasher))
}

fn ensure_running(cancelled: &AtomicBool) -> Result<(), ScanHashError> {
    if cancelled.load(Ordering::Relaxed) {
        Err(ScanHashError::Cancelled)
    } else {
        Ok(())
    }
}

fn encode_hash(hasher: Sha256) -> String {
    let mut encoded = String::with_capacity(64);
    for byte in hasher.finalize() {
        write!(&mut encoded, "{byte:02x}").expect("writing to a string cannot fail");
    }
    encoded
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub path: PathBuf,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SizeCandidateGroup {
    pub size_bytes: u64,
    pub paths: Vec<PathBuf>,
}

#[derive(Default)]
pub struct SizeCandidateIndex {
    unique: BTreeMap<u64, PathBuf>,
    candidates: BTreeMap<u64, Vec<PathBuf>>,
}

impl SizeCandidateIndex {
    pub fn insert(&mut self, entry: FileEntry) {
        if let Some(paths) = self.candidates.get_mut(&entry.size_bytes) {
            paths.push(entry.path);
            return;
        }
        if let Some(first) = self.unique.remove(&entry.size_bytes) {
            self.candidates
                .insert(entry.size_bytes, vec![first, entry.path]);
        } else {
            self.unique.insert(entry.size_bytes, entry.path);
        }
    }

    pub fn into_groups(self) -> Vec<SizeCandidateGroup> {
        self.candidates
            .into_iter()
            .map(|(size_bytes, paths)| SizeCandidateGroup { size_bytes, paths })
            .collect()
    }
}

pub fn group_size_candidates(
    entries: impl IntoIterator<Item = FileEntry>,
) -> Vec<SizeCandidateGroup> {
    let mut index = SizeCandidateIndex::default();
    for entry in entries {
        index.insert(entry);
    }
    index.into_groups()
}

pub trait ContentHasher {
    type Error;

    fn sha256(&self, path: &std::path::Path) -> Result<String, Self::Error>;
}

pub struct Sha256ContentHasher;

impl ContentHasher for Sha256ContentHasher {
    type Error = std::io::Error;

    fn sha256(&self, path: &std::path::Path) -> Result<String, Self::Error> {
        let mut file = File::open(path)?;
        let mut hasher = Sha256::new();
        let mut buffer = [0_u8; 128 * 1024];
        loop {
            let read = file.read(&mut buffer)?;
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_equal_size_files_become_hash_candidates() {
        let entries = vec![
            FileEntry {
                path: "a.bin".into(),
                size_bytes: 10,
            },
            FileEntry {
                path: "b.bin".into(),
                size_bytes: 10,
            },
            FileEntry {
                path: "c.bin".into(),
                size_bytes: 20,
            },
        ];
        let groups = group_size_candidates(entries);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].paths.len(), 2);
    }

    #[test]
    fn quick_fingerprints_are_stable_for_identical_content() {
        let directory = tempfile::tempdir().unwrap();
        let first = directory.path().join("first.bin");
        let second = directory.path().join("second.bin");
        let content = vec![42_u8; SAMPLE_BYTES * 3];
        std::fs::write(&first, &content).unwrap();
        std::fs::write(&second, &content).unwrap();
        let cancelled = AtomicBool::new(false);
        let first_hash = quick_fingerprint(&first, content.len() as u64, &cancelled).unwrap();
        let second_hash = quick_fingerprint(&second, content.len() as u64, &cancelled).unwrap();
        assert_eq!(first_hash, second_hash);
    }

    #[test]
    fn hashing_honours_an_existing_cancellation_signal() {
        let cancelled = AtomicBool::new(true);
        let result = cancellable_sha256(Path::new("not-used.bin"), &cancelled);
        assert!(matches!(result, Err(ScanHashError::Cancelled)));
    }
}
