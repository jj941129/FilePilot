use super::{model::*, OrganizerState, StoredPreview};
use filepilot_file_intake::has_temporary_extension;
use filepilot_file_system::AuthorizedDirectory;
use filepilot_organizer::{
    DestinationStatus, DiscoveredFile, FileCategory, OrganizationPreview, OrganizationRule,
    RuleCondition, RuleEngine,
};
use filepilot_storage::Database;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn create_preview(
    state: &OrganizerState,
    database: &Database,
    request: PreviewRequest,
) -> Result<PreviewResponse, String> {
    if request.root_paths.is_empty() {
        return Err("请至少选择一个来源目录。".into());
    }
    if request.root_paths.len() > 20 {
        return Err("单次最多整理 20 个来源目录。".into());
    }
    let requested_output = PathBuf::from(request.output_root.trim());
    if !requested_output.is_absolute() {
        return Err("输出目录必须是完整的绝对路径。".into());
    }
    let saved_directories = database
        .list_directories()
        .map_err(|error| error.to_string())?;
    let mut authorized_roots: Vec<(AuthorizedDirectory, bool)> = Vec::new();
    for requested_root in request.root_paths {
        let normalized =
            AuthorizedDirectory::new(&requested_root, true).map_err(|error| error.to_string())?;
        let root = normalized.root();
        if authorized_roots
            .iter()
            .any(|(existing, _)| existing.root() == root)
        {
            continue;
        }
        if authorized_roots.iter().any(|(existing, _)| {
            root.starts_with(existing.root()) || existing.root().starts_with(root)
        }) {
            return Err(format!(
                "来源目录 {} 与另一个所选目录存在包含关系，请只保留其中一个。",
                root.display()
            ));
        }
        let saved = saved_directories
            .iter()
            .find(|directory| directory.enabled && Path::new(&directory.root_path) == root)
            .ok_or_else(|| format!("目录 {} 尚未添加或已停用，请先添加目录。", root.display()))?;
        let authorized = AuthorizedDirectory::new(root, saved.include_subdirectories)
            .map_err(|error| error.to_string())?;
        authorized_roots.push((authorized, saved.include_subdirectories));
    }

    fs::create_dir_all(&requested_output).map_err(|error| error.to_string())?;
    let output_root = fs::canonicalize(&requested_output).map_err(|error| error.to_string())?;
    if authorized_roots
        .iter()
        .any(|(authorized, _)| authorized.root() == output_root)
    {
        return Err("输出目录不能与来源目录相同。".into());
    }
    database
        .save_organization_output(&output_root)
        .map_err(|error| error.to_string())?;

    let mut discovery = Discovery::default();
    for (authorized, include_subdirectories) in &authorized_roots {
        let root = authorized.root().to_path_buf();
        visit_directory(
            &root,
            &root,
            &output_root,
            authorized,
            *include_subdirectories,
            &mut discovery,
        )?;
    }
    let Discovery {
        files,
        directories,
        ignored_files,
    } = discovery;

    let engine = RuleEngine::new(default_rules(&output_root));
    let mut planned = Vec::new();
    let mut items = Vec::new();
    for directory in directories {
        let file_name = directory.path.file_name().ok_or("文件夹缺少名称。")?;
        let target_path = output_root.join(file_name);
        if target_path == directory.path {
            continue;
        }
        let id = new_id();
        items.push(PreviewItem {
            id: id.clone(),
            rule_name: "整个文件夹".into(),
            source_path: directory.path.to_string_lossy().into_owned(),
            target_path: target_path.to_string_lossy().into_owned(),
            size_bytes: directory.size_bytes,
            is_directory: true,
            file_count: directory.file_count,
            destination_status: if target_path.exists() {
                "name_conflict"
            } else {
                "available"
            }
            .into(),
        });
        planned.push(PlannedItem {
            id,
            source_root: directory.source_directory,
            source_path: directory.path,
            target_path,
            size_bytes: directory.size_bytes,
            is_directory: true,
        });
    }
    for file in files {
        let source_root = file.source_directory.clone();
        let Some(preview) = engine.preview(&file) else {
            continue;
        };
        if preview.destination_status == DestinationStatus::AlreadyInPlace {
            continue;
        }
        let id = new_id();
        items.push(preview_item(&id, &preview));
        planned.push(PlannedItem {
            id,
            source_root,
            source_path: preview.source_path,
            target_path: preview.target_path,
            size_bytes: preview.size_bytes,
            is_directory: false,
        });
    }
    let preview_id = new_id();
    state
        .previews
        .lock()
        .map_err(|_| "preview store is unavailable".to_string())?
        .insert(
            preview_id.clone(),
            StoredPreview {
                source_roots: authorized_roots
                    .iter()
                    .map(|(authorized, _)| authorized.root().to_path_buf())
                    .collect(),
                output_root: output_root.clone(),
                items: planned,
            },
        );
    log::info!(target: "filepilot::organizer", "preview created for {} source directories with {} files", authorized_roots.len(), items.len());
    Ok(PreviewResponse {
        preview_id,
        root_paths: authorized_roots
            .iter()
            .map(|(authorized, _)| authorized.root().to_string_lossy().into_owned())
            .collect(),
        output_root: output_root.to_string_lossy().into_owned(),
        items,
        ignored_files,
    })
}

struct DiscoveredDirectory {
    path: PathBuf,
    source_directory: PathBuf,
    size_bytes: u64,
    file_count: u32,
}

#[derive(Default)]
struct Discovery {
    files: Vec<DiscoveredFile>,
    directories: Vec<DiscoveredDirectory>,
    ignored_files: u32,
}

fn preview_item(id: &str, preview: &OrganizationPreview) -> PreviewItem {
    PreviewItem {
        id: id.into(),
        rule_name: preview.rule_name.clone(),
        source_path: preview.source_path.to_string_lossy().into_owned(),
        target_path: preview.target_path.to_string_lossy().into_owned(),
        size_bytes: preview.size_bytes,
        is_directory: false,
        file_count: 1,
        destination_status: match preview.destination_status {
            DestinationStatus::Available => "available",
            DestinationStatus::NameConflict => "name_conflict",
            DestinationStatus::AlreadyInPlace => "already_in_place",
        }
        .into(),
    }
}

fn default_rules(root: &Path) -> Vec<OrganizationRule> {
    let categories = [
        (FileCategory::Document, "文档", "Documents"),
        (FileCategory::Image, "图片", "Images"),
        (FileCategory::Video, "视频", "Videos"),
        (FileCategory::Audio, "音频", "Audio"),
        (FileCategory::Archive, "压缩包", "Archives"),
        (FileCategory::Other, "其他文件", "Other"),
    ];
    categories
        .into_iter()
        .enumerate()
        .map(|(index, (category, name, directory))| OrganizationRule {
            name: name.into(),
            enabled: true,
            position: index as i32,
            condition: RuleCondition::FileType { category },
            target_directory: root.join(directory),
        })
        .collect()
}

fn visit_directory(
    directory: &Path,
    root: &Path,
    output_root: &Path,
    authorized: &AuthorizedDirectory,
    include_subdirectories: bool,
    discovery: &mut Discovery,
) -> Result<(), String> {
    for entry in fs::read_dir(directory).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if include_subdirectories
                && !path.starts_with(output_root)
                && !output_root.starts_with(&path)
            {
                let path = authorized
                    .authorize_existing(&path)
                    .map_err(|error| error.to_string())?;
                let (size_bytes, file_count) = directory_stats(&path)?;
                discovery.directories.push(DiscoveredDirectory {
                    path,
                    source_directory: root.to_path_buf(),
                    size_bytes,
                    file_count,
                });
            }
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        if has_temporary_extension(&path) {
            discovery.ignored_files += 1;
            continue;
        }
        let path = authorized
            .authorize_existing(&path)
            .map_err(|error| error.to_string())?;
        let metadata = entry.metadata().map_err(|error| error.to_string())?;
        if discovery.files.len() >= 5_000 {
            return Err("单次预览最多支持 5000 个文件，请缩小目录范围。".into());
        }
        discovery.files.push(DiscoveredFile {
            path,
            source_directory: root.to_path_buf(),
            size_bytes: metadata.len(),
        });
    }
    Ok(())
}

fn directory_stats(root: &Path) -> Result<(u64, u32), String> {
    let mut pending = vec![root.to_path_buf()];
    let mut size_bytes = 0_u64;
    let mut file_count = 0_u32;
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let path = entry.path();
            let file_type = entry.file_type().map_err(|error| error.to_string())?;
            if file_type.is_symlink() {
                return Err(format!(
                    "文件夹 {} 包含链接，为避免处理链接目标，暂不能整体移动。",
                    root.display()
                ));
            }
            if file_type.is_dir() {
                pending.push(path);
            } else if file_type.is_file() {
                let metadata = entry.metadata().map_err(|error| error.to_string())?;
                size_bytes = size_bytes.saturating_add(metadata.len());
                file_count = file_count.saturating_add(1);
            }
        }
    }
    Ok((size_bytes, file_count))
}
