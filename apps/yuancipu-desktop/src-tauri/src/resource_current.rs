//! One current, structured resource per stable ID. Legacy versioned files stay read-only.
use crate::{error::CommandError, repository::validate_repository_path};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, Weak},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const MAX_JSON_BYTES: u64 = 2 * 1024 * 1024;
const MAX_RESOURCES: usize = 2_000;
const TEXT_FIELDS: &[&str] = &[
    "visible_extent",
    "torso_balance",
    "limbs_contacts",
    "head_gaze",
    "expression",
    "hair_dynamics",
    "physical_requirements",
    "occlusion_risks",
];
pub const COMPLETE_TEXT_FIELDS: &[&str] = &[
    "pose_summary", "torso_balance", "lower_body", "body_tension", "limbs_contacts",
    "head_gaze", "expression", "hair_dynamics", "physical_requirements", "occlusion_risks",];
pub fn is_complete_action(card: &Value) -> bool {
    card["resource_type"] == "action_card" && card["schema_version"] == 3
}
const FLAG_FIELDS: &[&str] = &[
    "locomotion",
    "hair_touch",
    "two_hand_waist_or_hip",
    "requires_pockets",
    "requires_support",
    "requires_prop",
];
const FIT_FIELDS: &[&str] = &[
    "hem_landmark",
    "shoulder_placement",
    "sleeve_volume",
    "sleeve_endpoint",
    "body_ease",
];
const FRAMINGS: &[&str] = &[
    "half_body",
    "knee_up",
    "full_body",
    "seven_eighths",
    "unknown",
];
const ORIENTATIONS: &[&str] = &[
    "front",
    "front_three_quarter",
    "side",
    "back_three_quarter",
    "back",
    "unknown",
];
const DERIVED_FIELDS: &[&str] = &[
    "content_hash",
    "legacy_input",
    "undo_available",
    "thumbnail_path",
];
type CardLocks = HashMap<PathBuf, Weak<Mutex<()>>>;
static CARD_LOCKS: OnceLock<Mutex<CardLocks>> = OnceLock::new();

/// Shared with composition's final fingerprint check and publication transaction.
/// The persistent lock file is harmless: the OS releases its lock on process exit.
pub struct RepoLock {
    _file: File,
}

pub fn lock_repository(root: &Path) -> Result<RepoLock, String> {
    let folder = safe_path(root, Path::new(".fr-meta-prompt/yuancipu"))?;
    fs::create_dir_all(&folder).map_err(|e| format!("无法创建资源锁目录：{e}"))?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(folder.join("current-resources.lock"))
        .map_err(|e| format!("无法打开资源提交锁：{e}"))?;
    let started = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(RepoLock { _file: file }),
            Err(std::fs::TryLockError::WouldBlock)
                if started.elapsed() < Duration::from_secs(10) =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err("其他资源或融合构建正在提交，请稍后重试。".into());
            }
            Err(e) => return Err(format!("无法锁定资源提交：{e}")),
        }
    }
}

#[tauri::command]
pub fn list_current_resources(
    repository_path: String,
    include_archived: Option<bool>,
) -> Result<Value, CommandError> {
    let root = command_root(&repository_path)?;
    if include_archived.unwrap_or(false) {
        list_all(&root)
    } else {
        list(&root)
    }
    .map_err(command_error)
}

#[tauri::command]
pub fn read_current_resource(repository_path: String, id: String) -> Result<Value, CommandError> {
    let root = command_root(&repository_path)?;
    read(&root, &id).map_err(command_error)
}

#[tauri::command]
pub fn save_current_resource(
    repository_path: String,
    candidate: Value,
    expected_revision: u64,
    expected_hash: String,
) -> Result<Value, CommandError> {
    let root = command_root(&repository_path)?;
    save(&root, candidate, expected_revision, &expected_hash).map_err(command_error)
}

#[tauri::command]
pub fn undo_current_resource(
    repository_path: String,
    id: String,
    expected_revision: u64,
    expected_hash: String,
) -> Result<Value, CommandError> {
    let root = command_root(&repository_path)?;
    undo(&root, &id, expected_revision, &expected_hash).map_err(command_error)
}

#[tauri::command]
pub fn get_current_resource_usage(
    repository_path: String,
    id: String,
) -> Result<Value, CommandError> {
    let root = command_root(&repository_path)?;
    let _guard = lock_repository(&root).map_err(command_error)?;
    usage(&root, &id).map_err(command_error)
}

#[tauri::command]
pub fn set_current_resource_archived(
    repository_path: String,
    id: String,
    archived: bool,
    expected_revision: u64,
    expected_hash: String,
    expected_usage_hash: Option<String>,
) -> Result<Value, CommandError> {
    let root = command_root(&repository_path)?;
    set_archived(
        &root,
        &id,
        archived,
        expected_revision,
        &expected_hash,
        expected_usage_hash.as_deref(),
    )
    .map_err(command_error)
}

/// Reports current recipe/set references only. Existing prompt artifacts are immutable here.
pub fn usage(root: &Path, id: &str) -> Result<Value, String> {
    let card = read(root, id)?;
    let mut sets = Vec::new();
    let mut set_ids = BTreeSet::new();
    let mut fingerprints = Vec::new();
    for item in list_all(root)?.as_array().ok_or("资源列表无效。")? {
        if item["archived"] != true
            && item["resource_type"] == "action_set"
            && item["members"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == id))
        {
            sets.push(json!({"id":item["id"],"title":item["title"]}));
            set_ids.insert(item["id"].as_str().unwrap_or("").to_string());
            fingerprints.push(json!({"kind":"action_set","id":item["id"],"hash":hash(item)}));
        }
    }
    let mut compositions = Vec::new();
    let registry_path = safe_path(root, Path::new("registry.json"))?;
    if registry_path.is_file() {
        let registry = read_json(&registry_path)?;
        if let Some(entries) = registry["compositions"].as_array() {
            for entry in entries {
                let relative = entry["path"]
                    .as_str()
                    .ok_or("组合登记缺少路径，无法核对删除影响。")?;
                if !relative.replace('\\', "/").starts_with("compositions/") {
                    return Err("组合路径不在 compositions 内，无法核对删除影响。".into());
                }
                let recipe = read_json(&safe_path(root, Path::new(relative))?)?;
                let direct = recipe["fit_card_id"] == id
                    || recipe["action_card_ids"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|v| v == id))
                    || recipe["action_set_ids"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|v| v == id));
                let through_set = recipe["action_set_ids"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| set_ids.contains(v.as_str().unwrap_or(""))));
                if direct || through_set {
                    compositions.push(json!({"id":recipe["id"],"name":recipe["name"]}));
                    fingerprints
                        .push(json!({"kind":"composition","id":recipe["id"],"hash":hash(&recipe)}));
                }
            }
        }
    }
    let usage_hash = hash(&json!(fingerprints));
    Ok(
        json!({"id":id,"revision":card["revision"],"content_hash":card["content_hash"],
        "usage_hash":usage_hash,"compositions":compositions,"action_sets":sets}),
    )
}

pub fn set_archived(
    root: &Path,
    id: &str,
    archived: bool,
    expected_revision: u64,
    expected_hash: &str,
    expected_usage_hash: Option<&str>,
) -> Result<Value, String> {
    let _guard = lock_repository(root)?;
    let folder = card_folder(root, id)?;
    recover_transaction(&folder)?;
    let mut card = read(root, id)?;
    check_expected(Some(&card), expected_revision, expected_hash)?;
    if (card["archived"] == true) == archived {
        return Ok(card);
    }
    if archived {
        let impact = usage(root, id)?;
        if expected_usage_hash != impact["usage_hash"].as_str() {
            return Err("resource_conflict: 卡片引用已变化，请重新检查删除影响后再确认。".into());
        }
        card["archived"] = json!(true);
        card["update_summary"] =
            json!("已移入已删除，可恢复。原图与既有完整提示词保留；相关组合需处理资源引用。");
    } else {
        card.as_object_mut().unwrap().remove("archived");
        card["update_summary"] = json!("已恢复当前卡片；相关组合可重新检查。");
    }
    save_locked(root, card, expected_revision, expected_hash)
}

fn command_root(path: &str) -> Result<PathBuf, CommandError> {
    validate_repository_path(Path::new(path))
        .map(|s| PathBuf::from(s.path))
        .map_err(command_error)
}
fn command_error(message: String) -> CommandError {
    let code = if message.starts_with("resource_conflict:") {
        "resource_conflict"
    } else {
        "current_resource_failed"
    };
    CommandError::new(code, message, true)
}

/// All cards are returned once by stable ID, preferring current.json.
/// Legacy prose is intentionally omitted from the catalogue response.
pub fn list(root: &Path) -> Result<Value, String> {
    let all = list_all(root)?;
    Ok(json!(all
        .as_array()
        .ok_or("资源列表无效。")?
        .iter()
        .filter(|card| card["archived"] != true)
        .collect::<Vec<_>>()))
}

pub fn list_all(root: &Path) -> Result<Value, String> {
    let mut ids = BTreeSet::new();
    for directory in ["action-cards", "action-sets", "fit-cards"] {
        let path = safe_path(root, &Path::new("resources").join(directory))?;
        if !path.exists() {
            continue;
        }
        for entry in fs::read_dir(&path).map_err(|e| format!("无法读取资源库：{e}"))? {
            let entry = entry.map_err(|e| e.to_string())?;
            if !entry.file_type().map_err(|e| e.to_string())?.is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().to_string();
            if valid_id(&id) && resource_directory(&id).ok() == Some(directory) {
                ids.insert(id);
            }
            if ids.len() > MAX_RESOURCES {
                return Err("资源数量超过支持上限。".into());
            }
        }
    }
    let mut items = Vec::new();
    for id in ids {
        let folder = card_folder(root, &id)?;
        if !folder.join("current.json").exists() && latest_legacy(root, &id)?.is_none() {
            continue;
        }
        let mut card = read(root, &id)?;
        card.as_object_mut().unwrap().remove("legacy_input");
        items.push(card);
    }
    Ok(Value::Array(items))
}

pub fn read(root: &Path, id: &str) -> Result<Value, String> {
    let folder = card_folder(root, id)?;
    let path = safe_path(root, &folder.join("current.json"))?;
    let mut card = if path.exists() {
        let card = read_json(&path)?;
        validate(&card).map_err(|e| format!("{id} 当前内容无效：{e}"))?;
        if card["id"] != id {
            return Err(format!("{id} 路径与卡片 ID 不一致。"));
        }
        strip_derived(card)
    } else {
        let legacy = latest_legacy(root, id)?.ok_or_else(|| format!("找不到资源 {id}。"))?;
        project_legacy(id, &legacy)?
    };
    // Only unmigrated actions need old prose as task input. Rendering never reads it.
    if card["resource_type"] == "action_card" && card["readiness"] == "needs_update" {
        if let Some(reference) = card["origin_reference"].as_str() {
            let legacy = read_legacy_reference(root, reference)?;
            card["origin_content_hash"] = Value::String(hash(&legacy));
            card["legacy_input"] = legacy;
        }
    }
    let digest = hash(&card);
    // A damaged optional backup must not hide otherwise valid current content.
    let can_undo = read_undo(&folder).ok().flatten().is_some_and(|backup| {
        card["archived"] != true
            && backup["previous"]["archived"] != true
            && backup["target_revision"] == card["revision"]
            && backup["target_hash"] == digest
    });
    card["content_hash"] = Value::String(digest);
    card["undo_available"] = Value::Bool(can_undo);
    // Missing images are diagnosed by the update task, and do not hide a usable card.
    if let Ok(images) = source_images(root, &card) {
        if let Some(image) = images.first() {
            if let Ok(root) = root.canonicalize() {
                if let Ok(relative) = image.strip_prefix(root) {
                    card["thumbnail_path"] =
                        Value::String(relative.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    Ok(card)
}

pub fn save(
    root: &Path,
    mut candidate: Value,
    expected_revision: u64,
    expected_hash: &str,
) -> Result<Value, String> {
    let id = string(&candidate, "id")?.to_string();
    let folder = card_folder(root, &id)?;
    let lock = card_lock(&folder)?;
    let _card_guard = lock.lock().map_err(|_| "资源写锁已中断。".to_string())?;
    let _repo_guard = lock_repository(root)?;
    recover_transaction(&folder)?;
    let previous = read(root, &id).ok();
    check_expected(previous.as_ref(), expected_revision, expected_hash)?;
    if candidate["archived"] == true
        || previous
            .as_ref()
            .is_some_and(|card| card["archived"] == true)
    {
        return Err("已删除的卡片请先恢复；删除或恢复须使用专用入口。".into());
    }
    if let Some(current) = &previous {
        if candidate.get("source_asset_references") != current.get("source_asset_references") {
            return Err("参考图来源须通过更换／补充参考图入口维护，不能直接改写来源引用。".into());
        }
        if current["source_review_required"] == true
            && !candidate["source_review_required"].is_boolean()
        {
            return Err(
                "参考图尚待复核，请明确保留待复核状态或完成核对，不能省略复核标记。".into(),
            );
        }
    }
    if previous
        .as_ref()
        .is_some_and(|card| card["source_review_required"] == true)
        && candidate["source_review_required"] == false
    {
        if let Some(unknowns) = candidate["unknowns"].as_array_mut() {
            unknowns
                .retain(|item| item.as_str() != Some(crate::resource_create::SOURCE_REVIEW_NOTICE));
        }
    }
    save_locked(root, candidate, expected_revision, expected_hash)
}

/// Caller must hold the repository lock. Used by creation to commit sources and
/// the first current card together without recursively acquiring the OS lock.
pub(crate) fn save_locked(
    root: &Path,
    candidate: Value,
    expected_revision: u64,
    expected_hash: &str,
) -> Result<Value, String> {
    let id = string(&candidate, "id")?.to_string();
    let folder = card_folder(root, &id)?;
    recover_transaction(&folder)?;
    let existing = if folder.join("current.json").exists() || latest_legacy(root, &id)?.is_some() {
        Some(read(root, &id)?)
    } else {
        None
    };
    check_expected(existing.as_ref(), expected_revision, expected_hash)?;
    let mut candidate = strip_derived(candidate);
    if let Some(previous) = &existing {
        for field in [
            "id",
            "resource_type",
            "origin_reference",
            "origin_content_hash",
        ] {
            if candidate.get(field) != previous.get(field) {
                return Err(format!(
                    "{field} 是卡片身份/迁移来源，不能在内容整理时改写。"
                ));
            }
        }
    }
    candidate["revision"] = json!(expected_revision
        .checked_add(1)
        .ok_or("资源修订号已溢出。")?);
    validate(&candidate)?;
    validate_references(root, &candidate)?;
    let previous = existing.as_ref().map(|v| strip_derived(v.clone()));
    let next_undo = previous.map(|previous| {
        json!({
            "schema_version": 1, "target_revision": candidate["revision"],
            "target_hash": hash(&candidate), "previous": previous,
        })
    });
    commit(&folder, &candidate, next_undo.as_ref())?;
    read(root, &id)
}

pub fn undo(
    root: &Path,
    id: &str,
    expected_revision: u64,
    expected_hash: &str,
) -> Result<Value, String> {
    let folder = card_folder(root, id)?;
    let lock = card_lock(&folder)?;
    let _card_guard = lock.lock().map_err(|_| "资源写锁已中断。".to_string())?;
    let _repo_guard = lock_repository(root)?;
    recover_transaction(&folder)?;
    let current = read(root, id)?;
    check_expected(Some(&current), expected_revision, expected_hash)?;
    if current["archived"] == true {
        return Err("已删除的卡片请使用恢复入口。".into());
    }
    let backup = read_undo(&folder)?.ok_or("没有可撤销的资源更新。")?;
    if backup["target_revision"] != current["revision"] || backup["target_hash"] != hash(&current) {
        return Err("resource_conflict: 更新后卡片已有其他修改，不能用旧备份覆盖。".into());
    }
    let mut previous = backup
        .get("previous")
        .cloned()
        .ok_or("撤销备份缺少有效内容。")?;
    if previous["id"] != id || previous["resource_type"] != current["resource_type"] {
        return Err("撤销备份与当前卡片身份不符。".into());
    }
    if previous["archived"] == true {
        return Err("删除与恢复请使用专用入口，不能通过内容撤销重新删除卡片。".into());
    }
    // A first migration can undo to the visible, legacy-backed needs_update state.
    if previous["readiness"] == "needs_update" && previous["resource_type"] == "action_card" {
        if let Some(origin) = previous["origin_reference"].as_str() {
            let legacy = read_legacy_reference(root, origin)?;
            if previous["origin_content_hash"] != hash(&legacy) {
                return Err("resource_conflict: 旧迁移输入已改变，不能恢复为另一份旧内容。".into());
            }
        }
    }
    previous["revision"] = json!(expected_revision
        .checked_add(1)
        .ok_or("资源修订号已溢出。")?);
    previous["update_summary"] = json!("已撤销上次更新，恢复更新前的有效内容。");
    validate(&previous)?;
    commit(&folder, &previous, None)?;
    read(root, id)
}

fn check_expected(current: Option<&Value>, revision: u64, digest: &str) -> Result<(), String> {
    let matches = match current {
        Some(current) => current["revision"].as_u64() == Some(revision) && hash(current) == digest,
        None => revision == 0 && digest.is_empty(),
    };
    if matches {
        Ok(())
    } else {
        Err("resource_conflict: 卡片在任务开始后已发生变化，请重新读取后再更新。".into())
    }
}

/// SHA-256 of canonical JSON. Only transient UI/task fields are excluded.
pub fn hash(value: &Value) -> String {
    let canonical = canonicalize_json(strip_derived(value.clone()));
    format!(
        "sha256:{:x}",
        Sha256::digest(serde_json::to_vec(&canonical).unwrap_or_default())
    )
}

fn canonicalize_json(value: Value) -> Value {
    match value {
        Value::Object(object) => {
            let sorted: std::collections::BTreeMap<_, _> = object
                .into_iter()
                .map(|(key, value)| (key, canonicalize_json(value)))
                .collect();
            Value::Object(sorted.into_iter().collect())
        }
        Value::Array(array) => Value::Array(array.into_iter().map(canonicalize_json).collect()),
        other => other,
    }
}
fn strip_derived(mut value: Value) -> Value {
    if let Some(object) = value.as_object_mut() {
        for field in DERIVED_FIELDS {
            object.remove(*field);
        }
    }
    value
}

pub fn validate(card: &Value) -> Result<(), String> {
    let object = card.as_object().ok_or("资源必须是 JSON 对象。")?;
    let common = [
        "$schema",
        "schema_version",
        "resource_type",
        "id",
        "revision",
        "title",
        "origin_reference",
        "origin_content_hash",
        "source_asset_references",
        "readiness",
        "unknowns",
        "update_summary",
        "facts",
        "flags",
        "members",
        "strategy",
        "fit",
        "maintenance_basis",
        "creation_input",
        "completion_notes",
        "archived",
        "source_review_required",
    ];
    for key in object.keys() {
        if !common.contains(&key.as_str()) && !DERIVED_FIELDS.contains(&key.as_str()) {
            return Err(format!(
                "不支持字段 {key}；旧正文不能作为第二份动作内容保留。"
            ));
        }
    }
    if card["schema_version"] != 2 && !is_complete_action(card) {
        return Err("资源格式须为旧格式2或完整动作格式3。".into());
    }
    if is_complete_action(card) {
        bilingual(&card["completion_notes"], "completion_notes", 4_000)?;
    } else { ensure_absent(card, &["completion_notes"])?; }
    let id = string(card, "id")?;
    let expected_type = match resource_directory(id)? {
        "action-cards" => "action_card",
        "action-sets" => "action_set",
        _ => "fit_card",
    };
    if string(card, "resource_type")? != expected_type {
        return Err("资源类型与稳定 ID 前缀不匹配。".into());
    }
    card["revision"]
        .as_u64()
        .ok_or("revision 必须为非负整数。")?;
    bilingual(&card["title"], "title", 200)?;
    if !card.get("origin_reference").is_some_and(|v| {
        v.is_null()
            || v.as_str().is_some_and(|r| {
                r.split_once('@').is_some_and(|(origin_id, version)| {
                    origin_id == id && semver(version).is_some()
                })
            })
    }) {
        return Err("origin_reference 必须为当前 ID 的明确旧版本引用，或 null。".into());
    }
    if let Some(v) = card.get("origin_content_hash") {
        if !v.as_str().is_some_and(valid_hash) {
            return Err("origin_content_hash 必须为 sha256 摘要。".into());
        }
    }
    let sources = strings(card, "source_asset_references", 20)?;
    if sources
        .iter()
        .any(|s| !valid_id(s) || !s.starts_with("SRC-"))
    {
        return Err("来源必须使用 SRC- 稳定 ID。".into());
    }
    unique(&sources, "source_asset_references")?;
    let readiness = string(card, "readiness")?;
    if !["ready", "needs_information", "needs_update"].contains(&readiness) {
        return Err("readiness 状态无效。".into());
    }
    for field in ["archived", "source_review_required"] {
        if card.get(field).is_some_and(|value| !value.is_boolean()) {
            return Err(format!("{field} 必须是布尔值。"));
        }
    }
    if card["source_review_required"] == true && card["readiness"] == "ready" {
        return Err("参考图已更改，须先对照当前图片重新整理或确认结构字段，才能标为可用。".into());
    }
    strings(card, "unknowns", 64)?;
    text_value(&card["update_summary"], "update_summary", 4_000, true)?;
    if let Some(input) = card.get("creation_input") {
        text_value(input, "creation_input", 4_000, true)?;
    }
    if let Some(basis) = card.get("maintenance_basis") {
        let object = basis.as_object().ok_or("maintenance_basis 必须是对象。")?;
        if basis.get("standard_id").is_some() {
            exact_keys(
                object,
                &[
                    "standard_id",
                    "revision",
                    "resource_format",
                    "specification_hash",
                    "schema_hash",
                    "content_hash",
                ],
                "maintenance_basis",
            )?;
            if basis["standard_id"] != "FR-RESOURCE-CARD"
                || !basis["revision"]
                    .as_u64()
                    .is_some_and(|revision| revision > 0)
                || !matches!(basis["resource_format"].as_u64(), Some(2 | 3))
                || ["specification_hash", "schema_hash", "content_hash"]
                    .iter()
                    .any(|field| !string(basis, field).is_ok_and(valid_hash))
            {
                return Err(
                    "maintenance_basis 必须包含独立规范 ID、修订、支持的格式和有效摘要。".into(),
                );
            }
        } else {
            exact_keys(
                object,
                &[
                    "prompt_id",
                    "version",
                    "resource_format",
                    "specification_hash",
                    "manifest_hash",
                ],
                "maintenance_basis",
            )?;
            let prompt_id = string(basis, "prompt_id")?;
            if !prompt_id.starts_with("MP-")
                || !valid_id(prompt_id)
                || semver(string(basis, "version")?).is_none()
                || basis["resource_format"] != 2
                || !string(basis, "specification_hash").is_ok_and(valid_hash)
                || !string(basis, "manifest_hash").is_ok_and(valid_hash)
            {
                return Err(
                    "maintenance_basis 必须包含明确 Prompt 版本、格式 2 和有效规则摘要。".into(),
                );
            }
        }
    }
    match expected_type {
        "action_card" => validate_action(card),
        "action_set" => {
            ensure_absent(card, &["facts", "flags", "fit"])?;
            let members = strings(card, "members", MAX_RESOURCES)?;
            if members.is_empty() {
                return Err("动作集至少需要一张动作卡。".into());
            }
            if members
                .iter()
                .any(|m| !valid_id(m) || !m.starts_with("ACT-"))
            {
                return Err("动作集成员必须为动作卡稳定 ID，不带 @版本。".into());
            }
            unique(&members, "members")?;
            if card["strategy"] != "base_rotation" {
                return Err("当前动作集策略仅支持 base_rotation，配额由基础接口决定。".into());
            }
            Ok(())
        }
        _ => validate_fit(card),
    }
}

pub const COMPANION_TROUSER_FIELDS: &[&str] = &[
    "applicability", "leg_volume", "hem_landmark", "structural_constraints", "evidence_scope",
];

fn validate_companion_trousers(card: &Value) -> Result<(), String> {
    let Some(companion) = card["fit"].get("companion_trousers") else { return Ok(()); };
    let fields = companion.as_object().ok_or("fit.companion_trousers 必须是可选裤装版型对象。")?;
    exact_keys(fields, COMPANION_TROUSER_FIELDS, "fit.companion_trousers")?;
    for field in COMPANION_TROUSER_FIELDS {
        bilingual(&fields[*field], &format!("fit.companion_trousers.{field}"), 4_000)?;
        if card["readiness"] == "ready" {
            for language in ["zh-CN", "en-US"] {
                if is_unknown(fields[*field][language].as_str().unwrap_or("")) {
                    return Err(format!("裤装版型 {field} 的 {language} 仍未知，不能标为就绪。"));
                }
            }
        }
    }
    Ok(())
}

pub fn render_companion_trousers(card: &Value, language: &str) -> Result<String, String> {
    validate_companion_trousers(card)?;
    let Some(companion) = card["fit"].get("companion_trousers") else { return Ok(String::new()); };
    if !matches!(language, "zh-CN" | "en-US") { return Err("不支持的版型语言。".into()); }
    let mut result = if language == "zh-CN" {
        "\n### 本卡可选伴随长裤版型\n仅在本次穿搭实际包含构造兼容的长裤时应用；不新增长裤或替换裙装/短裤。不适用时保持穿搭来源，上衣目标照常生效。\n".to_owned()
    } else {
        "\n### Optional companion-trouser fit from this card\nApply only to structurally compatible long trousers actually present in the outfit. Do not add trousers or replace skirts/shorts. If inapplicable, retain the outfit reference and continue applying the top fit.\n".to_owned()
    };
    for (field, zh, en) in [
        ("applicability", "裤装适用范围", "Trouser applicability"),
        ("leg_volume", "裤管宽度与容量", "Leg width and volume"),
        ("hem_landmark", "裤脚与鞋地关系", "Hem, footwear and floor relationship"),
        ("structural_constraints", "裤装结构边界", "Trouser construction constraints"),
        ("evidence_scope", "裤装目标依据", "Trouser target evidence"),
    ] {
        result.push_str(&format!("- {}: {}\n", if language == "zh-CN" { zh } else { en }, companion[field][language].as_str().unwrap_or("")));
    }
    Ok(result)
}

fn validate_fit(card: &Value) -> Result<(), String> {
    validate_companion_trousers(card)?;
    ensure_absent(card, &["facts", "flags", "members", "strategy"])?;
    let fit = &card["fit"];
    fit.as_object().ok_or("fit 必须是版型对象。")?;
    bilingual(
        &fit["structural_constraints"],
        "fit.structural_constraints",
        4_000,
    )?;
    let features = fit["features"]
        .as_object()
        .ok_or("fit.features 必须是版型几何对象。")?;
    exact_keys(features, FIT_FIELDS, "fit.features")?;
    for field in FIT_FIELDS {
        bilingual(&features[*field], &format!("fit.features.{field}"), 4_000)?;
    }
    if fit.get("body").is_some() || fit.get("outfit").is_some() || fit.get("action").is_some() {
        return Err("版型卡不能包含穿搭或动作正文。".into());
    }
    if let Some(kind) = fit.get("kind") {
        if kind != "neutral_baseline" && kind != "reference_fit" {
            return Err("版型 kind 只能是 neutral_baseline 或 reference_fit。".into());
        }
    }
    if fit.get("applicable_categories").is_some() {
        let categories = strings(fit, "applicable_categories", 32)?;
        if categories.is_empty() || categories.iter().any(|v| v.chars().count() > 100) {
            return Err("版型适用品类不能为空，单项不能超过100字。".into());
        }
        unique(&categories, "fit.applicable_categories")?;
    }
    for field in ["applicability", "evidence_scope"] {
        if fit.get(field).is_some() {
            bilingual(&fit[field], &format!("fit.{field}"), 4_000)?;
        }
    }
    if card["readiness"] == "ready" {
        if !fit["applicable_categories"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
        {
            return Err("就绪版型卡需要明确适用品类。".into());
        }
        let mut required = FIT_FIELDS
            .iter()
            .map(|f| (format!("features.{f}"), &features[*f]))
            .collect::<Vec<_>>();
        required.push((
            "structural_constraints".into(),
            &fit["structural_constraints"],
        ));
        if fit["kind"] != "neutral_baseline" {
            required.push(("applicability".into(), &fit["applicability"]));
            required.push(("evidence_scope".into(), &fit["evidence_scope"]));
        }
        for (field, value) in required {
            bilingual(value, &format!("fit.{field}"), 4_000)?;
            for language in ["zh-CN", "en-US"] {
                if is_unknown(value[language].as_str().unwrap_or("")) {
                    return Err(format!("版型 {field} 的 {language} 仍未知，不能标为就绪。"));
                }
            }
        }
    }
    Ok(())
}

fn validate_action(card: &Value) -> Result<(), String> {
    ensure_absent(card, &["members", "strategy", "fit"])?;
    let facts = card["facts"]
        .as_object()
        .ok_or("facts 必须是结构化事实对象。")?;
    let complete = is_complete_action(card);
    let fields = if complete { COMPLETE_TEXT_FIELDS } else { TEXT_FIELDS };
    let mut keys = fields.to_vec();
    keys.push("orientation");
    if !complete { keys.push("native_framing"); }
    exact_keys(facts, &keys, "facts")?;
    let framing = if complete { "complete_pose" } else { string(&card["facts"], "native_framing")? };
    let orientation = string(&card["facts"], "orientation")?;
    if !complete && !FRAMINGS.contains(&framing) {
        return Err("native_framing 无效；不能用 adaptive 隐含补全肢体。".into());
    }
    if !ORIENTATIONS.contains(&orientation) {
        return Err("orientation 无效。".into());
    }
    for field in fields {
        bilingual(&facts[*field], &format!("facts.{field}"), 4_000)?;
        reject_content_pollution(&facts[*field], field)?;
    }
    let flags = card["flags"]
        .as_object()
        .ok_or("flags 必须是筛选标记对象。")?;
    exact_keys(flags, FLAG_FIELDS, "flags")?;
    for field in FLAG_FIELDS {
        if !(flags[*field].is_boolean() || flags[*field].is_null()) {
            return Err(format!(
                "flags.{field} 必须为 true、false 或 null（未知）。"
            ));
        }
    }
    if card["readiness"] == "ready" {
        if framing == "unknown" || orientation == "unknown" || flags.values().any(Value::is_null) {
            return Err("可用动作必须明确朝向、完整动作（旧卡含原生景别）和筛选标记；未知不可当作 false。".into());
        }
        if complete {
            for lang in ["zh-CN", "en-US"] {
                if is_unknown(card["completion_notes"][lang].as_str().unwrap_or("")) {
                    return Err("完整动作须明确补全依据或说明无需补全。".into());
                }
            }
        }
        let required_fields: &[&str] = if complete {
            &["pose_summary", "torso_balance", "lower_body", "body_tension", "limbs_contacts", "head_gaze"]
        } else { &["visible_extent", "torso_balance", "limbs_contacts", "head_gaze"] };
        for field in required_fields {
            for lang in ["zh-CN", "en-US"] {
                if is_unknown(facts[*field][lang].as_str().unwrap_or("")) {
                    return Err(format!(
                        "可用动作缺少 {field} 的确定动作描述，请标为 needs_information。"
                    ));
                }
            }
        }
        if flags["requires_support"] == true
            || flags["requires_pockets"] == true
            || flags["requires_prop"] == true
            || flags["locomotion"] == true
        {
            for lang in ["zh-CN", "en-US"] {
                if is_unknown(facts["physical_requirements"][lang].as_str().unwrap_or("")) {
                    return Err("动作需要物理条件，但 physical_requirements 未说明。".into());
                }
            }
        }
    }
    Ok(())
}

fn reject_content_pollution(value: &Value, field: &str) -> Result<(), String> {
    for language in ["zh-CN", "en-US"] {
        let text = value[language].as_str().unwrap_or("").to_lowercase();
        let prohibited = [
            "户外优先",
            "工作室、墙面或",
            "静态户外兼容",
            "outdoor preferred",
            "prefer outdoor",
            "compatible with studio",
            "studio, wall, or",
            "product_visibility",
            "中分长卷发",
            "long softly waved hair",
            "middle-parted long",
            "v01",
            "v28",
        ];
        if let Some(term) = prohibited.iter().find(|term| text.contains(**term)) {
            return Err(format!(
                "facts.{field} 含越界内容“{term}”；通用卡不能保存场景偏好、静态发型或基础版本轮换规则。"
            ));
        }
    }
    Ok(())
}

/// The sole prose renderer. No legacy description, summary, or independently edited
/// second-language paragraph can enter an action block through another code path.
pub fn render_action(card: &Value, language: &str) -> Result<String, String> {
    validate(card)?;
    if card["resource_type"] != "action_card" {
        return Err("只能渲染动作卡。".into());
    }
    if card["archived"] == true {
        return Err("已删除的动作卡不能编译，请先恢复。".into());
    }
    if card["source_review_required"] == true {
        return Err("参考图已更改，动作事实尚待复核。".into());
    }
    if card["readiness"] != "ready" {
        return Err(format!("{} 尚未就绪，不能编译。", card["id"]));
    }
    if !["zh-CN", "en-US"].contains(&language) {
        return Err("仅支持 zh-CN 和 en-US。".into());
    }
    let zh = language == "zh-CN";
    if is_complete_action(card) {
        let labels_zh = ["整体姿态", "躯干与重心", "固定下半身", "承重与松紧", "四肢与接触", "头部与视线", "表情", "头发动态", "必要条件", "遮挡与衣物响应"];
        let labels_en = ["Whole-body pose", "Torso and balance", "Fixed lower body", "Support and tension", "Limbs and contacts", "Head and gaze", "Expression", "Hair dynamics", "Physical requirements", "Occlusion and garment response"];
        let labels = if zh { labels_zh } else { labels_en };
        let mut lines = vec![format!("{} | {} | {}", string(card, "id")?, card["title"][language].as_str().unwrap_or(""), string(&card["facts"], "orientation")?)];
        for (index, field) in COMPLETE_TEXT_FIELDS.iter().enumerate() {
            lines.push(format!("{}: {}", labels[index], card["facts"][*field][language].as_str().unwrap_or("")));
        }
        lines.push(if zh {
            "执行这一套固定完整动作；按机位裁切，不重新猜腿脚、不镜像，不改变已定自然承重或额外增加腿部动作。先保持整体重量、肩胸骨盆关系和松紧，再落实局部；保留本卡独有的表现状态。".into()
        } else {
            "Execute this fixed complete pose and crop for the shot. Do not re-invent the legs, mirror, alter the defined natural weight distribution or add extra leg gestures. Preserve whole-body weight, shoulder-ribcage-pelvis relationships and tension before local detail, keeping this card's own performance.".into()
        });
        return Ok(lines.join("\n"));
    }
    let framing = match card["facts"]["native_framing"].as_str().unwrap_or("") {
        "half_body" => {
            if zh {
                "原生半身"
            } else {
                "Native half body"
            }
        }
        "knee_up" => {
            if zh {
                "原生膝上"
            } else {
                "Native knee-up"
            }
        }
        "full_body" => {
            if zh {
                "原生全身"
            } else {
                "Native full body"
            }
        }
        "seven_eighths" => {
            if zh {
                "原生七分/踝上可见范围"
            } else {
                "Native seven-eighths/above-ankle framing"
            }
        }
        _ => return Err("未知原生景别不能编译。".into()),
    };
    let orientation = match card["facts"]["orientation"].as_str().unwrap_or("") {
        "front" => {
            if zh {
                "正面"
            } else {
                "front"
            }
        }
        "front_three_quarter" => {
            if zh {
                "前侧斜向"
            } else {
                "front three-quarter"
            }
        }
        "side" => {
            if zh {
                "侧面"
            } else {
                "side"
            }
        }
        "back_three_quarter" => {
            if zh {
                "背侧斜向"
            } else {
                "back three-quarter"
            }
        }
        "back" => {
            if zh {
                "背面"
            } else {
                "back"
            }
        }
        _ => return Err("未知朝向不能编译。".into()),
    };
    let labels_zh = [
        "可见范围",
        "躯干与重心",
        "四肢与接触",
        "头部与视线",
        "表情",
        "头发动态",
        "必要条件",
        "遮挡风险",
    ];
    let labels_en = [
        "Visible extent",
        "Torso and balance",
        "Limbs and contacts",
        "Head and gaze",
        "Expression",
        "Hair dynamics",
        "Physical requirements",
        "Occlusion risks",
    ];
    let labels = if zh { labels_zh } else { labels_en };
    let mut lines = vec![format!(
        "{} | {} | {framing}; {orientation}.",
        string(card, "id")?,
        card["title"][language].as_str().unwrap_or("")
    )];
    for (index, field) in TEXT_FIELDS.iter().enumerate() {
        lines.push(format!(
            "{}: {}",
            labels[index],
            card["facts"][*field][language].as_str().unwrap_or("")
        ));
    }
    lines.push(if zh {
        "保持本卡可见的身体、手势、头部、视线、表情和发丝关系为同一动作；不拼接、不镜像、不补造不可见肢体。遮挡风险须结合当前商品与机位判断。".into()
    } else {
        "Keep this card's visible body, hands, head, gaze, expression, and hair relationships as one action; do not splice, mirror, or invent unseen limbs. Assess occlusion risks against the current product and shot.".into()
    });
    Ok(lines.join("\n"))
}

pub fn source_images(root: &Path, card: &Value) -> Result<Vec<PathBuf>, String> {
    let mut images = Vec::new();
    for id in strings(card, "source_asset_references", 20)? {
        if !valid_id(id) || !id.starts_with("SRC-") {
            return Err("来源图片 ID 无效。".into());
        }
        let base = Path::new("resources/source-assets").join(id);
        let manifest = read_json(&safe_path(root, &base.join("manifest.json"))?)?;
        if manifest["source_asset_id"] != id {
            return Err(format!("来源 {id} 的清单身份不符。"));
        }
        let relative = string(&manifest, "relative_path")?;
        let relative = Path::new(relative);
        if !relative.starts_with(&base) {
            return Err(format!("来源 {id} 图片必须位于其资源目录内。"));
        }
        let image = safe_path(root, relative)?;
        if !image.is_file() {
            return Err(format!("来源 {id} 缺少图片。"));
        }
        let extension = image
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !["jpg", "jpeg", "png", "webp"].contains(&extension.as_str()) {
            return Err(format!("来源 {id} 的图片格式不受支持。"));
        }
        images.push(
            image
                .canonicalize()
                .map_err(|e| format!("无法解析来源图片：{e}"))?,
        );
    }
    Ok(images)
}

fn validate_references(root: &Path, card: &Value) -> Result<(), String> {
    // References must exist, but missing images may be recorded on needs_information cards.
    for source in strings(card, "source_asset_references", 20)? {
        let path = safe_path(
            root,
            &Path::new("resources/source-assets")
                .join(source)
                .join("manifest.json"),
        )?;
        if !path.is_file() {
            return Err(format!("找不到来源清单 {source}。"));
        }
    }
    if card["resource_type"] == "action_set" {
        for member in strings(card, "members", MAX_RESOURCES)? {
            let member_card = read(root, member)?;
            if member_card["resource_type"] != "action_card" {
                return Err(format!("{member} 不是动作卡。"));
            }
        }
    }
    Ok(())
}

fn latest_legacy(root: &Path, id: &str) -> Result<Option<Value>, String> {
    let folder = card_folder(root, id)?;
    if !folder.is_dir() {
        return Ok(None);
    }
    let mut versions = Vec::new();
    for entry in fs::read_dir(&folder).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some(version) = semver(&name) {
            let manifest = safe_path(root, &folder.join(&name).join("manifest.json"))?;
            if manifest.is_file() {
                versions.push((version, name));
            }
        }
    }
    versions.sort();
    versions
        .last()
        .map(|(_, version)| read_legacy_reference(root, &format!("{id}@{version}")))
        .transpose()
}
fn read_legacy_reference(root: &Path, reference: &str) -> Result<Value, String> {
    let (id, version) = reference
        .split_once('@')
        .ok_or("旧资源引用必须为 ID@版本。")?;
    if semver(version).is_none() {
        return Err("旧资源版本号无效。".into());
    }
    let path = card_folder(root, id)?.join(version).join("manifest.json");
    let legacy = read_json(&safe_path(root, &path)?)?;
    let field = match resource_directory(id)? {
        "action-cards" => "action_card_id",
        "action-sets" => "action_set_id",
        _ => "fit_id",
    };
    if legacy[field] != id || legacy["version"] != version {
        return Err(format!("旧引用 {reference} 与清单身份不一致。"));
    }
    Ok(legacy)
}
fn project_legacy(id: &str, legacy: &Value) -> Result<Value, String> {
    let kind = string(legacy, "resource_type")?;
    let mut card = json!({
        "schema_version": 2, "resource_type": kind, "id": id, "revision": 0,
        "title": legacy.get("title").or_else(|| legacy.get("display_name")).cloned()
            .unwrap_or_else(|| json!({"zh-CN": id, "en-US": id})),
        "origin_reference": format!("{id}@{}", string(legacy, "version")?),
        "origin_content_hash": hash(legacy),
        "source_asset_references": legacy.get("source_asset_references").or_else(|| legacy.get("source_assets")).cloned().unwrap_or(json!([])),
        "readiness": "ready", "unknowns": [],
        "update_summary": "由明确旧引用投影当前维护入口；旧版本文件保持不变。"
    });
    match kind {
        "action_card" => {
            let mut facts = Map::new();
            let framing = legacy["native_framing"]
                .as_str()
                .filter(|v| FRAMINGS.contains(v))
                .unwrap_or("unknown");
            let orientation = legacy["orientation"]
                .as_str()
                .filter(|v| ORIENTATIONS.contains(v))
                .unwrap_or("unknown");
            facts.insert("native_framing".into(), json!(framing));
            facts.insert("orientation".into(), json!(orientation));
            for field in TEXT_FIELDS {
                facts.insert((*field).into(), json!({"zh-CN": "未知；待依据本卡原文及参考图整理。", "en-US": "Unknown; requires review of this card and its reference image."}));
            }
            card["facts"] = Value::Object(facts);
            card["flags"] = Value::Object(
                FLAG_FIELDS
                    .iter()
                    .map(|field| ((*field).into(), Value::Null))
                    .collect(),
            );
            card["readiness"] = json!("needs_update");
            card["unknowns"] = json!(["结构化动作事实尚未迁移；旧长描述只供更新任务读取。"]);
        }
        "action_set" => {
            let members = strings(legacy, "member_action_cards", MAX_RESOURCES)?
                .iter()
                .map(|reference| reference.split('@').next().unwrap_or("").to_string())
                .collect::<Vec<_>>();
            card["members"] = json!(members);
            card["strategy"] = json!("base_rotation");
        }
        "fit_card" => {
            card["fit"] = legacy.clone();
        }
        _ => return Err("不支持此旧资源类型。".into()),
    }
    validate(&card)?;
    Ok(card)
}

fn resource_directory(id: &str) -> Result<&'static str, String> {
    if !valid_id(id) {
        return Err("资源 ID 仅允许大写字母、数字和短横线，不得包含版本或路径。".into());
    }
    if id.starts_with("ACT-") {
        Ok("action-cards")
    } else if id.starts_with("ASET-") {
        Ok("action-sets")
    } else if id.starts_with("FIT-") {
        Ok("fit-cards")
    } else {
        Err("资源 ID 必须使用 ACT-、ASET- 或 FIT- 前缀。".into())
    }
}
fn valid_id(id: &str) -> bool {
    (3..=100).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
}
fn semver(value: &str) -> Option<(u64, u64, u64)> {
    let parts = value.split('.').collect::<Vec<_>>();
    if parts.len() != 3
        || parts.iter().any(|p| {
            p.is_empty()
                || (p.len() > 1 && p.starts_with('0'))
                || !p.bytes().all(|b| b.is_ascii_digit())
        })
    {
        return None;
    }
    Some((
        parts[0].parse().ok()?,
        parts[1].parse().ok()?,
        parts[2].parse().ok()?,
    ))
}
fn valid_hash(value: &str) -> bool {
    value
        .strip_prefix("sha256:")
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn card_folder(root: &Path, id: &str) -> Result<PathBuf, String> {
    let folder = safe_path(
        root,
        &Path::new("resources")
            .join(resource_directory(id)?)
            .join(id),
    )?;
    for file in ["current.json", "undo.json", "current.transaction.json"] {
        safe_path(root, &folder.join(file))?;
    }
    Ok(folder)
}

/// Check every existing ancestor too, so junctions/symlinks cannot escape the repo.
fn safe_path(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let root = root
        .canonicalize()
        .map_err(|e| format!("资源仓库路径无效：{e}"))?;
    let joined = if relative.is_absolute() {
        if !relative.starts_with(&root) {
            return Err("资源路径越出仓库。".into());
        }
        relative.to_path_buf()
    } else {
        if relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err("资源路径含非法片段。".into());
        }
        root.join(relative)
    };
    let mut ancestor = joined.as_path();
    while !ancestor.exists() {
        ancestor = ancestor.parent().ok_or("资源路径无有效父目录。")?;
    }
    let resolved = ancestor.canonicalize().map_err(|e| e.to_string())?;
    if !resolved.starts_with(&root) {
        return Err("资源路径通过链接越出仓库。".into());
    }
    Ok(joined)
}
fn read_json(path: &Path) -> Result<Value, String> {
    let metadata = fs::metadata(path).map_err(|e| format!("无法读取 {}：{e}", path.display()))?;
    if !metadata.is_file() || metadata.len() > MAX_JSON_BYTES {
        return Err(format!(
            "{} 不是受支持的 JSON 文件或超过大小上限。",
            path.display()
        ));
    }
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("{} JSON 无效：{e}", path.display()))
}
fn string<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
    value[field]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("{field} 必须为非空字符串。"))
}
fn strings<'a>(value: &'a Value, field: &str, limit: usize) -> Result<Vec<&'a str>, String> {
    let values = value[field]
        .as_array()
        .ok_or_else(|| format!("{field} 必须是字符串数组。"))?;
    if values.len() > limit {
        return Err(format!("{field} 项目过多。"));
    }
    values
        .iter()
        .map(|v| {
            v.as_str()
                .filter(|s| !s.trim().is_empty() && s.len() <= 4_000)
                .ok_or_else(|| format!("{field} 包含无效字符串。"))
        })
        .collect()
}
fn unique(values: &[&str], field: &str) -> Result<(), String> {
    if values.iter().collect::<HashSet<_>>().len() != values.len() {
        return Err(format!("{field} 不允许重复成员。"));
    }
    Ok(())
}
fn bilingual(value: &Value, field: &str, limit: usize) -> Result<(), String> {
    let object = value
        .as_object()
        .ok_or_else(|| format!("{field} 必须为双语对象。"))?;
    exact_keys(object, &["zh-CN", "en-US"], field)?;
    for language in ["zh-CN", "en-US"] {
        text_value(
            &value[language],
            &format!("{field}.{language}"),
            limit,
            false,
        )?;
    }
    Ok(())
}
fn text_value(value: &Value, field: &str, limit: usize, empty: bool) -> Result<(), String> {
    let text = value
        .as_str()
        .ok_or_else(|| format!("{field} 必须是字符串。"))?;
    if (!empty && text.trim().is_empty()) || text.chars().count() > limit || text.contains('\0') {
        return Err(format!("{field} 为空、过长或含无效字符。"));
    }
    Ok(())
}
fn exact_keys(object: &Map<String, Value>, fields: &[&str], name: &str) -> Result<(), String> {
    if object.len() != fields.len() || fields.iter().any(|field| !object.contains_key(*field)) {
        return Err(format!("{name} 必须且只能包含：{}。", fields.join(", ")));
    }
    Ok(())
}
fn ensure_absent(value: &Value, fields: &[&str]) -> Result<(), String> {
    for field in fields {
        if value.get(*field).is_some() {
            return Err(format!("此资源类型不允许字段 {field}。"));
        }
    }
    Ok(())
}
fn is_unknown(value: &str) -> bool {
    let value = value.trim().to_lowercase();
    value.is_empty()
        || value == "未知"
        || (value.starts_with("未知；") || value.starts_with("未知，待"))
        || value == "unknown"
        || value.starts_with("unknown;")
}
fn card_lock(folder: &Path) -> Result<Arc<Mutex<()>>, String> {
    let mut locks = CARD_LOCKS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .map_err(|_| "资源锁目录已中断。".to_string())?;
    locks.retain(|_, value| value.strong_count() > 0);
    if let Some(lock) = locks.get(folder).and_then(Weak::upgrade) {
        return Ok(lock);
    }
    let lock = Arc::new(Mutex::new(()));
    locks.insert(folder.to_path_buf(), Arc::downgrade(&lock));
    Ok(lock)
}

fn read_undo(folder: &Path) -> Result<Option<Value>, String> {
    let path = folder.join("undo.json");
    if path.exists() {
        read_json(&path).map(Some)
    } else {
        Ok(None)
    }
}
fn atomic_json(path: &Path, value: &Value) -> Result<(), String> {
    let parent = path.parent().ok_or("无法定位写入目录。")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let temporary = parent.join(format!(
        ".{}.{}-{nonce}.tmp",
        path.file_name().unwrap().to_string_lossy(),
        std::process::id()
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|e| e.to_string())?;
        let mut bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        if bytes.len() as u64 > MAX_JSON_BYTES {
            return Err("资源内容超过大小上限。".into());
        }
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        // rename replaces a file atomically on supported Windows and Unix filesystems.
        fs::rename(&temporary, path).map_err(|e| format!("无法原子更新 {}：{e}", path.display()))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}
fn restore_optional(path: &Path, value: Option<&Value>) -> Result<(), String> {
    if let Some(value) = value {
        atomic_json(path, value)
    } else if path.exists() {
        fs::remove_file(path).map_err(|e| e.to_string())
    } else {
        Ok(())
    }
}
fn commit(folder: &Path, next: &Value, next_undo: Option<&Value>) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let target = folder.join("current.json");
    let backup = folder.join("undo.json");
    let journal_path = folder.join("current.transaction.json");
    let before = if target.exists() {
        Some(read_json(&target)?)
    } else {
        None
    };
    let before_undo = read_undo(folder)?;
    let journal = json!({"schema_version":1, "before":before, "before_undo":before_undo, "next_hash":hash(next)});
    atomic_json(&journal_path, &journal)?;
    let result = restore_optional(&backup, next_undo).and_then(|_| atomic_json(&target, next));
    if let Err(error) = result {
        if let Err(restore_error) = restore_optional(&backup, before_undo.as_ref()) {
            return Err(format!(
                "{error}；原卡保持可用，但撤销备份恢复待下次写入处理：{restore_error}"
            ));
        }
        let _ = fs::remove_file(&journal_path);
        return Err(error);
    }
    // A leftover journal is recognized as committed by next_hash, never replayed over new content.
    let _ = fs::remove_file(&journal_path);
    Ok(())
}
fn recover_transaction(folder: &Path) -> Result<(), String> {
    let journal_path = folder.join("current.transaction.json");
    if !journal_path.exists() {
        return Ok(());
    }
    let journal = read_json(&journal_path)?;
    let target = folder.join("current.json");
    let current = if target.exists() {
        Some(read_json(&target)?)
    } else {
        None
    };
    if current
        .as_ref()
        .is_some_and(|v| journal["next_hash"] == hash(v))
    {
        fs::remove_file(journal_path).map_err(|e| e.to_string())?;
        return Ok(());
    }
    let before = journal.get("before").filter(|v| !v.is_null());
    if current.as_ref().map(hash) != before.map(hash) {
        return Err(
            "resource_conflict: 未完成更新期间卡片被外部修改，已保留当前文件与恢复记录。".into(),
        );
    }
    restore_optional(
        &folder.join("undo.json"),
        journal.get("before_undo").filter(|v| !v.is_null()),
    )?;
    fs::remove_file(journal_path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    struct TestRoot(PathBuf);
    impl TestRoot {
        fn new() -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir()
                .join(format!("yuancipu-current-{}-{nonce}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TestRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn card() -> Value {
        let mut facts = Map::new();
        facts.insert("native_framing".into(), json!("half_body"));
        facts.insert("orientation".into(), json!("front"));
        for field in TEXT_FIELDS {
            facts.insert((*field).into(), json!({"zh-CN":"可见上身关系保持；下肢未知且不补造。", "en-US":"Preserve the visible upper-body relation; unseen legs remain unknown."}));
        }
        json!({"schema_version":2,"resource_type":"action_card","id":"ACT-TEST-001","revision":0,
            "title":{"zh-CN":"测试动作","en-US":"Test action"}, "origin_reference":null,
            "source_asset_references":[],"readiness":"ready","unknowns":["下肢未知"],"update_summary":"",
            "facts":facts,"flags":FLAG_FIELDS.iter().map(|f| ((*f).to_string(), Value::Bool(false))).collect::<Map<_,_>>()})
    }
    fn archive_current(root: &Path, value: &Value) -> Value {
        let id = value["id"].as_str().unwrap();
        let impact = usage(root, id).unwrap();
        set_archived(
            root,
            id,
            true,
            value["revision"].as_u64().unwrap(),
            value["content_hash"].as_str().unwrap(),
            impact["usage_hash"].as_str(),
        )
        .unwrap()
    }
    fn restore_current(root: &Path, value: &Value) -> Value {
        set_archived(
            root,
            value["id"].as_str().unwrap(),
            false,
            value["revision"].as_u64().unwrap(),
            value["content_hash"].as_str().unwrap(),
            None,
        )
        .unwrap()
    }
    #[test]
    fn archive_filters_active_list_but_preserves_read_and_allows_explicit_restore() {
        let root = TestRoot::new();
        let original = save(&root.0, card(), 0, "").unwrap();
        let id = original["id"].as_str().unwrap();
        let source = root.0.join("resources/source-assets/source-sentinel.bin");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, b"preserved source bytes").unwrap();
        let archived = archive_current(&root.0, &original);
        assert_eq!(archived["archived"], true);
        assert_eq!(archived["revision"], 2);
        assert_ne!(archived["content_hash"], original["content_hash"]);
        assert_eq!(archived["undo_available"], false);
        assert!(list(&root.0).unwrap().as_array().unwrap().is_empty());
        let all = list_all(&root.0).unwrap();
        assert_eq!(all.as_array().unwrap().len(), 1);
        assert_eq!(all[0]["id"], id);
        assert_eq!(all[0]["archived"], true);
        assert_eq!(read(&root.0, id).unwrap()["facts"], original["facts"]);
        assert!(render_action(&archived, "zh-CN").is_err());
        let repeated = set_archived(
            &root.0,
            id,
            true,
            2,
            archived["content_hash"].as_str().unwrap(),
            None,
        )
        .unwrap();
        assert_eq!(repeated["revision"], 2);
        assert_eq!(repeated["content_hash"], archived["content_hash"]);
        let restored = restore_current(&root.0, &archived);
        assert_ne!(restored["archived"], true);
        assert_eq!(restored["revision"], 3);
        assert_eq!(restored["facts"], original["facts"]);
        assert_eq!(restored["undo_available"], false);
        assert_eq!(list(&root.0).unwrap().as_array().unwrap().len(), 1);
        assert_eq!(list_all(&root.0).unwrap().as_array().unwrap().len(), 1);
        assert!(render_action(&restored, "en-US").is_ok());
        assert_eq!(fs::read(source).unwrap(), b"preserved source bytes");
    }
    #[test]
    fn ordinary_save_and_undo_cannot_delete_restore_or_resurrect_archived_cards() {
        let root = TestRoot::new();
        let original = save(&root.0, card(), 0, "").unwrap();
        let id = original["id"].as_str().unwrap();
        let folder = card_folder(&root.0, id).unwrap();
        let original_bytes = fs::read(folder.join("current.json")).unwrap();
        let mut forged = original.clone();
        forged["archived"] = json!(true);
        assert!(save(
            &root.0,
            forged,
            1,
            original["content_hash"].as_str().unwrap()
        )
        .is_err());
        assert_eq!(
            fs::read(folder.join("current.json")).unwrap(),
            original_bytes
        );
        let archived = archive_current(&root.0, &original);
        let archived_bytes = fs::read(folder.join("current.json")).unwrap();
        let undo_bytes = fs::read(folder.join("undo.json")).unwrap();
        let mut forged = archived.clone();
        forged["archived"] = json!(false);
        assert!(save(
            &root.0,
            forged,
            2,
            archived["content_hash"].as_str().unwrap()
        )
        .is_err());
        assert!(undo(&root.0, id, 2, archived["content_hash"].as_str().unwrap()).is_err());
        assert_eq!(
            fs::read(folder.join("current.json")).unwrap(),
            archived_bytes
        );
        assert_eq!(fs::read(folder.join("undo.json")).unwrap(), undo_bytes);
        let restored = restore_current(&root.0, &archived);
        let restored_bytes = fs::read(folder.join("current.json")).unwrap();
        assert!(undo(&root.0, id, 3, restored["content_hash"].as_str().unwrap()).is_err());
        assert_eq!(
            fs::read(folder.join("current.json")).unwrap(),
            restored_bytes
        );
        assert_ne!(read(&root.0, id).unwrap()["archived"], true);
    }
    #[test]
    fn archive_and_restore_reject_stale_revisions_and_hashes_without_writing() {
        let root = TestRoot::new();
        let first = save(&root.0, card(), 0, "").unwrap();
        let id = first["id"].as_str().unwrap();
        let mut changed = first.clone();
        changed["update_summary"] = json!("new content revision");
        let second = save(&root.0, changed, 1, first["content_hash"].as_str().unwrap()).unwrap();
        let impact = usage(&root.0, id).unwrap();
        let folder = card_folder(&root.0, id).unwrap();
        let current_bytes = fs::read(folder.join("current.json")).unwrap();
        let undo_bytes = fs::read(folder.join("undo.json")).unwrap();
        for (revision, digest) in [
            (1, first["content_hash"].as_str().unwrap()),
            (2, first["content_hash"].as_str().unwrap()),
            (1, second["content_hash"].as_str().unwrap()),
        ] {
            assert!(set_archived(
                &root.0,
                id,
                true,
                revision,
                digest,
                impact["usage_hash"].as_str(),
            )
            .unwrap_err()
            .starts_with("resource_conflict:"));
            assert_eq!(
                fs::read(folder.join("current.json")).unwrap(),
                current_bytes
            );
            assert_eq!(fs::read(folder.join("undo.json")).unwrap(), undo_bytes);
        }
        assert!(set_archived(
            &root.0,
            id,
            true,
            2,
            second["content_hash"].as_str().unwrap(),
            None,
        )
        .unwrap_err()
        .starts_with("resource_conflict:"));
        let archived = archive_current(&root.0, &second);
        let archived_bytes = fs::read(folder.join("current.json")).unwrap();
        for (revision, digest) in [
            (2, second["content_hash"].as_str().unwrap()),
            (3, second["content_hash"].as_str().unwrap()),
        ] {
            assert!(set_archived(&root.0, id, false, revision, digest, None,)
                .unwrap_err()
                .starts_with("resource_conflict:"));
            assert_eq!(
                fs::read(folder.join("current.json")).unwrap(),
                archived_bytes
            );
        }
        assert_eq!(restore_current(&root.0, &archived)["revision"], 4);
    }
    #[test]
    fn usage_tracks_direct_and_set_references_and_rejects_changed_confirmation() {
        let root = TestRoot::new();
        let action = save(&root.0, card(), 0, "").unwrap();
        let id = action["id"].as_str().unwrap();
        let mut other = card();
        other["id"] = json!("ACT-TEST-002");
        save(&root.0, other, 0, "").unwrap();
        let set = json!({"schema_version":2,"resource_type":"action_set","id":"ASET-TEST-001","revision":0,
            "title":{"zh-CN":"动作集","en-US":"Action set"},"origin_reference":null,
            "source_asset_references":[],"readiness":"ready","unknowns":[],"update_summary":"",
            "members":[id],"strategy":"base_rotation"});
        save(&root.0, set, 0, "").unwrap();
        let mut direct = json!({"id":"CMP-DIRECT","name":"Direct and set","action_card_ids":[id],
            "action_set_ids":["ASET-TEST-001"],"fit_card_id":""});
        let indirect = json!({"id":"CMP-INDIRECT","name":"Through set","action_card_ids":[],
            "action_set_ids":["ASET-TEST-001"],"fit_card_id":""});
        let mut unrelated = json!({"id":"CMP-UNRELATED","name":"Other card","action_card_ids":["ACT-TEST-002"],
            "action_set_ids":[],"fit_card_id":""});
        for recipe in [&direct, &indirect, &unrelated] {
            atomic_json(
                &root.0.join(format!(
                    "compositions/{}.json",
                    recipe["id"].as_str().unwrap()
                )),
                recipe,
            )
            .unwrap();
        }
        atomic_json(
            &root.0.join("registry.json"),
            &json!({"compositions":[
                {"id":"CMP-DIRECT","path":"compositions/CMP-DIRECT.json"},
                {"id":"CMP-INDIRECT","path":"compositions/CMP-INDIRECT.json"},
                {"id":"CMP-UNRELATED","path":"compositions/CMP-UNRELATED.json"}
            ]}),
        )
        .unwrap();
        let impact = usage(&root.0, id).unwrap();
        let recipe_ids = impact["compositions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|recipe| recipe["id"].as_str().unwrap())
            .collect::<BTreeSet<_>>();
        assert_eq!(recipe_ids, BTreeSet::from(["CMP-DIRECT", "CMP-INDIRECT"]));
        assert_eq!(impact["compositions"].as_array().unwrap().len(), 2);
        assert_eq!(impact["action_sets"].as_array().unwrap().len(), 1);
        assert_eq!(impact["action_sets"][0]["id"], "ASET-TEST-001");
        let set_impact = usage(&root.0, "ASET-TEST-001").unwrap();
        assert_eq!(set_impact["compositions"].as_array().unwrap().len(), 2);
        unrelated["name"] = json!("Unrelated edit does not affect this card");
        atomic_json(&root.0.join("compositions/CMP-UNRELATED.json"), &unrelated).unwrap();
        assert_eq!(
            usage(&root.0, id).unwrap()["usage_hash"],
            impact["usage_hash"]
        );
        direct["name"] = json!("Changed referenced recipe after confirmation");
        atomic_json(&root.0.join("compositions/CMP-DIRECT.json"), &direct).unwrap();
        assert_ne!(
            usage(&root.0, id).unwrap()["usage_hash"],
            impact["usage_hash"]
        );
        let folder = card_folder(&root.0, id).unwrap();
        let before = fs::read(folder.join("current.json")).unwrap();
        let registry_before = fs::read(root.0.join("registry.json")).unwrap();
        assert!(set_archived(
            &root.0,
            id,
            true,
            1,
            action["content_hash"].as_str().unwrap(),
            impact["usage_hash"].as_str(),
        )
        .unwrap_err()
        .contains("引用已变化"));
        assert_eq!(fs::read(folder.join("current.json")).unwrap(), before);
        assert_eq!(
            fs::read(root.0.join("registry.json")).unwrap(),
            registry_before
        );
        assert_eq!(archive_current(&root.0, &action)["archived"], true);
        assert_eq!(
            read_json(&root.0.join("compositions/CMP-DIRECT.json")).unwrap(),
            direct
        );
        assert_eq!(
            read_json(&root.0.join("compositions/CMP-INDIRECT.json")).unwrap(),
            indirect
        );
    }
    #[test]
    fn source_review_rejects_ready_and_manual_confirmation_removes_only_system_notice() {
        let root = TestRoot::new();
        let mut pending = card();
        pending["source_review_required"] = json!(true);
        assert!(validate(&pending).unwrap_err().contains("参考图"));
        assert!(save(&root.0, pending.clone(), 0, "").is_err());
        assert!(!card_folder(&root.0, "ACT-TEST-001")
            .unwrap()
            .join("current.json")
            .exists());
        pending["readiness"] = json!("needs_information");
        pending["unknowns"] = json!([
            crate::resource_create::SOURCE_REVIEW_NOTICE,
            "背面未知",
            "用户补充的事实仍待确认"
        ]);
        let pending = save(&root.0, pending, 0, "").unwrap();
        assert!(render_action(&pending, "zh-CN").is_err());
        let folder = card_folder(&root.0, "ACT-TEST-001").unwrap();
        let before = fs::read(folder.join("current.json")).unwrap();
        let mut ready = pending.clone();
        ready["readiness"] = json!("ready");
        assert!(save(
            &root.0,
            ready.clone(),
            1,
            pending["content_hash"].as_str().unwrap()
        )
        .is_err());
        assert_eq!(fs::read(folder.join("current.json")).unwrap(), before);
        let mut missing_flag = ready.clone();
        missing_flag
            .as_object_mut()
            .unwrap()
            .remove("source_review_required");
        assert!(save(
            &root.0,
            missing_flag,
            1,
            pending["content_hash"].as_str().unwrap()
        )
        .unwrap_err()
        .contains("复核标记"));
        let mut changed_source = pending.clone();
        changed_source["source_asset_references"] = json!(["SRC-OTHER-001"]);
        assert!(save(
            &root.0,
            changed_source,
            1,
            pending["content_hash"].as_str().unwrap()
        )
        .unwrap_err()
        .contains("入口"));
        assert_eq!(fs::read(folder.join("current.json")).unwrap(), before);
        ready["source_review_required"] = json!(false);
        let reviewed = save(&root.0, ready, 1, pending["content_hash"].as_str().unwrap()).unwrap();
        assert_eq!(reviewed["readiness"], "ready");
        assert_eq!(reviewed["source_review_required"], false);
        assert_eq!(
            reviewed["unknowns"],
            json!(["背面未知", "用户补充的事实仍待确认"])
        );
        assert!(render_action(&reviewed, "en-US").is_ok());
        let mut ordinary_edit = reviewed.clone();
        ordinary_edit["unknowns"]
            .as_array_mut()
            .unwrap()
            .push(json!(crate::resource_create::SOURCE_REVIEW_NOTICE));
        let saved = save(
            &root.0,
            ordinary_edit.clone(),
            2,
            reviewed["content_hash"].as_str().unwrap(),
        )
        .unwrap();
        assert_eq!(saved["unknowns"], ordinary_edit["unknowns"]);
    }

    #[test]
    fn saves_atomically_rejects_stale_updates_and_undo_is_single_use() {
        let root = TestRoot::new();
        let first = save(&root.0, card(), 0, "").unwrap();
        let mut candidate = first.clone();
        candidate["facts"]["head_gaze"]["zh-CN"] = json!("头相对躯干轻微转向一侧，视线朝镜头。");
        let second = save(
            &root.0,
            candidate.clone(),
            1,
            first["content_hash"].as_str().unwrap(),
        )
        .unwrap();
        assert_eq!(second["revision"], 2);
        assert_eq!(second["undo_available"], true);
        assert!(save(
            &root.0,
            candidate,
            1,
            first["content_hash"].as_str().unwrap()
        )
        .unwrap_err()
        .starts_with("resource_conflict:"));
        assert!(undo(
            &root.0,
            "ACT-TEST-001",
            1,
            first["content_hash"].as_str().unwrap()
        )
        .is_err());
        let restored = undo(
            &root.0,
            "ACT-TEST-001",
            2,
            second["content_hash"].as_str().unwrap(),
        )
        .unwrap();
        assert_eq!(restored["facts"], first["facts"]);
        assert_eq!(restored["revision"], 3);
        assert_eq!(restored["undo_available"], false);
        assert!(undo(
            &root.0,
            "ACT-TEST-001",
            3,
            restored["content_hash"].as_str().unwrap()
        )
        .is_err());
    }
    #[test]
    fn invalid_result_never_replaces_current_or_undo() {
        let root = TestRoot::new();
        let first = save(&root.0, card(), 0, "").unwrap();
        let target = card_folder(&root.0, "ACT-TEST-001")
            .unwrap()
            .join("current.json");
        let before = fs::read(&target).unwrap();
        let mut bad = first.clone();
        bad["body"] = json!({"zh-CN":"旧长描述", "en-US":"legacy prose"});
        assert!(save(&root.0, bad, 1, first["content_hash"].as_str().unwrap()).is_err());
        assert_eq!(fs::read(&target).unwrap(), before);
        assert_eq!(
            read(&root.0, "ACT-TEST-001").unwrap()["undo_available"],
            false
        );
    }
    #[test]
    fn legacy_is_not_fake_structured_and_first_migration_can_be_undone() {
        let root = TestRoot::new();
        let dir = card_folder(&root.0, "ACT-TEST-001").unwrap().join("1.0.0");
        let legacy = json!({"schema_version":1,"resource_type":"action_card","action_card_id":"ACT-TEST-001","version":"1.0.0",
            "native_framing":"adaptive","orientation":"front","source_asset_references":[],"body":{"zh-CN":"保留旧长描述","en-US":"Preserved legacy prose"}});
        atomic_json(&dir.join("manifest.json"), &legacy).unwrap();
        let old_bytes = fs::read(dir.join("manifest.json")).unwrap();
        let old = read(&root.0, "ACT-TEST-001").unwrap();
        assert_eq!(old["readiness"], "needs_update");
        assert_eq!(old["facts"]["native_framing"], "unknown");
        assert_eq!(old["flags"]["locomotion"], Value::Null);
        assert!(render_action(&old, "zh-CN").is_err());
        let mut migrated = card();
        migrated["origin_reference"] = old["origin_reference"].clone();
        migrated["origin_content_hash"] = old["origin_content_hash"].clone();
        let saved = save(&root.0, migrated, 0, old["content_hash"].as_str().unwrap()).unwrap();
        let restored = undo(
            &root.0,
            "ACT-TEST-001",
            1,
            saved["content_hash"].as_str().unwrap(),
        )
        .unwrap();
        assert_eq!(restored["readiness"], "needs_update");
        assert_eq!(restored["revision"], 2);
        assert_eq!(restored["legacy_input"], legacy);
        assert_eq!(fs::read(dir.join("manifest.json")).unwrap(), old_bytes);
    }
    #[test]
    fn legacy_prose_changes_invalidate_the_optimistic_hash() {
        let root = TestRoot::new();
        let path = card_folder(&root.0, "ACT-TEST-001")
            .unwrap()
            .join("1.0.0/manifest.json");
        let mut legacy = json!({"resource_type":"action_card","action_card_id":"ACT-TEST-001","version":"1.0.0","body":{"zh-CN":"旧","en-US":"old"}});
        atomic_json(&path, &legacy).unwrap();
        let old = read(&root.0, "ACT-TEST-001").unwrap();
        legacy["body"]["zh-CN"] = json!("修改");
        atomic_json(&path, &legacy).unwrap();
        let changed = read(&root.0, "ACT-TEST-001").unwrap();
        assert_ne!(old["content_hash"], changed["content_hash"]);
        assert!(save(
            &root.0,
            old.clone(),
            0,
            old["content_hash"].as_str().unwrap()
        )
        .unwrap_err()
        .starts_with("resource_conflict:"));
    }
    #[test]
    fn fields_are_the_only_rendering_source_and_unknown_flags_are_not_false() {
        let mut value = card();
        value["legacy_input"] = json!({"body":{"zh-CN":"不应编译的旧长描述"}});
        let output = render_action(&value, "zh-CN").unwrap();
        assert!(!output.contains("不应编译"));
        assert!(output.contains("下肢未知"));
        assert!(render_action(&value, "en-US")
            .unwrap()
            .contains("unseen legs remain unknown"));
        value["flags"]["locomotion"] = Value::Null;
        assert!(validate(&value).is_err());
        value["readiness"] = json!("needs_information");
        assert!(validate(&value).is_ok());
        value["facts"]["physical_requirements"]["zh-CN"] = json!("户外优先");
        assert!(validate(&value).is_err());
    }
    #[test]
    fn crash_before_current_commit_recovers_previous_undo_without_touching_card() {
        let root = TestRoot::new();
        let first = save(&root.0, card(), 0, "").unwrap();
        let folder = card_folder(&root.0, "ACT-TEST-001").unwrap();
        atomic_json(&folder.join("current.transaction.json"),&json!({"schema_version":1,"before":strip_derived(first.clone()),"before_undo":null,"next_hash":"sha256:uncommitted"})).unwrap();
        atomic_json(
            &folder.join("undo.json"),
            &json!({"target_revision":2,"target_hash":"sha256:uncommitted","previous":first}),
        )
        .unwrap();
        recover_transaction(&folder).unwrap();
        assert!(!folder.join("undo.json").exists());
        assert_eq!(read(&root.0, "ACT-TEST-001").unwrap()["revision"], 1);
    }
    #[test]
    fn rejects_unsafe_ids_and_escaping_source_images() {
        let root = TestRoot::new();
        assert!(read(&root.0, "../ACT-TEST-001").is_err());
        assert!(read(&root.0, "ACT-TEST-001@1.0.0").is_err());
        let mut value = card();
        value["source_asset_references"] = json!(["SRC-TEST-001"]);
        atomic_json(
            &root
                .0
                .join("resources/source-assets/SRC-TEST-001/manifest.json"),
            &json!({"source_asset_id":"SRC-TEST-001","relative_path":"../outside.png"}),
        )
        .unwrap();
        assert!(source_images(&root.0, &value).is_err());
    }
    #[test]
    fn damaged_optional_undo_does_not_hide_current_content() {
        let root = TestRoot::new();
        let saved = save(&root.0, card(), 0, "").unwrap();
        let folder = card_folder(&root.0, "ACT-TEST-001").unwrap();
        fs::write(folder.join("undo.json"), b"{bad JSON").unwrap();
        let current = read(&root.0, "ACT-TEST-001").unwrap();
        assert_eq!(current["content_hash"], saved["content_hash"]);
        assert_eq!(current["undo_available"], false);
        assert!(render_action(&current, "zh-CN").is_ok());
    }
    #[test]
    fn concurrent_writers_cannot_apply_the_same_input_twice() {
        let root = TestRoot::new();
        let original = save(&root.0, card(), 0, "").unwrap();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let handles = (0..2)
            .map(|number| {
                let path = root.0.clone();
                let mut candidate = original.clone();
                candidate["update_summary"] = json!(format!("writer {number}"));
                let expected = original["content_hash"].as_str().unwrap().to_string();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    save(&path, candidate, 1, &expected)
                })
            })
            .collect::<Vec<_>>();
        let results = handles
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|r| r
                    .as_ref()
                    .is_err_and(|e| e.starts_with("resource_conflict:")))
                .count(),
            1
        );
        assert_eq!(read(&root.0, "ACT-TEST-001").unwrap()["revision"], 2);
    }
    #[test]
    fn failed_commit_restores_undo_and_preserves_effective_current_bytes() {
        let root = TestRoot::new();
        let first = save(&root.0, card(), 0, "").unwrap();
        let mut changed = first.clone();
        changed["update_summary"] = json!("Second valid revision");
        let second = save(&root.0, changed, 1, first["content_hash"].as_str().unwrap()).unwrap();
        let folder = card_folder(&root.0, "ACT-TEST-001").unwrap();
        let current_bytes = fs::read(folder.join("current.json")).unwrap();
        let undo_bytes = fs::read(folder.join("undo.json")).unwrap();
        let too_large = json!({"payload": "x".repeat(MAX_JSON_BYTES as usize + 1)});
        let replacement_undo = json!({"target_revision": 3, "target_hash": hash(&too_large), "previous": strip_derived(second)});
        assert!(commit(&folder, &too_large, Some(&replacement_undo)).is_err());
        assert_eq!(
            fs::read(folder.join("current.json")).unwrap(),
            current_bytes
        );
        assert_eq!(fs::read(folder.join("undo.json")).unwrap(), undo_bytes);
        assert!(!folder.join("current.transaction.json").exists());
    }
    #[test]
    fn shared_commit_lock_excludes_independent_writers_and_releases_on_drop() {
        let root = TestRoot::new();
        let guard = lock_repository(&root.0).unwrap();
        let lock_path = root
            .0
            .join(".fr-meta-prompt/yuancipu/current-resources.lock");
        let handle = std::thread::spawn(move || {
            let contender = OpenOptions::new()
                .read(true)
                .write(true)
                .open(lock_path)
                .unwrap();
            matches!(contender.try_lock(), Err(std::fs::TryLockError::WouldBlock))
        });
        assert!(handle.join().unwrap());
        drop(guard);
        assert!(lock_repository(&root.0).is_ok());
    }
    #[test]
    fn maintenance_basis_accepts_explicit_independent_standard_and_legacy_record() {
        let mut value = card();
        let digest = format!("sha256:{}", "a".repeat(64));
        value["maintenance_basis"] = json!({"standard_id":"FR-RESOURCE-CARD","revision":1,"resource_format":2,"specification_hash":digest,"schema_hash":digest,"content_hash":digest});
        validate(&value).unwrap();
        value["maintenance_basis"]["revision"] = json!(0);
        assert!(validate(&value).is_err());
        value["maintenance_basis"] = json!({"prompt_id":"MP-ECOM-TOPS-001","version":"8.0.0","resource_format":2,"specification_hash":digest,"manifest_hash":digest});
        validate(&value).unwrap();
        value["maintenance_basis"]["standard_id"] = json!("FR-RESOURCE-CARD");
        assert!(validate(&value).is_err());
    }
    fn complete_card() -> Value {
        let mut c = card();
        c["schema_version"] = json!(3);
        c["completion_notes"] = json!({"zh-CN":"试验记录：根据躯干侧移固定右腿承重。", "en-US":"PROVENANCE_ONLY: infer right support from the torso shift."});
        c["facts"].as_object_mut().unwrap().remove("native_framing");
        c["facts"].as_object_mut().unwrap().remove("visible_extent");
        for field in COMPLETE_TEXT_FIELDS {
            c["facts"][*field] = json!({"zh-CN":"右腿承重，左膝轻弯、左前掌接地；肩胯错位，右臂放松。", "en-US":"Weight on the right leg, left knee soft and forefoot grounded; offset shoulders and relaxed right arm."});
        }
        c
    }
    #[test]
    fn complete_pose_renders_fixed_body_but_never_maintenance_provenance() {
        let c = complete_card();
        validate(&c).unwrap();
        let en = render_action(&c, "en-US").unwrap();
        assert!(en.contains("Fixed lower body"));
        assert!(!en.contains("PROVENANCE_ONLY"));
        assert!(!en.contains("Native half body"));
        assert!(!en.contains("unseen limbs"));
        let mut wrong = c.clone();
        wrong["facts"]["native_framing"] = json!("half_body");
        assert!(validate(&wrong).is_err());
        for field in ["lower_body", "pose_summary", "body_tension"] {
            let mut incomplete = c.clone();
            incomplete["facts"][field] = json!({"zh-CN":"未知", "en-US":"Unknown"});
            assert!(validate(&incomplete).is_err(), "{field}");
        }
    }
    #[test]
    fn complete_pose_upgrade_is_reversible_without_reinterpreting_legacy_card() {
        let root = TestRoot::new();
        let old = save(&root.0, card(), 0, "").unwrap();
        let saved = save(&root.0, complete_card(), 1, old["content_hash"].as_str().unwrap()).unwrap();
        assert_eq!(saved["schema_version"], 3);
        let restored = undo(&root.0, "ACT-TEST-001", 2, saved["content_hash"].as_str().unwrap()).unwrap();
        assert_eq!(restored["schema_version"], 2);
        assert_eq!(restored["facts"], old["facts"]);
        assert_eq!(restored["revision"], 3);
    }

}
