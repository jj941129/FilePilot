use std::{path::Path, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileState {
    pub size_bytes: u64,
    pub modified_unix_ms: Option<i64>,
}

impl FileState {
    pub fn is_stable_against(self, previous: Self) -> bool {
        self == previous
    }
}

#[derive(Debug, Clone)]
pub struct RetrySchedule {
    delays: Vec<Duration>,
}

impl Default for RetrySchedule {
    fn default() -> Self {
        Self {
            delays: [1, 3, 10, 30, 60]
                .into_iter()
                .map(Duration::from_secs)
                .collect(),
        }
    }
}

impl RetrySchedule {
    pub fn delay_for_attempt(&self, attempt: usize) -> Duration {
        let index = attempt.min(self.delays.len() - 1);
        self.delays[index]
    }
}

pub fn has_temporary_extension(path: impl AsRef<Path>) -> bool {
    const TEMPORARY_EXTENSIONS: &[&str] = &["crdownload", "part", "partial", "tmp", "download"];
    path.as_ref()
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            TEMPORARY_EXTENSIONS
                .iter()
                .any(|candidate| extension.eq_ignore_ascii_case(candidate))
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_bounded_increasing_retry_delays() {
        let schedule = RetrySchedule::default();
        assert_eq!(schedule.delay_for_attempt(0), Duration::from_secs(1));
        assert_eq!(schedule.delay_for_attempt(3), Duration::from_secs(30));
        assert_eq!(schedule.delay_for_attempt(100), Duration::from_secs(60));
    }

    #[test]
    fn temporary_extensions_are_only_an_intake_hint() {
        assert!(has_temporary_extension("video.part"));
        assert!(has_temporary_extension("IMAGE.TMP"));
        assert!(!has_temporary_extension("report.pdf"));
    }
}
