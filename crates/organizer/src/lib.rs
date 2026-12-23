use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileCategory {
    Image,
    Document,
    Video,
    Audio,
    Archive,
    Other,
}

impl FileCategory {
    pub fn from_path(path: &Path) -> Self {
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        match extension.as_str() {
            "jpg" | "jpeg" | "png" | "webp" | "bmp" | "tif" | "tiff" | "gif" => Self::Image,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" => {
                Self::Document
            }
            "mp4" | "mov" | "mkv" | "webm" | "avi" => Self::Video,
            "mp3" | "wav" | "aac" | "m4a" | "flac" | "ogg" | "opus" => Self::Audio,
            "zip" | "7z" | "rar" | "tar" | "gz" => Self::Archive,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RuleCondition {
    Extension {
        extensions: Vec<String>,
    },
    FileType {
        category: FileCategory,
    },
    NameKeyword {
        keyword: String,
        case_sensitive: bool,
    },
    SourceDirectory {
        root: PathBuf,
    },
}

impl RuleCondition {
    fn matches(&self, file: &DiscoveredFile) -> bool {
        match self {
            Self::Extension { extensions } => file
                .path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| {
                    extensions.iter().any(|candidate| {
                        extension.eq_ignore_ascii_case(candidate.trim_start_matches('.'))
                    })
                }),
            Self::FileType { category } => FileCategory::from_path(&file.path) == *category,
            Self::NameKeyword {
                keyword,
                case_sensitive,
            } => {
                let name = file
                    .path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default();
                if *case_sensitive {
                    name.contains(keyword)
                } else {
                    name.to_lowercase().contains(&keyword.to_lowercase())
                }
            }
            Self::SourceDirectory { root } => file.source_directory == *root,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganizationRule {
    pub name: String,
    pub enabled: bool,
    pub position: i32,
    pub condition: RuleCondition,
    pub target_directory: PathBuf,
}

#[derive(Debug, Clone)]
pub struct DiscoveredFile {
    pub path: PathBuf,
    pub source_directory: PathBuf,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestinationStatus {
    Available,
    NameConflict,
    AlreadyInPlace,
}

#[derive(Debug, Clone)]
pub struct OrganizationPreview {
    pub rule_name: String,
    pub source_path: PathBuf,
    pub target_path: PathBuf,
    pub size_bytes: u64,
    pub destination_status: DestinationStatus,
}

pub struct RuleEngine {
    rules: Vec<OrganizationRule>,
}

impl RuleEngine {
    pub fn new(mut rules: Vec<OrganizationRule>) -> Self {
        rules.sort_by_key(|rule| rule.position);
        Self { rules }
    }

    pub fn preview(&self, file: &DiscoveredFile) -> Option<OrganizationPreview> {
        let rule = self
            .rules
            .iter()
            .find(|rule| rule.enabled && rule.condition.matches(file))?;
        let target_path = rule.target_directory.join(file.path.file_name()?);
        let destination_status = if target_path == file.path {
            DestinationStatus::AlreadyInPlace
        } else if target_path.exists() {
            DestinationStatus::NameConflict
        } else {
            DestinationStatus::Available
        };
        Some(OrganizationPreview {
            rule_name: rule.name.clone(),
            source_path: file.path.clone(),
            target_path,
            size_bytes: file.size_bytes,
            destination_status,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_first_enabled_matching_rule() {
        let rules = vec![
            OrganizationRule {
                name: "disabled".into(),
                enabled: false,
                position: 0,
                condition: RuleCondition::FileType {
                    category: FileCategory::Document,
                },
                target_directory: "wrong".into(),
            },
            OrganizationRule {
                name: "documents".into(),
                enabled: true,
                position: 1,
                condition: RuleCondition::Extension {
                    extensions: vec!["pdf".into()],
                },
                target_directory: "documents".into(),
            },
        ];
        let preview = RuleEngine::new(rules)
            .preview(&DiscoveredFile {
                path: "downloads/Report.PDF".into(),
                source_directory: "downloads".into(),
                size_bytes: 42,
            })
            .unwrap();
        assert_eq!(preview.rule_name, "documents");
        assert_eq!(preview.target_path, PathBuf::from("documents/Report.PDF"));
    }
}
