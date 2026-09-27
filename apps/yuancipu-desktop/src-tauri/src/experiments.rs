//! Local experiments never register a Prompt or delete an imported original.
//! All mutators, including shared write_experiment, require the repository lock.
use crate::{
    composition, error::CommandError, repository::validate_repository_path, resource_current,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{ImageFormat, ImageReader};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, OpenOptions},
    io::{Cursor, Read, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

const ROOT: &str = ".fr-meta-prompt/yuancipu/experiments";
const MAX_DOCUMENT: u64 = 64 * 1024 * 1024;
const MAX_TEXT: usize = 2 * 1024 * 1024;
const MAX_IMAGE: u64 = 100 * 1024 * 1024;
const MAX_PIXELS: u64 = 100_000_000;
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub(crate) fn timestamp() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_default()
}
pub(crate) fn unique(prefix: &str) -> String {
    format!(
        "{prefix}-{}-{}-{}",
        OffsetDateTime::now_utc().unix_timestamp_nanos(),
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    )
}
pub(crate) fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}
pub(crate) fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field].as_str().unwrap_or("")
}
pub(crate) fn identifier(value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 150
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("标识无效，不能使用路径或特殊字符。".into());
    }
    Ok(())
}
fn no_link(path: &Path) -> Result<(), String> {
    let meta =
        fs::symlink_metadata(path).map_err(|e| format!("无法读取路径 {}：{e}", path.display()))?;
    if meta.file_type().is_symlink() {
        return Err("不允许符号链接或目录联接。".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err("不允许重解析点或目录联接。".into());
        }
    }
    Ok(())
}
fn check_ancestors(path: &Path) -> Result<(), String> {
    for part in path.ancestors() {
        match fs::symlink_metadata(part) {
            Ok(_) => no_link(part)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("无法检查路径 {}：{e}", part.display())),
        }
    }
    Ok(())
}
pub(crate) fn root_path(path: &Path) -> Result<PathBuf, String> {
    check_ancestors(path)?;
    let summary = validate_repository_path(path)?;
    Ok(PathBuf::from(summary.path))
}
pub(crate) fn checked_path(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let path = Path::new(relative);
    if relative.is_empty()
        || relative.contains('\\')
        || path.is_absolute()
        || path
            .components()
            .any(|v| !matches!(v, Component::Normal(_)))
    {
        return Err("路径必须是仓库内规范相对路径。".into());
    }
    let mut result = root.to_path_buf();
    for part in path.components() {
        result.push(part);
        check_ancestors(&result)?;
    }
    if !result.starts_with(root) {
        return Err("路径越出仓库。".into());
    }
    Ok(result)
}
pub(crate) fn directory(root: &Path, id: &str) -> Result<PathBuf, String> {
    identifier(id)?;
    if !id.starts_with("EXP-") {
        return Err("试验标识须以 EXP- 开头。".into());
    }
    checked_path(root, &format!("{ROOT}/{id}"))
}
pub(crate) fn read_json(path: &Path) -> Result<Value, String> {
    no_link(path)?;
    if !fs::metadata(path).map_err(|e| e.to_string())?.is_file() {
        return Err("记录不是普通文件。".into());
    }
    let file = fs::File::open(path).map_err(|e| format!("无法读取 {}：{e}", path.display()))?;
    if file.metadata().map_err(|e| e.to_string())?.len() > MAX_DOCUMENT {
        return Err("本机记录超过大小上限。".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_DOCUMENT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_DOCUMENT {
        return Err("本机记录超过大小上限。".into());
    }
    serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))
        .map_err(|e| format!("记录 JSON 无效：{e}"))
}
/// A previous complete record remains recoverable across Windows replace crashes.
pub(crate) fn atomic_json(path: &Path, value: &Value) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_DOCUMENT {
        return Err("记录超过 64 MiB，请拆分试验。".into());
    }
    let parent = path.parent().ok_or("保存目录无效。")?;
    check_ancestors(path)?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    no_link(parent)?;
    let tmp = parent.join(unique(".write"));
    let backup = path.with_extension("previous.json");
    check_ancestors(&backup)?;
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        if path.exists() {
            no_link(path)?;
            if backup.exists() {
                no_link(&backup)?;
                fs::remove_file(&backup).map_err(|e| e.to_string())?;
            }
            fs::rename(path, &backup).map_err(|e| e.to_string())?;
        }
        if let Err(e) = fs::rename(&tmp, path) {
            if !path.exists() && backup.exists() {
                let _ = fs::rename(&backup, path);
            }
            return Err(e.to_string());
        }
        // The last complete record is intentionally retained for crash recovery.
        Ok(())
    })();
    if tmp.exists() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
pub(crate) fn read_experiment(root: &Path, id: &str) -> Result<Value, String> {
    let dir = directory(root, id)?;
    let file = dir.join("experiment.json");
    let value = if file.exists() {
        read_json(&file)?
    } else {
        read_json(&file.with_extension("previous.json"))
            .map_err(|_| "试验不存在或恢复记录不可读。".to_string())?
    };
    if text(&value, "id") != id {
        return Err("试验身份与路径不一致。".into());
    }
    validate_experiment(root, &value)?;
    Ok(value)
}
/// Initialize a copied experiment without bypassing validation. The caller holds
/// the repository lock; an assets directory may already exist, never a record.
pub(crate) fn initialize_experiment(root: &Path, value: &Value) -> Result<Value, String> {
    validate_experiment(root, value)?;
    if value["revision"] != 1 {
        return Err("新试验必须从修订号 1 开始。".into());
    }
    let file = directory(root, text(value, "id"))?.join("experiment.json");
    check_ancestors(&file)?;
    let backup = file.with_extension("previous.json");
    check_ancestors(&backup)?;
    if file.exists() || backup.exists() {
        return Err("conflict：试验记录已存在，不能覆盖已有试验。".into());
    }
    atomic_json(&file, value)?;
    Ok(value.clone())
}
pub(crate) fn list_experiments(root: &Path) -> Result<Vec<Value>, String> {
    let folder = checked_path(root, ROOT)?;
    if !folder.exists() {
        return Ok(vec![]);
    }
    let mut result = Vec::new();
    for entry in fs::read_dir(folder).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        no_link(&entry.path())?;
        if entry.file_type().map_err(|e| e.to_string())?.is_dir()
            && entry.file_name().to_string_lossy().starts_with("EXP-")
        {
            result.push(read_experiment(root, &entry.file_name().to_string_lossy())?);
        }
    }
    result.sort_by(|a, b| text(b, "updatedAt").cmp(text(a, "updatedAt")));
    Ok(result)
}
fn array<'a>(value: &'a Value, field: &str) -> Result<&'a Vec<Value>, String> {
    value[field]
        .as_array()
        .ok_or_else(|| format!("记录缺少数组 {field}。"))
}
fn bounded(value: &str, limit: usize, label: &str, empty: bool) -> Result<(), String> {
    if value.len() > limit || (!empty && value.trim().is_empty()) {
        Err(format!("{label}为空或超过允许长度。"))
    } else {
        Ok(())
    }
}
pub(crate) fn current_revision(value: &Value) -> Result<&Value, String> {
    array(value, "revisions")?
        .iter()
        .find(|v| v["id"] == value["currentRevisionId"])
        .ok_or("当前内部修订缺失。".into())
}
fn validate_draft(value: &Value) -> Result<(), String> {
    for lang in ["zh-CN", "en-US"] {
        bounded(text(value, lang), MAX_TEXT, "双语试稿", false)?;
    }
    Ok(())
}
pub(crate) fn validate_iteration(value: &Value) -> Result<(), String> {
    bounded(text(value, "reason"), 20_000, "迭代原因", true)?;
    for key in ["actualChanges", "confirmedImprovements", "remainingIssues"] {
        let values = array(value, key)?;
        if values.len() > 100 {
            return Err("迭代记录最多每类 100 条。".into());
        }
        for v in values {
            bounded(
                v.as_str().ok_or("迭代记录必须是文字。")?,
                10_000,
                "迭代记录",
                false,
            )?;
        }
    }
    Ok(())
}
fn validate_experiment(root: &Path, value: &Value) -> Result<(), String> {
    if value["schemaVersion"] != 1
        || value["revision"].as_u64().is_none()
        || !matches!(text(value, "status"), "active" | "ended" | "retained")
    {
        return Err("试验状态或格式无效。".into());
    }
    directory(root, text(value, "id"))?;
    identifier(text(value, "promptId"))?;
    bounded(text(value, "title"), 300, "试验名称", false)?;
    let revisions = array(value, "revisions")?;
    if revisions.is_empty() {
        return Err("试验须保留至少一个内部修订。".into());
    }
    let mut revision_ids = HashSet::new();
    for revision in revisions {
        identifier(text(revision, "id"))?;
        if !revision_ids.insert(text(revision, "id")) {
            return Err("内部修订 ID 重复。".into());
        }
        validate_draft(&revision["draft"])?;
        if revision["resourceBound"] == true
            && (!revision["ruleSources"].is_object() || revision["resourceSnapshot"].is_null())
        {
            return Err("资源型修订缺少规则源或资源快照。".into());
        }
    }
    current_revision(value)?;
    validate_iteration(&value["iterationRecord"])?;
    if !value["rating"].is_null()
        && !matches!(text(value, "rating"), "C" | "B" | "A" | "S" | "SS" | "SSS")
    {
        return Err("整轮评级无效。".into());
    }
    bounded(text(value, "feedback"), 40_000, "整轮反馈", true)?;
    let mut groups = HashSet::new();
    let mut batches = HashSet::new();
    let mut image_ids = HashSet::new();
    for group in array(value, "referenceGroups")? {
        identifier(text(group, "id"))?;
        if !groups.insert(text(group, "id")) {
            return Err("参考组 ID 重复。".into());
        }
        validate_images(root, value, group, &mut image_ids)?;
    }
    if !value["activeReferenceGroupId"].is_null()
        && !groups.contains(text(value, "activeReferenceGroupId"))
    {
        return Err("当前参考组不存在。".into());
    }
    for batch in array(value, "batches")? {
        identifier(text(batch, "id"))?;
        if !batches.insert(text(batch, "id"))
            || !revision_ids.contains(text(batch, "revisionId"))
            || (!batch["referenceGroupId"].is_null()
                && !groups.contains(text(batch, "referenceGroupId")))
        {
            return Err("结果批次 ID、原稿或参考组关联无效。".into());
        }
        validate_images(root, value, batch, &mut image_ids)?;
    }
    for message in array(value, "messages")? {
        if !matches!(text(message, "role"), "user" | "assistant") {
            return Err("对话角色无效。".into());
        }
        bounded(text(message, "content"), MAX_TEXT, "对话内容", false)?;
    }
    if !matches!(
        text(&value["archive"], "status"),
        "none" | "pending" | "complete"
    ) {
        return Err("保留状态无效。".into());
    }
    Ok(())
}
fn validate_images<'a>(
    root: &Path,
    experiment: &Value,
    container: &'a Value,
    ids: &mut HashSet<&'a str>,
) -> Result<(), String> {
    let prefix = format!("{ROOT}/{}/assets/", text(experiment, "id"));
    for image in array(container, "images")? {
        identifier(text(image, "id"))?;
        if !ids.insert(text(image, "id")) {
            return Err("图片 ID 重复。".into());
        }
        let relative = text(image, "path");
        if !relative.starts_with(&prefix) {
            return Err("图片不属于该试验 assets。".into());
        }
        checked_path(root, relative)?;
        if image["width"].as_u64().unwrap_or(0) == 0
            || image["height"].as_u64().unwrap_or(0) == 0
            || !text(image, "sha256").starts_with("sha256:")
        {
            return Err("图片尺寸或摘要缺失。".into());
        }
    }
    Ok(())
}
fn immutable_changes(old: &Value, next: &Value) -> Result<(), String> {
    for key in [
        "id",
        "promptId",
        "baseVersion",
        "createdAt",
        "schemaVersion",
    ] {
        if old[key] != next[key] {
            return Err(format!("不能改变试验身份：{key}。"));
        }
    }
    let before = array(old, "revisions")?;
    let after = array(next, "revisions")?;
    if after.len() < before.len() || before.iter().zip(after).any(|(a, b)| a != b) {
        return Err("历史内部修订不可改写或删除。".into());
    }
    for key in ["messages", "assessmentHistory", "confirmedDirections"] {
        if let Some(before) = old[key].as_array() {
            let after = next[key]
                .as_array()
                .ok_or("不能清除已有讨论或人工评分历史。")?;
            if after.len() < before.len() || before.iter().zip(after).any(|(a, b)| a != b) {
                return Err("历史讨论、确认方向与人工评分不可改写或删除。".into());
            }
        }
    }
    for group in array(old, "referenceGroups")? {
        let next_group = array(next, "referenceGroups")?
            .iter()
            .find(|v| v["id"] == group["id"])
            .ok_or("不能删除已有参考组。")?;
        if array(old, "batches")?
            .iter()
            .any(|v| v["referenceGroupId"] == group["id"])
            && group != next_group
        {
            return Err("已用于测试的参考组不可修改，请复制为新参考组。".into());
        }
    }
    for batch in array(old, "batches")? {
        let next_batch = array(next, "batches")?
            .iter()
            .find(|v| v["id"] == batch["id"])
            .ok_or("不能删除已有测试批次。")?;
        for key in ["revisionId", "referenceGroupId", "createdAt"] {
            if batch[key] != next_batch[key] {
                return Err("旧批次执行稿和参考绑定不可改写，请移动图片到正确批次。".into());
            }
        }
    }
    // Reordering and moving result images is allowed, but the imported bytes and
    // their identity can never be replaced or removed through a metadata write.
    let next_images = ["referenceGroups", "batches"]
        .into_iter()
        .flat_map(|key| next[key].as_array().into_iter().flatten())
        .flat_map(|container| container["images"].as_array().into_iter().flatten())
        .map(|image| (text(image, "id"), image))
        .collect::<BTreeMap<_, _>>();
    for image in ["referenceGroups", "batches"]
        .into_iter()
        .flat_map(|key| old[key].as_array().into_iter().flatten())
        .flat_map(|container| container["images"].as_array().into_iter().flatten())
    {
        let saved = next_images
            .get(text(image, "id"))
            .ok_or("不能删除已导入图片。")?;
        for field in ["path", "originalName", "sha256", "width", "height"] {
            if image[field] != saved[field] {
                return Err("不能替换已导入图片或修改原始名称。".into());
            }
        }
    }
    if text(&old["archive"], "status") == "pending" {
        let mut a = old.clone();
        let mut b = next.clone();
        for key in ["archive", "revision", "updatedAt", "status"] {
            a.as_object_mut().unwrap().remove(key);
            b.as_object_mut().unwrap().remove(key);
        }
        if a != b {
            return Err("整轮保留处理中，试验内容已冻结；请重试原保留任务。".into());
        }
    }
    Ok(())
}
/// The caller holds resource_current::lock_repository. Never acquires another lock.
pub(crate) fn write_experiment(
    root: &Path,
    value: &Value,
    expected_revision: u64,
) -> Result<Value, String> {
    let old = read_experiment(root, text(value, "id"))?;
    if old["revision"].as_u64() != Some(expected_revision)
        || value["revision"].as_u64() != Some(expected_revision)
    {
        return Err("conflict：试验已被其他操作更新，请重新读取；当前输入已保留。".into());
    }
    immutable_changes(&old, value)?;
    let mut next = value.clone();
    next["revision"] = json!(expected_revision.checked_add(1).ok_or("修订号耗尽。")?);
    next["updatedAt"] = json!(timestamp());
    validate_experiment(root, &next)?;
    atomic_json(
        &directory(root, text(&next, "id"))?.join("experiment.json"),
        &next,
    )?;
    Ok(next)
}
pub(crate) fn ensure_editable(value: &Value) -> Result<(), String> {
    if text(&value["archive"], "status") != "none" || text(value, "status") == "retained" {
        Err("已保留或正在保留的试验不可继续修改，请从成果创建新试验。".into())
    } else {
        Ok(())
    }
}
pub(crate) fn append_revision(
    value: &mut Value,
    preview: &Value,
    reason: &str,
) -> Result<String, String> {
    validate_draft(&preview["draft"])?;
    let id = unique("REV");
    let revision = json!({"id":id,"createdAt":timestamp(),"draft":preview["draft"],"resourceBound":preview["resourceBound"].as_bool().unwrap_or(false),"ruleSources":preview["ruleSources"],"resourceFingerprint":preview["resourceFingerprint"],"resourceRecipe":preview["resourceRecipe"],"resourceSnapshot":preview["resourceSnapshot"],"reason":reason});
    value["revisions"]
        .as_array_mut()
        .ok_or("内部修订列表缺失。")?
        .push(revision);
    value["currentRevisionId"] = json!(id);
    value["pendingCandidateId"] = Value::Null;
    Ok(id)
}
pub(crate) fn input_fingerprint(value: &Value) -> Result<String, String> {
    let context = json!({"current":current_revision(value)?,"references":value["referenceGroups"],"batches":value["batches"],"activeReferenceGroupId":value["activeReferenceGroupId"],"rating":value["rating"],"feedback":value["feedback"],"iterationRecord":value["iterationRecord"],"status":value["status"]});
    Ok(digest(
        &serde_json::to_vec(&context).map_err(|e| e.to_string())?,
    ))
}
pub(crate) fn error(message: String) -> CommandError {
    CommandError::new(
        if message.contains("conflict") {
            "experiment_conflict"
        } else {
            "experiment_failed"
        },
        message,
        true,
    )
}

#[tauri::command]
pub async fn experiment_command(
    repository_path: String,
    action: String,
    payload: Value,
) -> Result<Value, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = root_path(Path::new(&repository_path))?;
        dispatch(&root, &action, &payload)
    })
    .await
    .map_err(|e| error(format!("试验后台任务异常：{e}")))?
    .map_err(error)
}
pub(crate) fn dispatch(root: &Path, action: &str, payload: &Value) -> Result<Value, String> {
    if action == "expand_sources" {
        return expand_sources(payload);
    }
    let _lock = resource_current::lock_repository(root)?;
    match action {
        "list" => return Ok(json!({"experiments":list_experiments(root)?})),
        "read" => return read_experiment(root, text(payload, "id")),
        "list_roles" => return list_roles(root, text(payload, "promptId")),
        "save_role" => return save_role(root, text(payload, "promptId"), text(payload, "label")),
        "create" => return create(root, payload),
        _ => {}
    }
    let mut value = read_experiment(root, text(payload, "id"))?;
    let expected = payload["expectedRevision"]
        .as_u64()
        .ok_or("缺少 expectedRevision。")?;
    if value["revision"].as_u64() != Some(expected) {
        return Err("conflict：试验版本已变化，请刷新后继续。".into());
    }
    ensure_editable(&value)?;
    match action {
        "save" => {
            let old = current_revision(&value)?;
            let preview = if old["resourceBound"] == true {
                if payload["ruleSources"].is_null() {
                    return Err("资源型试稿只能编辑双语规则源。".into());
                }
                composition::experiment_preview(
                    root,
                    text(&value, "promptId"),
                    text(&value, "baseVersion"),
                    Some(&payload["ruleSources"]),
                )?
            } else {
                validate_draft(&payload["draft"])?;
                json!({"draft":payload["draft"],"resourceBound":false})
            };
            if let Some(title) = payload["title"].as_str() {
                bounded(title, 300, "试验名称", false)?;
                value["title"] = json!(title.trim());
            }
            if !payload["iterationRecord"].is_null() {
                validate_iteration(&payload["iterationRecord"])?;
                value["iterationRecord"] = payload["iterationRecord"].clone();
            }
            let reason = payload["reason"].as_str().unwrap_or("手动修改试稿");
            bounded(reason, 20_000, "修改原因", true)?;
            if current_revision(&value)?["draft"] != preview["draft"]
                || current_revision(&value)?["ruleSources"] != preview["ruleSources"]
                || current_revision(&value)?["resourceFingerprint"]
                    != preview["resourceFingerprint"]
            {
                append_revision(&mut value, &preview, reason)?;
            }
        }
        "restore_revision" => {
            let old = array(&value, "revisions")?
                .iter()
                .find(|v| v["id"] == payload["revisionId"])
                .cloned()
                .ok_or("恢复的修订不存在。")?;
            let preview = if old["resourceBound"] == true {
                composition::experiment_preview(
                    root,
                    text(&value, "promptId"),
                    text(&value, "baseVersion"),
                    Some(&old["ruleSources"]),
                )?
            } else {
                old
            };
            append_revision(&mut value, &preview, "恢复旧修订；资源型规则按当前资源重编")?;
        }
        "set_status" => {
            let status = text(payload, "status");
            if !matches!(status, "active" | "ended") {
                return Err("只能结束或重新打开试验。".into());
            }
            value["status"] = json!(status);
        }
        "rate" => {
            value["rating"] = payload["rating"].clone();
            value["feedback"] = json!(text(payload, "feedback"));
            if !payload["iterationRecord"].is_null() {
                validate_iteration(&payload["iterationRecord"])?;
                value["iterationRecord"] = payload["iterationRecord"].clone();
            }
            let event = json!({"id":unique("ASSESS"),"createdAt":timestamp(),"rating":value["rating"],"feedback":value["feedback"],"iterationRecord":value["iterationRecord"],"reviewer":"human"});
            if !value["assessmentHistory"].is_array() {
                value["assessmentHistory"] = json!([]);
            }
            value["assessmentHistory"]
                .as_array_mut()
                .unwrap()
                .push(event);
        }
        "new_reference_group" => {
            let id = unique("REF");
            let title = payload["title"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("新参考组");
            bounded(title, 300, "参考组名称", false)?;
            let mut images = json!([]);
            if let Some(source) = payload["cloneFromId"].as_str().filter(|s| !s.is_empty()) {
                images = array(&value, "referenceGroups")?
                    .iter()
                    .find(|v| text(v, "id") == source)
                    .ok_or("要复制的参考组不存在。")?["images"]
                    .clone();
                for image in images.as_array_mut().unwrap() {
                    image["id"] = json!(unique("IMG"));
                }
            }
            value["referenceGroups"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":id,"title":title,"images":images}));
            value["activeReferenceGroupId"] = json!(id);
        }
        "new_batch" => {
            let revision = payload["revisionId"]
                .as_str()
                .unwrap_or(text(&value, "currentRevisionId"));
            if !array(&value, "revisions")?
                .iter()
                .any(|v| text(v, "id") == revision)
            {
                return Err("批次指定的执行稿不存在。".into());
            }
            let group = payload
                .get("referenceGroupId")
                .cloned()
                .unwrap_or(value["activeReferenceGroupId"].clone());
            if !group.is_null()
                && !array(&value, "referenceGroups")?
                    .iter()
                    .any(|v| v["id"] == group)
            {
                return Err("批次参考组不存在。".into());
            }
            let mut batch = json!({"id":unique("BATCH"),"title":payload["title"].as_str().filter(|s|!s.trim().is_empty()).unwrap_or("测试批次"),"revisionId":revision,"referenceGroupId":group,"createdAt":timestamp(),"images":[]});
            update_batch_fields(&mut batch, payload)?;
            value["batches"].as_array_mut().unwrap().push(batch);
        }
        "update_batch" => {
            if payload.get("revisionId").is_some() || payload.get("referenceGroupId").is_some() {
                return Err("不能更改已有批次的执行稿或参考绑定。".into());
            }
            let batch = value["batches"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|v| v["id"] == payload["batchId"])
                .ok_or("结果批次不存在。")?;
            update_batch_fields(batch, payload)?;
        }
        "import_images" => return import_images(root, value, payload, expected),
        "update_images" => update_images(&mut value, payload)?,
        "move_images" => move_images(&mut value, payload)?,
        _ => return Err(format!("不支持的试验操作：{action}")),
    }
    write_experiment(root, &value, expected)
}
fn create(root: &Path, payload: &Value) -> Result<Value, String> {
    let prompt = text(payload, "promptId");
    identifier(prompt)?;
    let version = text(payload, "baseVersion");
    bounded(version, 80, "基础版本", false)?;
    let preview = composition::experiment_preview(root, prompt, version, None)?;
    let now = timestamp();
    let id = unique("EXP");
    let title = payload["title"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("新试验");
    bounded(title, 300, "试验名称", false)?;
    let mut value = json!({"schemaVersion":1,"id":id,"promptId":prompt,"baseVersion":version,"title":title.trim(),"status":"active","revision":1,"currentRevisionId":"","activeReferenceGroupId":null,"createdAt":now,"updatedAt":now,"revisions":[],"referenceGroups":[],"batches":[],"rating":null,"feedback":"","iterationRecord":{"reason":"","actualChanges":[],"confirmedImprovements":[],"remainingIssues":[]},"assessmentHistory":[],"messages":[],"archive":{"status":"none"},"activeJobId":null,"pendingCandidateId":null});
    append_revision(&mut value, &preview, "从基础版本创建试验")?;
    validate_experiment(root, &value)?;
    let dir = directory(root, &id)?;
    if dir.exists() {
        return Err("试验 ID 已存在。".into());
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    atomic_json(&dir.join("experiment.json"), &value)?;
    Ok(value)
}
fn update_batch_fields(batch: &mut Value, payload: &Value) -> Result<(), String> {
    for key in ["title", "platform", "model", "executedPrompt"] {
        if let Some(v) = payload.get(key) {
            let s = v.as_str().ok_or("批次信息必须为文本。")?;
            bounded(
                s,
                if key == "executedPrompt" {
                    MAX_TEXT
                } else {
                    300
                },
                "批次信息",
                key != "title",
            )?;
            batch[key] = json!(s);
        }
    }
    Ok(())
}
fn container_index(value: &Value, payload: &Value) -> Result<(&'static str, usize), String> {
    let (key, id) = match text(payload, "kind") {
        "reference" => ("referenceGroups", &payload["groupId"]),
        "result" => ("batches", &payload["batchId"]),
        _ => return Err("图片种类无效。".into()),
    };
    let index = array(value, key)?
        .iter()
        .position(|v| v["id"] == *id)
        .ok_or("图片容器不存在。")?;
    if key == "referenceGroups"
        && array(value, "batches")?
            .iter()
            .any(|v| v["referenceGroupId"] == *id)
    {
        return Err("参考组已经用于测试，请复制为新参考组后调整。".into());
    }
    Ok((key, index))
}
fn update_images(value: &mut Value, payload: &Value) -> Result<(), String> {
    let (key, index) = container_index(value, payload)?;
    let old = array(&value[key][index], "images")?.clone();
    let requested = array(payload, "images")?;
    if old.len() != requested.len() {
        return Err("排序必须包含该容器的全部图片，不能删除图片。".into());
    }
    let mut seen = HashSet::new();
    let mut next = Vec::new();
    for entry in requested {
        let id = text(entry, "id");
        if !seen.insert(id) {
            return Err("图片排序含重复 ID。".into());
        }
        let mut image = old
            .iter()
            .find(|v| text(v, "id") == id)
            .cloned()
            .ok_or("排序含未知图片。")?;
        if key == "referenceGroups" {
            if let Some(role) = entry["role"].as_str() {
                identifier(role)?;
                image["role"] = json!(role);
            }
        } else if let Some(shot) = entry.get("shot") {
            bounded(shot.as_str().unwrap_or(""), 100, "镜头标签", true)?;
            image["shot"] = shot.clone();
        }
        next.push(image);
    }
    value[key][index]["images"] = json!(next);
    Ok(())
}
fn move_images(value: &mut Value, payload: &Value) -> Result<(), String> {
    let source = text(payload, "sourceBatchId");
    let target = text(payload, "targetBatchId");
    if source == target {
        return Err("请选择不同目标批次。".into());
    }
    let batches = value["batches"].as_array_mut().unwrap();
    let si = batches
        .iter()
        .position(|v| text(v, "id") == source)
        .ok_or("原批次不存在。")?;
    let ti = batches
        .iter()
        .position(|v| text(v, "id") == target)
        .ok_or("目标批次不存在。")?;
    let ids = array(payload, "imageIds")?;
    let wanted: HashSet<&str> = ids.iter().filter_map(Value::as_str).collect();
    if wanted.is_empty() || wanted.len() != ids.len() {
        return Err("移动图片 ID 为空或重复。".into());
    }
    let moving: Vec<Value> = array(&batches[si], "images")?
        .iter()
        .filter(|v| wanted.contains(text(v, "id")))
        .cloned()
        .collect();
    if moving.len() != wanted.len() {
        return Err("待移动图片不在原批次中。".into());
    }
    batches[si]["images"]
        .as_array_mut()
        .unwrap()
        .retain(|v| !wanted.contains(text(v, "id")));
    batches[ti]["images"].as_array_mut().unwrap().extend(moving);
    Ok(())
}

pub(crate) fn external_file(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("来源路径必须是绝对路径。".into());
    }
    check_ancestors(path)?;
    let full = path.canonicalize().map_err(|e| e.to_string())?;
    no_link(&full)?;
    if !full.is_file() {
        return Err("来源不是普通文件。".into());
    }
    Ok(full)
}
fn expand_sources(payload: &Value) -> Result<Value, String> {
    let paths = array(payload, "paths")?;
    if paths.len() > 256 {
        return Err("一次最多选择 256 个文件或目录；请分批选择。".into());
    }
    let mut sources = Vec::new();
    let mut rejected = Vec::new();
    for path in paths {
        let name = path.as_str().ok_or("来源路径须为文字。")?;
        expand_one(Path::new(name), 0, &mut sources, &mut rejected);
    }
    Ok(json!({"sources":sources,"rejected":rejected}))
}
fn expand_one(path: &Path, depth: usize, sources: &mut Vec<Value>, rejected: &mut Vec<Value>) {
    let outcome = (|| {
        if !path.is_absolute() {
            return Err("来源路径须为绝对路径。".into());
        }
        check_ancestors(path)?;
        if depth > 32 {
            return Err("目录层级超过 32，请单独选择更深目录。".into());
        }
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        if meta.is_dir() {
            let mut entries = fs::read_dir(path)
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            entries.sort_by_key(|e| e.file_name());
            for entry in entries {
                expand_one(&entry.path(), depth + 1, sources, rejected);
            }
            return Ok(());
        }
        let ext = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
            return Err("仅支持 PNG、JPEG、WebP 图片。".into());
        }
        if meta.len() > MAX_IMAGE {
            return Err("单图超过 100 MiB。".into());
        }
        sources.push(json!({"path":path.to_string_lossy(),"name":path.file_name().unwrap_or_default().to_string_lossy(),"bytes":meta.len()}));
        Ok::<(), String>(())
    })();
    if let Err(error) = outcome {
        rejected.push(json!({"name":path.to_string_lossy(),"error":error}));
    }
}
fn image_bytes(source: &Value) -> Result<(String, Vec<u8>), String> {
    if let Some(path) = source["path"].as_str() {
        let full = external_file(Path::new(path))?;
        let bytes = read_image_bytes(&full)?;
        return Ok((
            full.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            bytes,
        ));
    }
    let data = text(source, "dataUrl");
    if data.len() > 140 * 1024 * 1024 {
        return Err("图片传输数据超过上限。".into());
    }
    let (header, encoded) = data.split_once(',').ok_or("图片 dataUrl 无效。")?;
    if !matches!(
        header,
        "data:image/png;base64" | "data:image/jpeg;base64" | "data:image/webp;base64"
    ) {
        return Err("图片 dataUrl 格式不受支持。".into());
    }
    let bytes = STANDARD.decode(encoded).map_err(|_| "图片 Base64 无效。")?;
    if bytes.len() as u64 > MAX_IMAGE {
        return Err("单图超过 100 MiB。".into());
    }
    let name = text(source, "name");
    bounded(name, 1024, "原文件名", false)?;
    Ok((name.into(), bytes))
}
pub(crate) fn read_image_bytes(path: &Path) -> Result<Vec<u8>, String> {
    check_ancestors(path)?;
    if !fs::metadata(path).map_err(|e| e.to_string())?.is_file() {
        return Err("图片不是普通文件。".into());
    }
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > MAX_IMAGE {
        return Err("单图超过 100 MiB。".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_IMAGE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_IMAGE {
        return Err("读取期间图片超过 100 MiB。".into());
    }
    Ok(bytes)
}
fn decode_image(bytes: &[u8]) -> Result<(u32, u32, &'static str), String> {
    let format = image::guess_format(bytes).map_err(|_| "无法识别图片真实格式。")?;
    let ext = match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::WebP => "webp",
        _ => return Err("图片真实格式不受支持。".into()),
    };
    let reader = ImageReader::with_format(Cursor::new(bytes), format);
    let (w, h) = reader
        .into_dimensions()
        .map_err(|e| format!("图片尺寸无效：{e}"))?;
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err("图片超过 1 亿像素或尺寸无效。".into());
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(w);
    limits.max_image_height = Some(h);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    reader
        .decode()
        .map_err(|e| format!("图片无法完整解码：{e}"))?;
    Ok((w, h, ext))
}
fn import_images(
    root: &Path,
    mut value: Value,
    payload: &Value,
    expected: u64,
) -> Result<Value, String> {
    let (key, index) = container_index(&value, payload)?;
    let sources = array(payload, "sources")?;
    if sources.is_empty() || sources.len() > 16 {
        return Err("单批须为 1—16 张图片，请分批导入；本批尚未写入。".into());
    }
    let total = sources
        .iter()
        .filter_map(|s| s["dataUrl"].as_str())
        .try_fold(0usize, |sum, s| {
            let size = s
                .split_once(',')
                .map(|(_, v)| {
                    (v.len() / 4 * 3)
                        .saturating_sub(v.bytes().rev().take_while(|b| *b == b'=').count().min(2))
                })
                .unwrap_or(0);
            sum.checked_add(size)
        })
        .ok_or("图片数据量溢出。")?;
    if total > 100 * 1024 * 1024 {
        return Err("浏览器单批图片原始字节总量超过 100 MiB，请分批。".into());
    }
    let mut accepted = Vec::new();
    let mut rejected = Vec::new();
    let mut created = Vec::new();
    for source in sources {
        let name = source["name"]
            .as_str()
            .or(source["path"].as_str())
            .unwrap_or("未知图片");
        let result = (|| {
            let role = source["role"].as_str().unwrap_or("other");
            let shot = source["shot"].as_str().unwrap_or("");
            if key == "referenceGroups" {
                identifier(role)?;
            } else {
                bounded(shot, 100, "镜头标签", true)?;
            }
            let (original, bytes) = image_bytes(source)?;
            let (w, h, ext) = decode_image(&bytes)?;
            let id = unique("IMG");
            let relative = format!("{ROOT}/{}/assets/{id}.{ext}", text(&value, "id"));
            let target = checked_path(root, &relative)?;
            fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)
                .map_err(|e| e.to_string())?;
            if let Err(e) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
                drop(file);
                let _ = fs::remove_file(&target);
                return Err(e.to_string());
            }
            created.push(target);
            let mut image = json!({"id":id,"path":relative,"originalName":original,"sha256":digest(&bytes),"width":w,"height":h});
            if key == "referenceGroups" {
                image["role"] = json!(role);
            } else {
                image["shot"] = json!(shot);
            }
            value[key][index]["images"]
                .as_array_mut()
                .unwrap()
                .push(image);
            accepted.push(id);
            Ok::<(), String>(())
        })();
        if let Err(error) = result {
            rejected.push(json!({"name":name,"error":error}));
        }
    }
    let saved = if accepted.is_empty() {
        Ok(value)
    } else {
        write_experiment(root, &value, expected)
    };
    match saved {
        Ok(experiment) => {
            Ok(json!({"experiment":experiment,"accepted":accepted,"rejected":rejected}))
        }
        Err(e) => {
            for path in created {
                let _ = fs::remove_file(path);
            }
            Err(e)
        }
    }
}
pub(crate) fn list_roles(root: &Path, prompt: &str) -> Result<Value, String> {
    identifier(prompt)?;
    let mut roles = BTreeMap::<String, String>::new();
    for (id, label) in [
        ("identity", "人物身份"),
        ("product", "商品"),
        ("styling", "造型"),
        ("style", "摄影风格"),
        ("scene", "场景"),
        ("lighting", "光线"),
        ("other", "其他参考"),
    ] {
        roles.insert(id.into(), label.into());
    }
    let local = checked_path(root, ".fr-meta-prompt/yuancipu/experiment-roles.json")?;
    if local.exists() {
        let document = read_json(&local)?;
        for scope in ["*", prompt] {
            if let Some(items) = document[scope].as_array() {
                for role in items {
                    let id = text(role, "id");
                    identifier(id)?;
                    roles.insert(id.into(), text(role, "label").into());
                }
            }
        }
    }
    let registry_path = checked_path(root, "registry.json")?;
    let family_path = if registry_path.exists() {
        let registry = read_json(&registry_path)?;
        registry["prompt_families"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|family| text(family, "prompt_id") == prompt)
            .map(|family| text(family, "path").to_string())
            .unwrap_or_else(|| format!("prompts/{prompt}"))
    } else {
        format!("prompts/{prompt}")
    };
    let management = checked_path(root, &format!("{family_path}/management.json"))?;
    if management.exists() {
        let document = read_json(&management)?;
        if let Some(items) = document["family"]["reference_role_templates"].as_array() {
            for role in items {
                let id = text(role, "id");
                identifier(id)?;
                roles.insert(id.into(), text(role, "display_name").into());
            }
        }
    }
    Ok(
        json!({"roles":roles.into_iter().map(|(id,label)|json!({"id":id,"label":label})).collect::<Vec<_>>()}),
    )
}
fn save_role(root: &Path, prompt: &str, label: &str) -> Result<Value, String> {
    identifier(prompt)?;
    let label = label.trim();
    bounded(label, 160, "职责名称", false)?;
    let existing = list_roles(root, prompt)?;
    if existing["roles"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| text(r, "label") == label)
    {
        return Ok(existing);
    }
    let id = format!("custom-{}", &digest(label.as_bytes())[7..23]);
    let path = checked_path(root, ".fr-meta-prompt/yuancipu/experiment-roles.json")?;
    let mut document = if path.exists() {
        read_json(&path)?
    } else {
        json!({})
    };
    if !document["*"].is_array() {
        document["*"] = json!([]);
    }
    document["*"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":id,"label":label}));
    atomic_json(&path, &document)?;
    list_roles(root, prompt)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) struct Fixture(pub PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    pub(crate) fn fixture() -> Fixture {
        let root = std::env::temp_dir().join(unique("experiment-test"));
        fs::create_dir_all(root.join(".fr-meta-prompt/yuancipu")).unwrap();
        Fixture(root)
    }
    pub(crate) fn seed(root: &Path) -> Value {
        let id = unique("EXP");
        let now = timestamp();
        let mut value = json!({"schemaVersion":1,"id":id,"promptId":"MP-TEST-EXPERIMENT-001","baseVersion":"1.0.0","title":"隔离试验","status":"active","revision":1,"currentRevisionId":"","activeReferenceGroupId":null,"createdAt":now,"updatedAt":now,"revisions":[],"referenceGroups":[],"batches":[],"rating":null,"feedback":"","iterationRecord":{"reason":"","actualChanges":[],"confirmedImprovements":[],"remainingIssues":[]},"messages":[],"archive":{"status":"none"},"activeJobId":null,"pendingCandidateId":null});
        append_revision(&mut value,&json!({"draft":{"zh-CN":"中文基础稿","en-US":"English baseline"},"resourceBound":false}),"开始").unwrap();
        atomic_json(
            &directory(root, &id).unwrap().join("experiment.json"),
            &value,
        )
        .unwrap();
        value
    }
    fn act(root: &Path, v: &Value, action: &str, extra: Value) -> Value {
        let mut payload = extra;
        payload["id"] = v["id"].clone();
        payload["expectedRevision"] = v["revision"].clone();
        dispatch(root, action, &payload).unwrap()
    }
    #[test]
    fn revisions_ratings_and_reopen_are_persistent_and_not_registered() {
        let f = fixture();
        let mut v = seed(&f.0);
        let first = v["currentRevisionId"].clone();
        for i in 0..5 {
            v = act(
                &f.0,
                &v,
                "save",
                json!({"draft":{"zh-CN":format!("中文稿{i}"),"en-US":format!("English {i}")}}),
            );
        }
        assert_eq!(v["revisions"].as_array().unwrap().len(), 6);
        v = act(&f.0, &v, "restore_revision", json!({"revisionId":first}));
        assert_eq!(
            current_revision(&v).unwrap()["draft"]["zh-CN"],
            "中文基础稿"
        );
        v = act(
            &f.0,
            &v,
            "rate",
            json!({"rating":"S","feedback":"整轮多数满意"}),
        );
        v = act(&f.0, &v, "set_status", json!({"status":"ended"}));
        v = act(&f.0, &v, "set_status", json!({"status":"active"}));
        assert_eq!(read_experiment(&f.0, text(&v, "id")).unwrap(), v);
        assert!(!f.0.join("registry.json").exists());
        assert_eq!(v["assessmentHistory"].as_array().unwrap().len(), 1);
    }
    #[test]
    fn old_revisions_stale_writes_and_pending_archive_are_protected() {
        let f = fixture();
        let v = seed(&f.0);
        let mut invalid = v.clone();
        invalid["revisions"][0]["draft"]["zh-CN"] = json!("篡改");
        assert!(write_experiment(&f.0, &invalid, 1)
            .unwrap_err()
            .contains("不可改写"));
        let next = act(&f.0, &v, "rate", json!({"rating":"A"}));
        assert!(write_experiment(&f.0, &v, 1)
            .unwrap_err()
            .contains("conflict"));
        let mut pending = next.clone();
        pending["archive"] = json!({"status":"pending","id":"ARCHIVE-1"});
        let pending = write_experiment(&f.0, &pending, next["revision"].as_u64().unwrap()).unwrap();
        assert!(dispatch(
            &f.0,
            "set_status",
            &json!({"id":pending["id"],"expectedRevision":pending["revision"],"status":"ended"})
        )
        .is_err());
    }
    #[test]
    fn imports_repeated_shots_and_preserves_reference_binding() {
        let f = fixture();
        let mut v = seed(&f.0);
        let source = f.0.join("重复名字.png");
        image::RgbImage::new(3, 2).save(&source).unwrap();
        let original = fs::read(&source).unwrap();
        v = act(&f.0, &v, "new_reference_group", json!({"title":"第一组"}));
        let group = v["activeReferenceGroupId"].clone();
        let out = act(
            &f.0,
            &v,
            "import_images",
            json!({"kind":"reference","groupId":group,"sources":[{"path":source,"role":"product"}]}),
        );
        v = out["experiment"].clone();
        v = act(
            &f.0,
            &v,
            "new_batch",
            json!({"title":"初测","referenceGroupId":group}),
        );
        let batch = v["batches"][0]["id"].clone();
        for count in [3, 4] {
            let sources: Vec<Value> = (0..count)
                .map(|_| json!({"path":source,"shot":"01"}))
                .collect();
            v = act(
                &f.0,
                &v,
                "import_images",
                json!({"kind":"result","batchId":batch,"sources":sources}),
            )["experiment"]
                .clone();
        }
        assert_eq!(v["batches"][0]["images"].as_array().unwrap().len(), 7);
        assert!(dispatch(&f.0,"import_images",&json!({"id":v["id"],"expectedRevision":v["revision"],"kind":"reference","groupId":group,"sources":[{"path":source}]})).is_err());
        v = act(
            &f.0,
            &v,
            "new_reference_group",
            json!({"title":"新商品","cloneFromId":group}),
        );
        assert_ne!(v["activeReferenceGroupId"], group);
        assert_eq!(v["batches"][0]["referenceGroupId"], group);
        assert_eq!(fs::read(source).unwrap(), original);
    }
    #[test]
    fn roles_restart_partial_rejection_limits_and_path_escape() {
        let f = fixture();
        let v = seed(&f.0);
        let prompt = text(&v, "promptId");
        let roles = dispatch(
            &f.0,
            "save_role",
            &json!({"promptId":prompt,"label":"长期场景职责"}),
        )
        .unwrap();
        atomic_json(
            &f.0.join("registry.json"),
            &json!({"prompt_families":[{"prompt_id":prompt,"path":"custom/prompt-family"}]}),
        )
        .unwrap();
        atomic_json(&f.0.join("custom/prompt-family/management.json"),&json!({"family":{"reference_role_templates":[{"id":"legacy-role","display_name":"已有家族职责"}]}})).unwrap();
        let family_roles = dispatch(&f.0, "list_roles", &json!({"promptId":prompt})).unwrap();
        assert!(family_roles["roles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|role| role["id"] == "legacy-role" && role["label"] == "已有家族职责"));
        // Leave the shared-global assertions below independent of family overrides.
        atomic_json(&f.0.join("registry.json"), &json!({"prompt_families":[]})).unwrap();
        assert_eq!(
            roles,
            dispatch(&f.0, "list_roles", &json!({"promptId":prompt})).unwrap()
        );
        assert_eq!(
            roles,
            dispatch(&f.0, "list_roles", &json!({"promptId":"MP-OTHER-001"})).unwrap()
        );
        assert_eq!(
            roles,
            dispatch(
                &f.0,
                "save_role",
                &json!({"promptId":prompt,"label":"长期场景职责"})
            )
            .unwrap()
        );
        assert!(checked_path(&f.0, "../outside").is_err());
        assert!(directory(&f.0, "EXP-../x").is_err());
        let mut value = act(&f.0, &v, "new_batch", json!({"title":"测试"}));
        let batch = value["batches"][0]["id"].clone();
        let mut bytes = Cursor::new(Vec::new());
        image::RgbImage::new(2, 2)
            .write_to(&mut bytes, ImageFormat::Png)
            .unwrap();
        let valid = json!({"name":"a.png","dataUrl":format!("data:image/png;base64,{}",STANDARD.encode(bytes.into_inner()))});
        let out = act(
            &f.0,
            &value,
            "import_images",
            json!({"kind":"result","batchId":batch,"sources":[valid,{"name":"bad.png","dataUrl":"data:image/png;base64,bm90LWltYWdl"}]}),
        );
        assert_eq!(out["accepted"].as_array().unwrap().len(), 1);
        assert_eq!(out["rejected"].as_array().unwrap().len(), 1);
        value = out["experiment"].clone();
        assert!(dispatch(&f.0,"import_images",&json!({"id":value["id"],"expectedRevision":value["revision"],"kind":"result","batchId":batch,"sources":vec![json!({"name":"x"});17]})).is_err());
    }
    #[test]
    fn interrupted_replace_reads_last_complete_record() {
        let f = fixture();
        let v = seed(&f.0);
        let path = directory(&f.0, text(&v, "id"))
            .unwrap()
            .join("experiment.json");
        fs::rename(&path, path.with_extension("previous.json")).unwrap();
        assert_eq!(read_experiment(&f.0, text(&v, "id")).unwrap(), v);
        let mut next = v.clone();
        next["feedback"] = json!("recovered");
        assert_eq!(write_experiment(&f.0, &next, 1).unwrap()["revision"], 2);
    }
    #[test]
    fn old_batch_retries_keep_mapping_and_explicit_move_keeps_asset_identity() {
        let f = fixture();
        let mut value = seed(&f.0);
        let source = f.0.join("same-name.png");
        image::RgbImage::new(3, 2).save(&source).unwrap();
        value = act(
            &f.0,
            &value,
            "new_reference_group",
            json!({"title":"初始商品"}),
        );
        let original_group = value["activeReferenceGroupId"].clone();
        value = act(&f.0, &value, "new_batch", json!({"title":"第一轮"}));
        let original_revision = value["currentRevisionId"].clone();
        let first_batch = value["batches"][0]["id"].clone();
        value = act(
            &f.0,
            &value,
            "save",
            json!({"draft":{"zh-CN":"修改构图后的中文稿","en-US":"Changed composition"}}),
        );
        value = act(
            &f.0,
            &value,
            "new_reference_group",
            json!({"title":"第二组商品"}),
        );
        value = act(&f.0, &value, "new_batch", json!({"title":"第二轮"}));
        let second_batch = value["batches"][1]["id"].clone();
        value = act(&f.0,&value,"import_images",json!({"kind":"result","batchId":first_batch,"sources":[{"path":source,"shot":"01"},{"path":source,"shot":"01"}]}))["experiment"].clone();
        assert_eq!(value["batches"][0]["revisionId"], original_revision);
        assert_eq!(value["batches"][0]["referenceGroupId"], original_group);
        let original = value["batches"][0]["images"][0].clone();
        value = act(
            &f.0,
            &value,
            "move_images",
            json!({"sourceBatchId":first_batch,"targetBatchId":second_batch,"imageIds":[original["id"]]}),
        );
        assert_eq!(value["batches"][0]["images"].as_array().unwrap().len(), 1);
        assert_eq!(value["batches"][1]["images"][0], original);
        let mut invalid = value.clone();
        invalid["batches"][1]["images"][0]["originalName"] = json!("changed.png");
        assert!(write_experiment(&f.0, &invalid, value["revision"].as_u64().unwrap()).is_err());
        let expanded = expand_sources(&json!({"paths":[source]})).unwrap();
        assert_eq!(expanded["sources"].as_array().unwrap().len(), 1);
        assert_eq!(expanded["rejected"].as_array().unwrap().len(), 0);
    }
}
