use log::{LevelFilter, Log, Metadata, Record};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use thiserror::Error;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

struct FileLogger {
    writer: Mutex<LogWriter>,
}

struct LogWriter {
    file: Option<File>,
    path: PathBuf,
    previous_path: PathBuf,
    size: u64,
}

impl LogWriter {
    fn open(path: PathBuf) -> Result<Self, LoggingError> {
        let previous_path = path.with_extension("previous.log");
        let mut writer = Self {
            file: None,
            path,
            previous_path,
            size: 0,
        };
        if writer.size_on_disk() >= MAX_LOG_BYTES {
            writer.rotate()?;
        }
        writer.reopen()?;
        Ok(writer)
    }

    fn size_on_disk(&self) -> u64 {
        fs::metadata(&self.path)
            .map(|metadata| metadata.len())
            .unwrap_or(0)
    }

    fn reopen(&mut self) -> io::Result<()> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        self.size = file.metadata()?.len();
        self.file = Some(file);
        Ok(())
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file.take();
        match fs::remove_file(&self.previous_path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        if self.path.exists() {
            fs::rename(&self.path, &self.previous_path)?;
        }
        self.size = 0;
        Ok(())
    }

    fn write(&mut self, line: &str) -> io::Result<()> {
        if self.file.is_none() {
            self.reopen()?;
        }
        if self.size >= MAX_LOG_BYTES {
            self.rotate()?;
            self.reopen()?;
        }
        let file = self
            .file
            .as_mut()
            .ok_or_else(|| io::Error::other("log file is closed"))?;
        writeln!(file, "{line}")?;
        file.flush()?;
        self.size = file.metadata()?.len();
        Ok(())
    }
}

impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= LevelFilter::Info
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{} {:<5} {} - {}",
            timestamp(),
            record.level(),
            record.target(),
            record.args()
        );
        if let Ok(mut writer) = self.writer.lock() {
            if let Err(error) = writer.write(&line) {
                eprintln!("FilePilot log write failed: {error}; original message: {line}");
            }
        }
    }

    fn flush(&self) {
        if let Ok(mut writer) = self.writer.lock() {
            if let Some(file) = writer.file.as_mut() {
                let _ = file.flush();
            }
        }
    }
}

pub fn init(directory: impl AsRef<Path>) -> Result<PathBuf, LoggingError> {
    let directory = directory.as_ref();
    fs::create_dir_all(directory)?;
    let path = directory.join("filepilot.log");
    let writer = LogWriter::open(path.clone())?;
    log::set_boxed_logger(Box::new(FileLogger {
        writer: Mutex::new(writer),
    }))?;
    log::set_max_level(LevelFilter::Info);
    Ok(path)
}

pub fn emergency(message: &str) -> PathBuf {
    let directory = std::env::temp_dir().join("FilePilot").join("logs");
    let path = directory.join("startup-error.log");
    if fs::create_dir_all(&directory).is_ok() {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(file, "{} ERROR startup - {}", timestamp(), message);
            let _ = file.flush();
        }
    }
    path
}

fn timestamp() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "unknown-time".into())
}

#[derive(Debug, Error)]
pub enum LoggingError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("logger has already been initialized: {0}")]
    SetLogger(#[from] log::SetLoggerError),
}
