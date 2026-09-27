use crate::{error::CommandError, repository::validate_repository_path};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const MAX_JSON_BYTES: u64 = 2 * 1024 * 1024;
const MAX_FORMAL_RESOURCES: usize = 2_000;
const MAX_DRAFTS: usize = 500;
const MAX_SOURCE_FILES: usize = 20;
const MAX_SOURCE_BYTES: u64 = 100 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceLibraryPage {
    pub categories: Vec<ResourceCategoryCount>,
    pub resource_type: String,
    pub page: usize,
    pub page_size: usize,
    pub total: usize,
    pub items: Vec<ResourceSummary>,
    pub drafts: Vec<ResourceDraftSummary>,
    pub policies: ResourceLibraryPolicies,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceCategoryCount {
    pub resource_type: String,
    pub formal_count: usize,
    pub shadow_count: usize,
    pub draft_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceSummary {
    pub key: String,
    pub resource_type: String,
    pub id: String,
    pub version: Option<String>,
    pub stable_reference: Option<String>,
    pub display_name: String,
    pub description: String,
    pub lifecycle_status: String,
    pub source_status: Option<String>,
    pub relative_manifest_path: Option<String>,
    pub thumbnail_path: Option<String>,
    pub tags: Vec<String>,
    pub version_count: usize,
    pub available_versions: Vec<ResourceVersionSummary>,
    pub action_set_references: Vec<String>,
    pub duplicate_source_count: usize,
    pub shadow: bool,
    pub sensitive: bool,
    #[serde(skip_serializing)]
    pub manifest_fingerprint: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceVersionSummary {
    pub version: String,
    pub stable_reference: String,
    pub display_name: String,
    pub description: String,
    pub lifecycle_status: String,
    pub source_status: Option<String>,
    pub relative_manifest_path: Option<String>,
    pub thumbnail_path: Option<String>,
    pub tags: Vec<String>,
    pub action_set_references: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceDraftSummary {
    pub draft_id: String,
    pub target_resource_type: String,
    pub display_name: String,
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
    pub input_count: usize,
    pub missing_fields: Vec<String>,
    pub task_ready: bool,
    pub workspace_relative_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceLibraryPolicies {
    pub registration_state: &'static str,
    pub may_update_registry: bool,
    pub may_write_formal_resources: bool,
    pub may_build_prompt: bool,
    pub may_publish: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceManifestDetail {
    pub stable_reference: String,
    pub relative_manifest_path: String,
    pub body: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResourceDraftRequest {
    pub target_resource_type: String,
    pub display_name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub resource_group: String,
    #[serde(default)]
    pub related_reference: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub member_references: Vec<String>,
    #[serde(default)]
    pub cover_reference: String,
    #[serde(default)]
    pub source_files: Vec<String>,
    #[serde(default)]
    pub sensitive_asset_confirmed: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResourceDraftResult {
    pub draft: ResourceDraftSummary,
    pub copied_inputs: Vec<ResourceDraftInput>,
    pub registration_state: &'static str,
    pub registry_changed: bool,
    pub formal_resources_changed: bool,
    pub prompt_built: bool,
    pub published: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceDraftInput {
    pub relative_path: String,
    pub original_filename: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceDraftTask {
    pub draft_id: String,
    pub workspace_relative_path: String,
    pub body: String,
    pub task_relative_path: String,
    pub sent: bool,
    pub registry_changed: bool,
    pub formal_resources_changed: bool,
    pub prompt_built: bool,
    pub published: bool,
}

#[tauri::command]
pub async fn read_resource_library(
    repository_path: String,
    resource_type: String,
    query: String,
    page: usize,
    page_size: usize,
) -> Result<ResourceLibraryPage, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        read_resource_library_path(
            Path::new(&repository_path),
            &resource_type,
            &query,
            page,
            page_size,
        )
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "resource_library_failed",
            format!("资源库索引异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| CommandError::new("resource_library_failed", message, true))
}

#[tauri::command]
pub fn read_resource_manifest(
    repository_path: String,
    relative_manifest_path: String,
) -> Result<ResourceManifestDetail, CommandError> {
    read_resource_manifest_path(Path::new(&repository_path), &relative_manifest_path)
        .map_err(|message| CommandError::new("resource_manifest_failed", message, true))
}

#[tauri::command]
pub async fn save_resource_draft(
    repository_path: String,
    request: SaveResourceDraftRequest,
) -> Result<SaveResourceDraftResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        save_resource_draft_path(Path::new(&repository_path), request)
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "resource_draft_save_failed",
            format!("资源草稿保存异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| CommandError::new("resource_draft_save_failed", message, true))
}

#[tauri::command]
pub fn build_resource_draft_codex_task(
    repository_path: String,
    draft_id: String,
) -> Result<ResourceDraftTask, CommandError> {
    build_resource_draft_codex_task_path(Path::new(&repository_path), &draft_id)
        .map_err(|message| CommandError::new("resource_draft_task_failed", message, true))
}

fn read_resource_library_path(
    repository_path: &Path,
    resource_type: &str,
    query: &str,
    page: usize,
    page_size: usize,
) -> Result<ResourceLibraryPage, String> {
    validate_resource_type(resource_type)?;
    if page_size == 0 || page_size > 100 {
        return Err("资源库每页数量必须在 1—100 之间。".into());
    }
    let root = repository_root(repository_path)?;
    let mut formal = collapse_resource_versions(scan_formal_resources(&root)?)?;
    let mut shadow = scan_shadow_action_cards(&root)?;
    let drafts = scan_resource_drafts(&root)?;
    suppress_promoted_shadow_action_cards(&formal, &mut shadow);
    let categories = category_counts(&formal, &shadow, &drafts);
    formal.retain(|item| item.resource_type == resource_type);
    shadow.retain(|item| item.resource_type == resource_type);
    let query = query.trim().to_lowercase();
    let matches = |item: &ResourceSummary| resource_matches_query(item, &query);
    formal.retain(|item| matches(item));
    shadow.retain(|item| matches(item));
    formal.extend(shadow);
    formal.sort_by(|left, right| {
        left.shadow
            .cmp(&right.shadow)
            .then_with(|| left.id.cmp(&right.id))
    });
    let total = formal.len();
    let start = page.saturating_mul(page_size).min(total);
    let end = start.saturating_add(page_size).min(total);
    Ok(ResourceLibraryPage {
        categories,
        resource_type: resource_type.into(),
        page,
        page_size,
        total,
        items: formal[start..end].to_vec(),
        drafts: drafts
            .into_iter()
            .filter(|item| item.target_resource_type == resource_type)
            .collect(),
        policies: policies(),
    })
}

fn collapse_resource_versions(items: Vec<ResourceSummary>) -> Result<Vec<ResourceSummary>, String> {
    let mut by_reference: HashMap<String, ResourceSummary> = HashMap::new();
    let mut without_reference = Vec::new();
    for item in items {
        let Some(reference) = item.stable_reference.clone() else {
            without_reference.push(item);
            continue;
        };
        if let Some(existing) = by_reference.get_mut(&reference) {
            if existing.manifest_fingerprint != item.manifest_fingerprint {
                return Err(format!(
                    "同一稳定引用 {reference} 对应不同内容：{} 与 {}。请先诊断冲突，不会自动覆盖或删除。",
                    existing
                        .relative_manifest_path
                        .as_deref()
                        .unwrap_or("未知路径"),
                    item.relative_manifest_path.as_deref().unwrap_or("未知路径")
                ));
            }
            existing.duplicate_source_count += item.duplicate_source_count;
            continue;
        }
        by_reference.insert(reference, item);
    }

    let mut version_groups: HashMap<(String, String), Vec<ResourceSummary>> = HashMap::new();
    let mut result = without_reference;
    for (_, item) in by_reference {
        if item.version.is_some() {
            version_groups
                .entry((item.resource_type.clone(), item.id.clone()))
                .or_default()
                .push(item);
        } else {
            result.push(item);
        }
    }
    for (_, mut group) in version_groups {
        group.sort_by(|left, right| {
            compare_resource_versions(left.version.as_deref(), right.version.as_deref())
        });
        let mut latest = group.last().cloned().ok_or("资源版本分组为空。")?;
        let mut action_set_references = group
            .iter()
            .flat_map(|item| item.action_set_references.iter().cloned())
            .collect::<Vec<_>>();
        action_set_references.sort();
        action_set_references.dedup();
        latest.action_set_references = action_set_references;
        latest.version_count = group.len();
        latest.duplicate_source_count = group.iter().map(|item| item.duplicate_source_count).sum();
        latest.available_versions = group
            .iter()
            .rev()
            .filter_map(resource_version_summary)
            .collect();
        result.push(latest);
    }
    Ok(result)
}

fn resource_version_summary(item: &ResourceSummary) -> Option<ResourceVersionSummary> {
    Some(ResourceVersionSummary {
        version: item.version.clone()?,
        stable_reference: item.stable_reference.clone()?,
        display_name: item.display_name.clone(),
        description: item.description.clone(),
        lifecycle_status: item.lifecycle_status.clone(),
        source_status: item.source_status.clone(),
        relative_manifest_path: item.relative_manifest_path.clone(),
        thumbnail_path: item.thumbnail_path.clone(),
        tags: item.tags.clone(),
        action_set_references: item.action_set_references.clone(),
    })
}

fn compare_resource_versions(left: Option<&str>, right: Option<&str>) -> Ordering {
    let parse = |value: Option<&str>| {
        value.map(|value| {
            value
                .split('.')
                .map(str::parse::<u64>)
                .collect::<Result<Vec<_>, _>>()
        })
    };
    match (parse(left), parse(right)) {
        (Some(Ok(left)), Some(Ok(right))) => left.cmp(&right),
        _ => left.unwrap_or_default().cmp(right.unwrap_or_default()),
    }
}

fn resource_matches_query(item: &ResourceSummary, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    if item.resource_type == "action_card" {
        let aliases: Option<&[&str]> = match query {
            "b" | "back" | "背面" => Some(&["b", "back", "back-view", "rear"]),
            "p" | "front" | "正面" => Some(&["p", "front", "front-view"]),
            "side" | "侧面" => Some(&["side", "side-view", "profile"]),
            "h" | "half-body" | "半身" => Some(&["h", "half-body"]),
            _ => None,
        };
        if let Some(aliases) = aliases {
            return item
                .tags
                .iter()
                .any(|tag| aliases.contains(&tag.to_lowercase().as_str()));
        }
    }
    [
        item.id.as_str(),
        item.display_name.as_str(),
        item.description.as_str(),
    ]
    .iter()
    .any(|value| value.to_lowercase().contains(query))
        || item
            .tags
            .iter()
            .any(|tag| tag.to_lowercase().contains(query))
        || item
            .available_versions
            .iter()
            .any(|version| version.stable_reference.to_lowercase().contains(query))
        || item
            .action_set_references
            .iter()
            .any(|reference| reference.to_lowercase().contains(query))
}
fn suppress_promoted_shadow_action_cards(
    formal: &[ResourceSummary],
    shadow: &mut Vec<ResourceSummary>,
) {
    let promoted_labels = formal
        .iter()
        .filter(|item| item.resource_type == "action_card")
        .flat_map(|item| item.display_name.split(" / "))
        .map(str::to_string)
        .collect::<HashSet<_>>();
    shadow.retain(|item| !promoted_labels.contains(&item.id));
}

fn scan_formal_resources(root: &Path) -> Result<Vec<ResourceSummary>, String> {
    let resources = root.join("resources");
    if !resources.is_dir() {
        return Ok(Vec::new());
    }
    let mut manifests = Vec::new();
    collect_manifests(&resources, &resources, 0, &mut manifests)?;
    let mut items = Vec::new();
    let mut source_paths = HashMap::new();
    let mut action_set_memberships: HashMap<String, Vec<String>> = HashMap::new();
    for path in manifests {
        let value = read_json_limited(&path, "资源 Manifest")?;
        let resource_type = required_text(&value, "resource_type")?;
        if !supported_resource_types().contains(&resource_type) {
            continue;
        }
        let item = formal_summary(root, &path, &value)?;
        if resource_type == "source_asset" {
            if let Some(thumbnail) = item.thumbnail_path.clone() {
                source_paths.insert(item.id.clone(), thumbnail);
            }
        }
        if resource_type == "action_set" {
            let action_set_reference = format!(
                "{}@{}",
                required_text(&value, "action_set_id")?,
                required_text(&value, "version")?
            );
            for member in string_array(value.get("member_action_cards")) {
                action_set_memberships
                    .entry(member)
                    .or_default()
                    .push(action_set_reference.clone());
            }
        }
        items.push(item);
    }
    for item in &mut items {
        if item.thumbnail_path.is_some() {
            continue;
        }
        let Some(relative) = &item.relative_manifest_path else {
            continue;
        };
        let value = read_json_limited(&root.join(relative.replace('/', "\\")), "资源 Manifest")?;
        let references = match item.resource_type.as_str() {
            "action_card" => value.get("source_asset_references"),
            "model_profile" => value.get("identity_source_assets"),
            "appearance_profile" => value.get("appearance_source_assets"),
            _ => None,
        };
        item.thumbnail_path = references.and_then(Value::as_array).and_then(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .find_map(|id| source_paths.get(id).cloned())
        });
    }
    for item in &mut items {
        if item.resource_type != "action_card" {
            continue;
        }
        let Some(reference) = item.stable_reference.as_ref() else {
            continue;
        };
        item.action_set_references = action_set_memberships
            .get(reference)
            .cloned()
            .unwrap_or_default();
        item.action_set_references.sort();
        item.action_set_references.dedup();
    }
    Ok(items)
}

fn collect_manifests(
    root: &Path,
    directory: &Path,
    depth: usize,
    result: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if depth > 6 {
        return Err("resources/ 目录深度超过 6 层安全上限。".into());
    }
    if result.len() >= MAX_FORMAL_RESOURCES {
        return Err("正式资源超过 2000 项安全上限。".into());
    }
    let mut entries = fs::read_dir(directory)
        .map_err(|error| format!("无法读取 resources/：{error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("无法枚举 resources/：{error}"))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let file_type = entry
            .file_type()
            .map_err(|error| format!("无法检查资源文件类型：{error}"))?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            collect_manifests(root, &entry.path(), depth + 1, result)?;
        } else if file_type.is_file() && entry.file_name() == "manifest.json" {
            let path = entry
                .path()
                .canonicalize()
                .map_err(|error| format!("无法解析资源 Manifest：{error}"))?;
            if !path.starts_with(root) {
                return Err("资源 Manifest 越出 resources/。".into());
            }
            result.push(path);
        }
    }
    Ok(())
}

fn formal_summary(root: &Path, path: &Path, value: &Value) -> Result<ResourceSummary, String> {
    let resource_type = required_text(value, "resource_type")?;
    let (id_key, versioned) = match resource_type {
        "action_card" => ("action_card_id", true),
        "action_set" => ("action_set_id", true),
        "model_profile" => ("model_id", false),
        "appearance_profile" => ("appearance_id", true),
        "source_asset" => ("source_asset_id", false),
        _ => return Err(format!("不支持的资源类型：{resource_type}")),
    };
    let id = required_text(value, id_key)?.to_string();
    let version = if versioned {
        Some(required_text(value, "version")?.to_string())
    } else {
        None
    };
    let stable_reference = Some(match &version {
        Some(version) => format!("{id}@{version}"),
        None => id.clone(),
    });
    let display_name = match resource_type {
        "action_card" => value
            .get("legacy_labels")
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" / ")
            })
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| id.clone()),
        "action_set" => localized_text(value.get("display_name")).unwrap_or_else(|| id.clone()),
        "model_profile" => {
            localized_text(value.get("identity_notes")).unwrap_or_else(|| id.clone())
        }
        "appearance_profile" => value
            .pointer("/features/hairstyle")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| id.clone()),
        "source_asset" => value
            .pointer("/provenance/original_filename")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| id.clone()),
        _ => id.clone(),
    };
    let description = match resource_type {
        "action_card" => localized_text(value.get("body")).unwrap_or_default(),
        "action_set" => localized_text(value.get("purpose")).unwrap_or_default(),
        "model_profile" => localized_text(value.get("identity_notes")).unwrap_or_default(),
        "appearance_profile" => value
            .pointer("/features/notes")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into(),
        "source_asset" => value
            .pointer("/provenance/description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into(),
        _ => String::new(),
    };
    let tags = match resource_type {
        "action_card" => string_array(value.get("compatibility_tags")),
        "action_set" => string_array(value.get("supported_product_types")),
        "appearance_profile" => [
            value
                .pointer("/features/hair_length")
                .and_then(Value::as_str),
            value
                .pointer("/features/hair_color")
                .and_then(Value::as_str),
        ]
        .into_iter()
        .flatten()
        .map(str::to_string)
        .collect(),
        "source_asset" => value
            .get("asset_kind")
            .and_then(Value::as_str)
            .map(|value| vec![value.into()])
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let thumbnail_path = if resource_type == "source_asset" {
        value
            .get("relative_path")
            .and_then(Value::as_str)
            .map(str::to_string)
    } else {
        None
    };
    let relative_manifest_path = path
        .strip_prefix(root)
        .map_err(|_| "资源 Manifest 越出仓库。")?
        .to_string_lossy()
        .replace('\\', "/");
    Ok(ResourceSummary {
        key: stable_reference.clone().unwrap_or_else(|| id.clone()),
        resource_type: resource_type.into(),
        id,
        version,
        stable_reference,
        display_name,
        description,
        lifecycle_status: value
            .get("lifecycle_status")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .into(),
        source_status: value
            .get("source_status")
            .and_then(Value::as_str)
            .map(str::to_string),
        relative_manifest_path: Some(relative_manifest_path),
        thumbnail_path,
        tags,
        version_count: 1,
        available_versions: Vec::new(),
        action_set_references: Vec::new(),
        duplicate_source_count: 1,
        shadow: false,
        sensitive: value.get("sensitivity").and_then(Value::as_str) == Some("sensitive"),
        manifest_fingerprint: Some(format!(
            "{:x}",
            Sha256::digest(
                serde_json::to_vec(value)
                    .map_err(|error| format!("无法规范化资源 Manifest：{error}"))?
            )
        )),
    })
}

fn scan_shadow_action_cards(root: &Path) -> Result<Vec<ResourceSummary>, String> {
    let path = root
        .join("prompts/MP-ECOM-TOPS-001/versions/6.0.0/source/modules/zh-CN/60-action-cards.md");
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let body =
        fs::read_to_string(path).map_err(|error| format!("无法读取 6.0.0 影子动作卡：{error}"))?;
    let lines: Vec<_> = body.lines().collect();
    let mut items = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some(heading) = line.strip_prefix("### ") else {
            continue;
        };
        let Some((label, title)) = heading.split_once('｜') else {
            continue;
        };
        if !valid_legacy_action_label(label) {
            continue;
        }
        let description = lines
            .iter()
            .skip(index + 1)
            .map(|line| line.trim())
            .find(|line| !line.is_empty())
            .unwrap_or_default();
        let action_family = description.split('｜').next().unwrap_or("other");
        items.push(ResourceSummary {
            key: format!("shadow:MP-ECOM-TOPS-001@6.0.0:{label}"),
            resource_type: "action_card".into(),
            id: label.into(),
            version: None,
            stable_reference: None,
            display_name: title.trim().into(),
            description: description.into(),
            lifecycle_status: "shadow".into(),
            source_status: Some("source_pending".into()),
            relative_manifest_path: None,
            thumbnail_path: None,
            tags: vec![action_family.into(), "MP-ECOM-TOPS-001@6.0.0".into()],
            version_count: 1,
            available_versions: Vec::new(),
            action_set_references: Vec::new(),
            duplicate_source_count: 1,
            shadow: true,
            sensitive: false,
            manifest_fingerprint: None,
        });
    }
    if items.len() != 41 {
        return Err(format!(
            "6.0.0 影子动作卡应为 41 张，实际解析 {} 张。",
            items.len()
        ));
    }
    Ok(items)
}

fn scan_resource_drafts(root: &Path) -> Result<Vec<ResourceDraftSummary>, String> {
    let directory = root.join(".fr-meta-prompt/yuancipu/workspaces/resources");
    if !directory.is_dir() {
        return Ok(Vec::new());
    }
    let mut entries = fs::read_dir(&directory)
        .map_err(|error| format!("无法读取资源草稿工作台：{error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("无法枚举资源草稿：{error}"))?;
    entries.sort_by_key(|entry| entry.file_name());
    if entries.len() > MAX_DRAFTS {
        return Err("未登记资源草稿超过 500 项安全上限。".into());
    }
    let mut drafts = Vec::new();
    for entry in entries {
        let file_type = entry
            .file_type()
            .map_err(|error| format!("无法检查草稿类型：{error}"))?;
        if file_type.is_symlink() || !file_type.is_dir() {
            continue;
        }
        let workspace_path = entry.path().join("workspace.json");
        if !workspace_path.is_file() {
            continue;
        }
        let value = read_json_limited(&workspace_path, "workspace.json")?;
        if value.get("registration_state").and_then(Value::as_str) != Some("unregistered")
            || [
                "may_update_registry",
                "may_write_formal_resources",
                "may_build_prompt",
                "may_publish",
            ]
            .iter()
            .any(|key| value.get(key).and_then(Value::as_bool) != Some(false))
        {
            return Err(format!(
                "资源草稿 {} 违反未登记安全策略。",
                entry.file_name().to_string_lossy()
            ));
        }
        drafts.push(draft_summary(root, entry.path(), &value)?);
    }
    drafts.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
    Ok(drafts)
}

fn read_resource_manifest_path(
    repository_path: &Path,
    relative_manifest_path: &str,
) -> Result<ResourceManifestDetail, String> {
    let root = repository_root(repository_path)?;
    let relative = Path::new(relative_manifest_path);
    if relative.is_absolute()
        || relative
            .components()
            .any(|part| matches!(part, Component::ParentDir | Component::Prefix(_)))
        || relative.file_name().and_then(|value| value.to_str()) != Some("manifest.json")
    {
        return Err("资源 Manifest 路径不安全。".into());
    }
    let components: Vec<_> = relative.components().collect();
    if components.len() < 3 || components[0].as_os_str() != "resources" {
        return Err("只允许读取 resources/ 下的 manifest.json。".into());
    }
    let path = root
        .join(relative)
        .canonicalize()
        .map_err(|_| "资源 Manifest 不存在或无法访问。".to_string())?;
    let resources_root = root
        .join("resources")
        .canonicalize()
        .map_err(|_| "resources/ 不存在。".to_string())?;
    if !path.starts_with(resources_root) || !path.is_file() {
        return Err("资源 Manifest 越出 resources/ 或不是普通文件。".into());
    }
    let value = read_json_limited(&path, "资源 Manifest")?;
    let summary = formal_summary(&root, &path, &value)?;
    Ok(ResourceManifestDetail {
        stable_reference: summary.stable_reference.unwrap_or(summary.id),
        relative_manifest_path: relative_manifest_path.replace('\\', "/"),
        body: serde_json::to_string_pretty(&value)
            .map_err(|error| format!("无法格式化资源 Manifest：{error}"))?,
    })
}

fn category_counts(
    formal: &[ResourceSummary],
    shadow: &[ResourceSummary],
    drafts: &[ResourceDraftSummary],
) -> Vec<ResourceCategoryCount> {
    supported_resource_types()
        .iter()
        .map(|resource_type| ResourceCategoryCount {
            resource_type: (*resource_type).into(),
            formal_count: formal
                .iter()
                .filter(|item| item.resource_type == *resource_type)
                .count(),
            shadow_count: shadow
                .iter()
                .filter(|item| item.resource_type == *resource_type)
                .count(),
            draft_count: drafts
                .iter()
                .filter(|item| item.target_resource_type == *resource_type)
                .count(),
        })
        .collect()
}

fn draft_summary(
    root: &Path,
    workspace_root: PathBuf,
    value: &Value,
) -> Result<ResourceDraftSummary, String> {
    let relative = workspace_root
        .strip_prefix(root)
        .map_err(|_| "资源草稿越出仓库。")?
        .to_string_lossy()
        .replace('\\', "/");
    Ok(ResourceDraftSummary {
        draft_id: required_text(value, "draft_id")?.into(),
        target_resource_type: required_text(value, "target_resource_type")?.into(),
        display_name: value
            .pointer("/user_inputs/display_name")
            .and_then(Value::as_str)
            .unwrap_or("未命名资源")
            .into(),
        description: value
            .pointer("/user_inputs/description")
            .and_then(Value::as_str)
            .unwrap_or("")
            .into(),
        created_at: required_text(value, "created_at")?.into(),
        updated_at: required_text(value, "updated_at")?.into(),
        input_count: if required_text(value, "target_resource_type")? == "action_set" {
            value
                .pointer("/user_inputs/member_references")
                .and_then(Value::as_array)
                .map(|items| items.len())
                .unwrap_or(0)
        } else {
            value
                .get("source_file_fingerprints")
                .and_then(Value::as_array)
                .map(|items| items.len())
                .unwrap_or(0)
        },
        missing_fields: string_array(value.get("missing_fields")),
        task_ready: workspace_root.join("codex-task.md").is_file(),
        workspace_relative_path: relative,
    })
}

fn save_resource_draft_path(
    repository_path: &Path,
    request: SaveResourceDraftRequest,
) -> Result<SaveResourceDraftResult, String> {
    validate_resource_type(&request.target_resource_type)?;
    validate_draft_request(&request)?;
    let root = repository_root(repository_path)?;
    let registry_before = fs::read(root.join("registry.json"))
        .map_err(|error| format!("无法读取 registry.json：{error}"))?;
    let source_inputs = preflight_source_files(&request.source_files)?;
    let now = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|error| format!("无法生成草稿时间：{error}"))?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "系统时间早于 UNIX epoch。".to_string())?
        .as_nanos();
    let draft_id = format!(
        "RDRAFT-{}-{nonce}",
        resource_type_slug(&request.target_resource_type)
    );
    let relative_workspace = format!(".fr-meta-prompt/yuancipu/workspaces/resources/{draft_id}");
    let workspace_root = root.join(relative_workspace.replace('/', "\\"));
    if workspace_root.exists() {
        return Err("资源草稿 ID 冲突，请重试。".into());
    }
    fs::create_dir_all(workspace_root.join("inputs"))
        .map_err(|error| format!("无法创建资源草稿工作台：{error}"))?;
    fs::create_dir_all(workspace_root.join("preview"))
        .map_err(|error| format!("无法创建资源草稿预览目录：{error}"))?;
    let result = (|| {
        let mut copied_inputs = Vec::new();
        for (index, source) in source_inputs.iter().enumerate() {
            let original_filename = source
                .file_name()
                .and_then(|value| value.to_str())
                .ok_or("来源文件名不是有效文本。")?;
            let target_name = format!("{:02}-{}", index + 1, sanitize_filename(original_filename));
            let target = workspace_root.join("inputs").join(&target_name);
            fs::copy(source, &target)
                .map_err(|error| format!("无法复制来源文件 {original_filename}：{error}"))?;
            let bytes = fs::read(&target)
                .map_err(|error| format!("无法复核草稿输入 {original_filename}：{error}"))?;
            copied_inputs.push(ResourceDraftInput {
                relative_path: format!("inputs/{target_name}"),
                original_filename: original_filename.into(),
                byte_length: bytes.len() as u64,
                sha256: format!("sha256:{:x}", Sha256::digest(&bytes)),
            });
        }
        let workspace = json!({
            "schema_version": 1,
            "draft_id": draft_id,
            "registration_state": "unregistered",
            "may_update_registry": false,
            "may_write_formal_resources": false,
            "may_build_prompt": false,
            "may_publish": false,
            "target_resource_type": request.target_resource_type,
            "user_inputs": {
                "display_name": request.display_name.trim(),
                "description": request.description.trim(),
                "resource_group": request.resource_group.trim(),
                "related_reference": request.related_reference.trim(),
                "tags": normalized_strings(&request.tags),
                "member_references": normalized_strings(&request.member_references),
                "cover_reference": request.cover_reference.trim(),
                "sensitive_asset_confirmed": request.sensitive_asset_confirmed
            },
            "missing_fields": missing_fields(&request),
            "source_file_fingerprints": copied_inputs,
            "created_at": now,
            "updated_at": now
        });
        write_json_atomic(&workspace_root.join("workspace.json"), &workspace)?;
        Ok::<_, String>((
            draft_summary(&root, workspace_root.clone(), &workspace)?,
            copied_inputs,
        ))
    })();
    let (draft, copied_inputs) = match result {
        Ok(result) => result,
        Err(error) => {
            let _ = fs::remove_dir_all(&workspace_root);
            return Err(error);
        }
    };
    let registry_after = fs::read(root.join("registry.json"))
        .map_err(|error| format!("无法复核 registry.json：{error}"))?;
    if registry_before != registry_after {
        let _ = fs::remove_dir_all(&workspace_root);
        return Err("保存资源草稿期间 registry.json 发生变化；已撤销本次工作台。".into());
    }
    Ok(SaveResourceDraftResult {
        draft,
        copied_inputs,
        registration_state: "unregistered",
        registry_changed: false,
        formal_resources_changed: false,
        prompt_built: false,
        published: false,
    })
}

fn build_resource_draft_codex_task_path(
    repository_path: &Path,
    draft_id: &str,
) -> Result<ResourceDraftTask, String> {
    validate_draft_id(draft_id)?;
    let root = repository_root(repository_path)?;
    let workspace_relative_path =
        format!(".fr-meta-prompt/yuancipu/workspaces/resources/{draft_id}");
    let workspace_root = root.join(workspace_relative_path.replace('/', "\\"));
    let workspace = read_json_limited(&workspace_root.join("workspace.json"), "workspace.json")?;
    if workspace.get("draft_id").and_then(Value::as_str) != Some(draft_id)
        || workspace.get("registration_state").and_then(Value::as_str) != Some("unregistered")
    {
        return Err("资源草稿身份或登记状态不一致。".into());
    }
    for policy in [
        "may_update_registry",
        "may_write_formal_resources",
        "may_build_prompt",
        "may_publish",
    ] {
        if workspace.get(policy).and_then(Value::as_bool) != Some(false) {
            return Err(format!("资源草稿安全字段 {policy} 必须为 false。"));
        }
    }
    let resource_type = required_text(&workspace, "target_resource_type")?;
    validate_resource_type(resource_type)?;
    let display_name = workspace
        .pointer("/user_inputs/display_name")
        .and_then(Value::as_str)
        .unwrap_or("未命名资源");
    let description = workspace
        .pointer("/user_inputs/description")
        .and_then(Value::as_str)
        .unwrap_or("");
    let missing = string_array(workspace.get("missing_fields"));
    let input_count = workspace
        .get("source_file_fingerprints")
        .and_then(Value::as_array)
        .map(|items| items.len())
        .unwrap_or(0);
    let member_references = string_array(workspace.pointer("/user_inputs/member_references"));
    let member_label = if member_references.is_empty() {
        "不适用".into()
    } else {
        member_references.join(" → ")
    };
    let cover_reference = workspace
        .pointer("/user_inputs/cover_reference")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .unwrap_or("自动使用首张已选动作卡");
    let missing_label = if missing.is_empty() {
        "无；仍需由 Codex 复核".into()
    } else {
        missing.join("、")
    };
    let body = format!(
        "请在当前 FR_Meta_prompt 仓库中核对并正式落库一个资源草稿。\n\n- 未登记工作台：{workspace_relative_path}\n- 草稿 ID：{draft_id}\n- 目标资源类型：{}\n- 用户名称：{display_name}\n- 用户说明：{}\n- 已复制来源文件：{input_count} 个\n- 已选动作卡顺序：{member_label}\n- 动作集封面：{cover_reference}\n- 当前缺失字段：{missing_label}\n\n执行要求：\n1. 先读取 AGENTS.md、docs/YUANCIPU_MODULAR_RESOURCE_CONTRACTS_V0.1.md 和对应 Draft 2020-12 Schema。\n2. 重新读取 inputs/ 原文件（如有）并重新计算 SHA-256；不得信任界面缓存或把工作台路径当稳定引用。\n3. 根据正式目录现状建议稳定 ID 与语义版本，并确认目标不存在；不要把 schemas/yuancipu/examples 当作正式事实。\n4. 核对来源、授权说明、职责、双语内容、动作卡成员顺序、封面引用、其他引用关系和 Git LFS；模特与外观资产按 sensitive 处理。\n5. 创建或更新正式 resources/ 对象时保持既有 verified 版本不可变，并运行元词谱契约与完整仓库校验。\n6. 本任务不授权切换 MP-ECOM-TOPS-001@6.0.0#source 为 canonical，不授权发布 Prompt，也不授权删除来源或历史资源。\n7. 完成后报告正式稳定引用、落库路径、校验结果及仍然存在的 blocker。\n\n用户原始说明：\n{}\n",
        resource_type_label(resource_type),
        if description.is_empty() {
            "未填写"
        } else {
            description
        },
        if description.is_empty() {
            "无"
        } else {
            description
        }
    );
    let task_path = workspace_root.join("codex-task.md");
    write_bytes_atomic(&task_path, body.as_bytes())?;
    Ok(ResourceDraftTask {
        draft_id: draft_id.into(),
        workspace_relative_path,
        body,
        task_relative_path: format!(
            ".fr-meta-prompt/yuancipu/workspaces/resources/{draft_id}/codex-task.md"
        ),
        sent: false,
        registry_changed: false,
        formal_resources_changed: false,
        prompt_built: false,
        published: false,
    })
}

fn preflight_source_files(source_files: &[String]) -> Result<Vec<PathBuf>, String> {
    if source_files.len() > MAX_SOURCE_FILES {
        return Err("单个资源草稿最多接受 20 个来源文件。".into());
    }
    let mut result = Vec::new();
    for raw in source_files {
        let path = Path::new(raw)
            .canonicalize()
            .map_err(|error| format!("无法解析来源文件：{error}"))?;
        let metadata =
            fs::symlink_metadata(&path).map_err(|error| format!("无法检查来源文件：{error}"))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err("来源只允许普通图片文件，不能使用目录或链接。".into());
        }
        if metadata.len() == 0 || metadata.len() > MAX_SOURCE_BYTES {
            return Err("单个来源文件必须在 1 字节—100 MB 之间。".into());
        }
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp") {
            return Err("来源文件只允许 JPG、PNG 或 WebP。".into());
        }
        result.push(path);
    }
    Ok(result)
}

fn validate_draft_request(request: &SaveResourceDraftRequest) -> Result<(), String> {
    let name = request.display_name.trim();
    if name.is_empty() || name.chars().count() > 160 {
        return Err("资源草稿名称必须为 1—160 个字符。".into());
    }
    if request.description.chars().count() > 4_000 {
        return Err("资源草稿说明最多 4000 个字符。".into());
    }
    if request.resource_group.chars().count() > 160
        || request.related_reference.chars().count() > 200
    {
        return Err("资源分组或关联引用过长。".into());
    }
    if request.tags.len() > 40 || request.member_references.len() > 200 {
        return Err("标签最多 40 个，动作集成员最多 200 个。".into());
    }
    if request.cover_reference.chars().count() > 200 {
        return Err("动作集封面引用最多 200 个字符。".into());
    }
    if request.target_resource_type == "action_set"
        && !request.cover_reference.trim().is_empty()
        && !request
            .member_references
            .iter()
            .any(|reference| reference.trim() == request.cover_reference.trim())
    {
        return Err("动作集封面必须来自已选择的动作卡。".into());
    }
    if matches!(
        request.target_resource_type.as_str(),
        "model_profile" | "appearance_profile"
    ) && !request.source_files.is_empty()
        && !request.sensitive_asset_confirmed
    {
        return Err("模特或外观来源图属于敏感资产，必须先明确确认。".into());
    }
    Ok(())
}

fn missing_fields(request: &SaveResourceDraftRequest) -> Vec<String> {
    let mut missing = vec!["正式稳定 ID".into()];
    match request.target_resource_type.as_str() {
        "action_card" => {
            missing.extend(["语义版本与双语动作字段".into(), "兼容/排除规则复核".into()]);
            if request.source_files.is_empty() {
                missing.push("可验证来源图".into());
            }
        }
        "action_set" => {
            missing.push("语义版本与确定性轮换策略".into());
            if request.member_references.is_empty() {
                missing.push("已验证动作卡成员".into());
            }
        }
        "model_profile" => {
            missing.push("稳定身份双语说明".into());
            if request.source_files.is_empty() {
                missing.push("身份来源图".into());
            }
        }
        "appearance_profile" => {
            missing.push("语义版本与外观字段".into());
            if request.related_reference.trim().is_empty() {
                missing.push("MODEL 稳定引用".into());
            }
            if request.source_files.is_empty() {
                missing.push("外观来源图".into());
            }
        }
        "source_asset" => {
            missing.push("来源授权与职责复核".into());
            if request.source_files.is_empty() {
                missing.push("原始图片".into());
            }
        }
        _ => {}
    }
    missing
}

fn repository_root(repository_path: &Path) -> Result<PathBuf, String> {
    let repository = validate_repository_path(repository_path)?;
    Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))
}

fn supported_resource_types() -> [&'static str; 5] {
    [
        "action_card",
        "action_set",
        "model_profile",
        "appearance_profile",
        "source_asset",
    ]
}

fn validate_resource_type(value: &str) -> Result<(), String> {
    if supported_resource_types().contains(&value) {
        Ok(())
    } else {
        Err("资源类型只允许动作卡、动作集、模特、外观或来源图片。".into())
    }
}

fn policies() -> ResourceLibraryPolicies {
    ResourceLibraryPolicies {
        registration_state: "unregistered",
        may_update_registry: false,
        may_write_formal_resources: false,
        may_build_prompt: false,
        may_publish: false,
    }
}

fn resource_type_slug(value: &str) -> &'static str {
    match value {
        "action_card" => "ACTION",
        "action_set" => "SET",
        "model_profile" => "MODEL",
        "appearance_profile" => "LOOK",
        "source_asset" => "SOURCE",
        _ => "RESOURCE",
    }
}

fn resource_type_label(value: &str) -> &'static str {
    match value {
        "action_card" => "动作卡",
        "action_set" => "动作集",
        "model_profile" => "模特",
        "appearance_profile" => "外观档案",
        "source_asset" => "来源图片",
        _ => "资源",
    }
}

fn validate_draft_id(value: &str) -> Result<(), String> {
    if value.starts_with("RDRAFT-")
        && value.len() <= 100
        && value
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-')
    {
        Ok(())
    } else {
        Err("资源草稿 ID 格式不安全。".into())
    }
}

fn valid_legacy_action_label(value: &str) -> bool {
    value.len() == 3
        && matches!(value.as_bytes()[0], b'P' | b'B')
        && value.as_bytes()[1..].iter().all(u8::is_ascii_digit)
}

fn read_json_limited(path: &Path, label: &str) -> Result<Value, String> {
    let metadata = fs::metadata(path).map_err(|error| format!("无法读取 {label}：{error}"))?;
    if metadata.len() > MAX_JSON_BYTES {
        return Err(format!("{label} 超过 2 MB 安全上限。"));
    }
    serde_json::from_slice(&fs::read(path).map_err(|error| format!("无法读取 {label}：{error}"))?)
        .map_err(|error| format!("{label} 无法解析：{error}"))
}

fn localized_text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(|value| {
            value
                .get("zh-CN")
                .or_else(|| value.get("en-US"))
                .and_then(Value::as_str)
        })
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn string_array(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn normalized_strings(values: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for value in values {
        let value = value.trim();
        if !value.is_empty() && !result.iter().any(|item| item == value) {
            result.push(value.into());
        }
    }
    result
}

fn required_text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("缺少文本字段 {key}。"))
}

fn sanitize_filename(value: &str) -> String {
    let mut result: String = value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect();
    if result.is_empty() {
        result = "source-image".into();
    }
    if result.len() > 120 {
        result.truncate(120);
    }
    result
}

fn write_json_atomic(path: &Path, value: &Value) -> Result<(), String> {
    let payload =
        serde_json::to_vec_pretty(value).map_err(|error| format!("无法生成草稿 JSON：{error}"))?;
    write_bytes_atomic(path, &payload)
}

fn write_bytes_atomic(path: &Path, payload: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("草稿目标路径无效。")?;
    fs::create_dir_all(parent).map_err(|error| format!("无法创建草稿目录：{error}"))?;
    let temporary = path.with_extension(format!("tmp.{}", std::process::id()));
    fs::write(&temporary, payload).map_err(|error| format!("无法写入草稿临时文件：{error}"))?;
    if path.exists() {
        fs::remove_file(path).map_err(|error| format!("无法替换草稿文件：{error}"))?;
    }
    fs::rename(&temporary, path).map_err(|error| format!("无法提交草稿文件：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    fn isolated_repository() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("yuancipu-resources-{nonce}"));
        fs::create_dir_all(root.join("prompts")).unwrap();
        fs::create_dir_all(root.join("evaluations")).unwrap();
        fs::create_dir_all(root.join("scripts")).unwrap();
        fs::write(root.join("AGENTS.md"), "# isolated").unwrap();
        fs::write(root.join("scripts/Test-PromptRepository.ps1"), "exit 0").unwrap();
        fs::write(root.join("registry.json"),
            r#"{"schema_version":1,"repository_id":"FR-META-PROMPT","updated_at":"2026-08-27","prompt_families":[],"evaluation_cases":[],"evaluation_runs":[],"comparisons":[]}"#).unwrap();
        root
    }

    #[test]
    fn prefers_formal_action_cards_after_shadow_candidates_are_promoted() {
        let page = read_resource_library_path(&repository(), "action_card", "", 0, 100)
            .expect("formal action cards");
        assert_eq!(page.total, 41);
        assert!(
            page.items
                .iter()
                .all(|item| !item.shadow && item.stable_reference.is_some())
        );
        assert!(
            page.items
                .iter()
                .any(|item| { item.stable_reference.as_deref() == Some("ACT-POSE-0001@1.0.0") })
        );
        let b07 = page
            .items
            .iter()
            .find(|item| item.id == "ACT-POSE-0040")
            .expect("B07 grouped action card");
        assert_eq!(b07.stable_reference.as_deref(), Some("ACT-POSE-0040@1.1.0"));
        assert_eq!(b07.version_count, 2);
        assert_eq!(
            b07.available_versions
                .iter()
                .map(|version| version.stable_reference.as_str())
                .collect::<Vec<_>>(),
            vec!["ACT-POSE-0040@1.1.0", "ACT-POSE-0040@1.0.0"]
        );
    }

    #[test]
    fn creates_only_an_unregistered_workspace_and_codex_task() {
        let root = isolated_repository();
        let source = root.join("pose.png");
        fs::write(&source, b"fake-image-bytes").unwrap();
        let registry_before = fs::read(root.join("registry.json")).unwrap();
        let result = save_resource_draft_path(
            &root,
            SaveResourceDraftRequest {
                target_resource_type: "action_card".into(),
                display_name: "抬手侧身动作".into(),
                description: "用于上衣正面半身机位。".into(),
                resource_group: "上衣".into(),
                related_reference: "MP-ECOM-TOPS-001@6.0.0#source".into(),
                tags: vec!["tops".into(), "half-body".into()],
                member_references: Vec::new(),
                cover_reference: String::new(),
                source_files: vec![source.to_string_lossy().into()],
                sensitive_asset_confirmed: false,
            },
        )
        .expect("resource draft");
        assert_eq!(result.registration_state, "unregistered");
        assert!(
            !result.registry_changed
                && !result.formal_resources_changed
                && !result.prompt_built
                && !result.published
        );
        assert_eq!(
            registry_before,
            fs::read(root.join("registry.json")).unwrap()
        );
        let workspace_root = root.join(result.draft.workspace_relative_path.replace('/', "\\"));
        assert!(workspace_root.join("workspace.json").is_file());
        assert!(workspace_root.join("inputs/01-pose.png").is_file());
        assert!(!root.join("resources").exists());
        let task = build_resource_draft_codex_task_path(&root, &result.draft.draft_id)
            .expect("Codex task");
        assert!(task.body.contains("不授权切换"));
        assert!(workspace_root.join("codex-task.md").is_file());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn sensitive_model_sources_require_confirmation() {
        let request = SaveResourceDraftRequest {
            target_resource_type: "model_profile".into(),
            display_name: "模特 A".into(),
            description: String::new(),
            resource_group: String::new(),
            related_reference: String::new(),
            tags: Vec::new(),
            member_references: Vec::new(),
            cover_reference: String::new(),
            source_files: vec!["identity.png".into()],
            sensitive_asset_confirmed: false,
        };
        assert!(
            validate_draft_request(&request)
                .unwrap_err()
                .contains("敏感资产")
        );
    }

    #[test]
    fn action_set_cover_must_be_one_of_its_members() {
        let mut request = SaveResourceDraftRequest {
            target_resource_type: "action_set".into(),
            display_name: "女装上衣动作集".into(),
            description: String::new(),
            resource_group: "上衣".into(),
            related_reference: String::new(),
            tags: Vec::new(),
            member_references: vec!["ACT-POSE-0001@1.0.0".into()],
            cover_reference: "ACT-POSE-0002@1.0.0".into(),
            source_files: Vec::new(),
            sensitive_asset_confirmed: false,
        };
        assert!(
            validate_draft_request(&request)
                .unwrap_err()
                .contains("封面必须来自")
        );
        request.cover_reference = "ACT-POSE-0001@1.0.0".into();
        validate_draft_request(&request).expect("selected member can be the cover");
    }

    #[test]
    fn action_set_workspace_preserves_member_order_and_cover_for_codex() {
        let root = isolated_repository();
        let result = save_resource_draft_path(
            &root,
            SaveResourceDraftRequest {
                target_resource_type: "action_set".into(),
                display_name: "女装上衣动作集".into(),
                description: "按用户挑选顺序建立动作集。".into(),
                resource_group: "上衣".into(),
                related_reference: String::new(),
                tags: vec!["tops".into()],
                member_references: vec!["ACT-POSE-0002@1.0.0".into(), "ACT-POSE-0001@1.0.0".into()],
                cover_reference: "ACT-POSE-0002@1.0.0".into(),
                source_files: Vec::new(),
                sensitive_asset_confirmed: false,
            },
        )
        .expect("action set draft");
        assert_eq!(result.draft.input_count, 2);
        let workspace_root = root.join(result.draft.workspace_relative_path.replace('/', "\\"));
        let workspace: Value = serde_json::from_str(
            &fs::read_to_string(workspace_root.join("workspace.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            workspace
                .pointer("/user_inputs/member_references/0")
                .and_then(Value::as_str),
            Some("ACT-POSE-0002@1.0.0")
        );
        assert_eq!(
            workspace
                .pointer("/user_inputs/cover_reference")
                .and_then(Value::as_str),
            Some("ACT-POSE-0002@1.0.0")
        );
        let task = build_resource_draft_codex_task_path(&root, &result.draft.draft_id)
            .expect("Codex task");
        assert!(
            task.body
                .contains("ACT-POSE-0002@1.0.0 → ACT-POSE-0001@1.0.0")
        );
        assert!(task.body.contains("动作集封面：ACT-POSE-0002@1.0.0"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_manifest_paths_outside_resources() {
        let error = read_resource_manifest_path(&repository(), "registry.json")
            .expect_err("registry rejected");
        assert!(error.contains("资源 Manifest"));
    }
}
