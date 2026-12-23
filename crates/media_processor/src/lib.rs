use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaFormat {
    Mp4,
    Mov,
    Mkv,
    Webm,
    Mp3,
    Wav,
    Aac,
    Flac,
    Ogg,
    Opus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitMode {
    Fast,
    Precise,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MediaOperation {
    Convert { output_format: MediaFormat },
    ExtractAudio { output_format: MediaFormat },
    SplitByDuration { seconds: u64, mode: SplitMode },
    SplitByCount { count: u32, mode: SplitMode },
}

#[derive(Debug, Clone)]
pub struct MediaProcessRequest {
    pub source: PathBuf,
    pub output_directory: PathBuf,
    pub operation: MediaOperation,
    pub quality_preset: Option<String>,
}

pub trait MediaEngine {
    type Error;
    type Progress;

    fn execute(
        &self,
        request: MediaProcessRequest,
        progress: &Self::Progress,
    ) -> Result<Vec<PathBuf>, Self::Error>;
}
