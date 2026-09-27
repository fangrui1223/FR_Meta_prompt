use crate::{
    error::CommandError, indexer::resolve_registered_path, repository::validate_repository_path,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
    process::{Command, Output},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const MAX_PROMPT_BYTES: usize = 10 * 1024 * 1024;
const MAX_RECOVERY_SNAPSHOTS: usize = 30;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptDraftContent {
    stable_reference: String,
    prompt_id: String,
    version: String,
    content_type: String,
    language: String,
    body: String,
    content_sha256: String,
    manifest_sha256: String,
    bytes: usize,
    utf8_bom: bool,
    trailing_newline: bool,
    line_endings: LineEndingCounts,
    english_synced: bool,
    static_validation_state: Option<String>,
    semantic_review_state: Option<String>,
    saved_at: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineEndingCounts {
    lf: usize,
    crlf: usize,
    cr: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptDraftRecoveryList {
    stable_reference: String,
    recovery_directory: String,
    snapshots: Vec<PromptDraftRecoverySummary>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptDraftRecoverySummary {
    recovery_id: String,
    saved_at: String,
    kind: String,
    bytes: usize,
    body_sha256: String,
    source_content_sha256: String,
    source_manifest_sha256: String,
    matches_repository: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptDraftRecoveryContent {
    recovery_id: String,
    stable_reference: String,
    saved_at: String,
    kind: String,
    body: String,
    body_sha256: String,
    utf8_bom: bool,
    source_content_sha256: String,
    source_manifest_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct PromptDraftRecoveryIndex {
    schema_version: u8,
    stable_reference: String,
    snapshots: Vec<PromptDraftRecoveryEntry>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct PromptDraftRecoveryEntry {
    recovery_id: String,
    saved_at: String,
    kind: String,
    file: String,
    bytes: usize,
    body_sha256: String,
    utf8_bom: bool,
    source_content_sha256: String,
    source_manifest_sha256: String,
}

#[tauri::command]
pub fn read_prompt_draft(
    repository_path: String,
    prompt_id: String,
    version: String,
    language: String,
) -> Result<PromptDraftContent, CommandError> {
    read_prompt_draft_path(Path::new(&repository_path), &prompt_id, &version, &language)
        .map_err(|message| draft_error("prompt_draft_read_failed", message))
}

#[tauri::command]
pub async fn save_prompt_draft(
    repository_path: String,
    prompt_id: String,
    version: String,
    language: String,
    body: String,
    expected_content_sha256: String,
    expected_manifest_sha256: String,
    utf8_bom: bool,
) -> Result<PromptDraftContent, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        save_prompt_draft_path(
            Path::new(&repository_path),
            &prompt_id,
            &version,
            &language,
            &body,
            &expected_content_sha256,
            &expected_manifest_sha256,
            utf8_bom,
        )
    })
    .await
    .map_err(|error| {
        draft_error(
            "prompt_draft_save_failed",
            format!("草稿保存任务异常结束：{error}"),
        )
    })?
    .map_err(prompt_draft_save_error)
}

#[tauri::command]
pub fn list_prompt_draft_recoveries(
    repository_path: String,
    prompt_id: String,
    version: String,
    language: String,
) -> Result<PromptDraftRecoveryList, CommandError> {
    list_prompt_draft_recoveries_path(Path::new(&repository_path), &prompt_id, &version, &language)
        .map_err(|message| draft_error("prompt_draft_recovery_list_failed", message))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn save_prompt_draft_recovery(
    repository_path: String,
    prompt_id: String,
    version: String,
    language: String,
    body: String,
    expected_content_sha256: String,
    expected_manifest_sha256: String,
    utf8_bom: bool,
) -> Result<PromptDraftRecoveryList, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        save_prompt_draft_recovery_path(
            Path::new(&repository_path),
            &prompt_id,
            &version,
            &language,
            &body,
            &expected_content_sha256,
            &expected_manifest_sha256,
            utf8_bom,
        )
    })
    .await
    .map_err(|error| {
        draft_error(
            "prompt_draft_recovery_save_failed",
            format!("自动恢复任务异常结束：{error}"),
        )
    })?
    .map_err(prompt_draft_recovery_error)
}

#[tauri::command]
pub fn read_prompt_draft_recovery(
    repository_path: String,
    prompt_id: String,
    version: String,
    language: String,
    recovery_id: String,
) -> Result<PromptDraftRecoveryContent, CommandError> {
    read_prompt_draft_recovery_path(
        Path::new(&repository_path),
        &prompt_id,
        &version,
        &language,
        &recovery_id,
    )
    .map_err(|message| draft_error("prompt_draft_recovery_read_failed", message))
}

fn read_prompt_draft_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    language: &str,
) -> Result<PromptDraftContent, String> {
    let target = resolve_prompt_draft(repository_path, prompt_id, version, language)?;
    let bytes =
        fs::read(&target.content_path).map_err(|error| format!("无法读取版本草稿正文：{error}"))?;
    if bytes.len() > MAX_PROMPT_BYTES {
        return Err("版本草稿超过 10 MB 安全上限。".into());
    }
    let utf8_bom = bytes.starts_with(&[0xef, 0xbb, 0xbf]);
    let content_bytes = if utf8_bom { &bytes[3..] } else { &bytes };
    let body = std::str::from_utf8(content_bytes)
        .map_err(|error| format!("版本草稿不是有效 UTF-8：{error}"))?
        .to_string();
    let line_endings = count_line_endings(&body);
    let trailing_newline = body.ends_with('\n') || body.ends_with('\r');
    let manifest_sha256 = sha256_file(&target.manifest_path)?;
    let content_sha256 = sha256_bytes(&bytes);
    let english_synced = target
        .manifest
        .get("synced_languages")
        .and_then(Value::as_array)
        .is_some_and(|items| items.iter().any(|item| item.as_str() == Some("en-US")));
    let static_validation_state = target
        .manifest
        .pointer("/static_validation/state")
        .and_then(Value::as_str)
        .map(str::to_string);
    let semantic_review_state = target
        .manifest
        .pointer("/release_readiness/semantic_review")
        .and_then(Value::as_str)
        .map(str::to_string);

    Ok(PromptDraftContent {
        stable_reference: format!("{prompt_id}@{version}#{language}"),
        prompt_id: prompt_id.into(),
        version: version.into(),
        content_type: target.content_type,
        language: language.into(),
        body,
        content_sha256,
        manifest_sha256,
        bytes: bytes.len(),
        utf8_bom,
        trailing_newline,
        line_endings,
        english_synced,
        static_validation_state,
        semantic_review_state,
        saved_at: None,
    })
}

#[allow(clippy::too_many_arguments)]
fn save_prompt_draft_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    language: &str,
    body: &str,
    expected_content_sha256: &str,
    expected_manifest_sha256: &str,
    utf8_bom: bool,
) -> Result<PromptDraftContent, String> {
    let current = read_prompt_draft_path(repository_path, prompt_id, version, language)?;
    validate_save_input(
        body,
        expected_content_sha256,
        expected_manifest_sha256,
        utf8_bom,
        &current,
    )?;
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let script = root
        .join("scripts")
        .join("Set-YuancipuPromptDraftContent.ps1");
    if !script.is_file() {
        return Err("仓库缺少固定保存器 scripts/Set-YuancipuPromptDraftContent.ps1。".into());
    }

    let temp_root = root.join(".fr-meta-prompt/yuancipu/temp/prompt-drafts");
    fs::create_dir_all(&temp_root).map_err(|error| format!("无法创建版本草稿临时目录：{error}"))?;
    let candidate = temp_root.join(format!(
        "{}-{}-{}-{}-{}.md",
        prompt_id,
        version,
        language,
        std::process::id(),
        OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    fs::write(&candidate, encode_candidate(body, utf8_bom))
        .map_err(|error| format!("无法写入 Prompt 草稿候选文件：{error}"))?;

    let output = run_save_script(
        &script,
        &root,
        &candidate,
        prompt_id,
        version,
        language,
        expected_content_sha256,
        expected_manifest_sha256,
    );
    let _ = fs::remove_file(&candidate);
    let output = output?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Err(if stderr.is_empty() { stdout } else { stderr });
    }

    let mut saved = read_prompt_draft_path(&root, prompt_id, version, language)?;
    if saved.body != body || saved.utf8_bom != utf8_bom {
        return Err("保存后回读内容与编辑器候选不一致，已停止继续操作。".into());
    }
    saved.saved_at = Some(
        OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .map_err(|error| format!("无法记录草稿保存时间：{error}"))?,
    );
    Ok(saved)
}

fn list_prompt_draft_recoveries_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    language: &str,
) -> Result<PromptDraftRecoveryList, String> {
    let current = read_prompt_draft_path(repository_path, prompt_id, version, language)?;
    let root = canonical_repository_root(repository_path)?;
    let relative = recovery_relative_directory(prompt_id, version, language)?;
    let directory = root.join(&relative);
    let index = read_recovery_index(&directory, &current.stable_reference)?;
    Ok(recovery_list_from_index(
        &relative,
        &current.content_sha256,
        index,
    ))
}

#[allow(clippy::too_many_arguments)]
fn save_prompt_draft_recovery_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    language: &str,
    body: &str,
    expected_content_sha256: &str,
    expected_manifest_sha256: &str,
    utf8_bom: bool,
) -> Result<PromptDraftRecoveryList, String> {
    let current = read_prompt_draft_path(repository_path, prompt_id, version, language)?;
    validate_recovery_input(
        body,
        expected_content_sha256,
        expected_manifest_sha256,
        utf8_bom,
        &current,
    )?;
    let root = canonical_repository_root(repository_path)?;
    let relative = recovery_relative_directory(prompt_id, version, language)?;
    let directory = root.join(&relative);
    let saved_at = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|error| format!("无法记录自动恢复时间：{error}"))?;
    let index = append_recovery_snapshot(
        &directory,
        &current.stable_reference,
        body,
        utf8_bom,
        &current.content_sha256,
        &current.manifest_sha256,
        &saved_at,
    )?;
    Ok(recovery_list_from_index(
        &relative,
        &current.content_sha256,
        index,
    ))
}

fn read_prompt_draft_recovery_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    language: &str,
    recovery_id: &str,
) -> Result<PromptDraftRecoveryContent, String> {
    if !valid_recovery_id(recovery_id) {
        return Err("恢复点 ID 格式无效。".into());
    }
    let current = read_prompt_draft_path(repository_path, prompt_id, version, language)?;
    let root = canonical_repository_root(repository_path)?;
    let relative = recovery_relative_directory(prompt_id, version, language)?;
    let directory = root.join(relative);
    let index = read_recovery_index(&directory, &current.stable_reference)?;
    let entry = index
        .snapshots
        .iter()
        .find(|candidate| candidate.recovery_id == recovery_id)
        .ok_or_else(|| "恢复点不存在或不属于当前草稿。".to_string())?;
    let file = safe_recovery_file(&directory, &entry.file)?;
    let bytes = fs::read(&file).map_err(|error| format!("无法读取恢复点正文：{error}"))?;
    if bytes.len() != entry.bytes || bytes.len() > MAX_PROMPT_BYTES {
        return Err("恢复点正文大小与索引不一致。".into());
    }
    if sha256_bytes(&bytes) != entry.body_sha256 {
        return Err("恢复点正文指纹与索引不一致。".into());
    }
    let utf8_bom = bytes.starts_with(&[0xef, 0xbb, 0xbf]);
    if utf8_bom != entry.utf8_bom {
        return Err("恢复点 UTF-8 BOM 状态与索引不一致。".into());
    }
    let content_bytes = if utf8_bom { &bytes[3..] } else { &bytes };
    let body = std::str::from_utf8(content_bytes)
        .map_err(|error| format!("恢复点正文不是有效 UTF-8：{error}"))?
        .to_string();
    Ok(PromptDraftRecoveryContent {
        recovery_id: entry.recovery_id.clone(),
        stable_reference: current.stable_reference,
        saved_at: entry.saved_at.clone(),
        kind: entry.kind.clone(),
        body,
        body_sha256: entry.body_sha256.clone(),
        utf8_bom,
        source_content_sha256: entry.source_content_sha256.clone(),
        source_manifest_sha256: entry.source_manifest_sha256.clone(),
    })
}

fn validate_recovery_input(
    body: &str,
    expected_content_sha256: &str,
    expected_manifest_sha256: &str,
    utf8_bom: bool,
    current: &PromptDraftContent,
) -> Result<(), String> {
    let bytes = body.as_bytes().len() + if utf8_bom { 3 } else { 0 };
    if bytes > MAX_PROMPT_BYTES {
        return Err("自动恢复正文超过 10 MB 安全上限。".into());
    }
    if body.trim().is_empty() || body.contains('\0') || body.starts_with('\u{feff}') {
        return Err("自动恢复正文为空或包含无效字符。".into());
    }
    if utf8_bom != current.utf8_bom {
        return Err("编辑期间 UTF-8 BOM 状态发生变化，已暂停自动恢复。".into());
    }
    if !is_sha256(expected_content_sha256) || !is_sha256(expected_manifest_sha256) {
        return Err("自动恢复并发指纹格式无效。".into());
    }
    if expected_content_sha256 != current.content_sha256
        || expected_manifest_sha256 != current.manifest_sha256
    {
        return Err("检测到外部修改：已暂停自动恢复，没有覆盖仓库或本机恢复点。".into());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn append_recovery_snapshot(
    directory: &Path,
    stable_reference: &str,
    body: &str,
    utf8_bom: bool,
    source_content_sha256: &str,
    source_manifest_sha256: &str,
    saved_at: &str,
) -> Result<PromptDraftRecoveryIndex, String> {
    fs::create_dir_all(directory).map_err(|error| format!("无法创建草稿恢复目录：{error}"))?;
    let bytes = encode_candidate(body, utf8_bom);
    let body_sha256 = sha256_bytes(&bytes);
    let mut index = read_recovery_index(directory, stable_reference)?;
    if index.snapshots.last().is_some_and(|entry| {
        entry.body_sha256 == body_sha256
            && entry.source_content_sha256 == source_content_sha256
            && entry.source_manifest_sha256 == source_manifest_sha256
    }) {
        return Ok(index);
    }
    let recovery_id = format!("r{}", OffsetDateTime::now_utc().unix_timestamp_nanos());
    let file_name = format!("{recovery_id}.md");
    let target = directory.join(&file_name);
    write_bytes_atomic(&target, &bytes)?;
    index.snapshots.push(PromptDraftRecoveryEntry {
        recovery_id,
        saved_at: saved_at.into(),
        kind: "automatic".into(),
        file: file_name,
        bytes: bytes.len(),
        body_sha256,
        utf8_bom,
        source_content_sha256: source_content_sha256.into(),
        source_manifest_sha256: source_manifest_sha256.into(),
    });
    let pruned = if index.snapshots.len() > MAX_RECOVERY_SNAPSHOTS {
        index
            .snapshots
            .drain(0..index.snapshots.len() - MAX_RECOVERY_SNAPSHOTS)
            .map(|entry| entry.file)
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    write_json_atomic(&directory.join("index.json"), &index)?;
    for file_name in pruned {
        if let Ok(path) = safe_recovery_file(directory, &file_name) {
            let _ = fs::remove_file(path);
        }
    }
    Ok(index)
}

fn read_recovery_index(
    directory: &Path,
    stable_reference: &str,
) -> Result<PromptDraftRecoveryIndex, String> {
    let path = directory.join("index.json");
    if !path.exists() {
        return Ok(PromptDraftRecoveryIndex {
            schema_version: 1,
            stable_reference: stable_reference.into(),
            snapshots: Vec::new(),
        });
    }
    let body =
        fs::read_to_string(&path).map_err(|error| format!("无法读取草稿恢复索引：{error}"))?;
    let index: PromptDraftRecoveryIndex =
        serde_json::from_str(&body).map_err(|error| format!("草稿恢复索引无法解析：{error}"))?;
    if index.schema_version != 1 || index.stable_reference != stable_reference {
        return Err("草稿恢复索引版本或稳定引用不匹配，已停止使用。".into());
    }
    if index.snapshots.len() > MAX_RECOVERY_SNAPSHOTS {
        return Err("草稿恢复索引超过允许的快照数量。".into());
    }
    for entry in &index.snapshots {
        if !valid_recovery_id(&entry.recovery_id)
            || entry.file != format!("{}.md", entry.recovery_id)
            || entry.bytes > MAX_PROMPT_BYTES
            || !is_sha256(&entry.body_sha256)
            || !is_sha256(&entry.source_content_sha256)
            || !is_sha256(&entry.source_manifest_sha256)
        {
            return Err("草稿恢复索引包含无效记录。".into());
        }
        OffsetDateTime::parse(&entry.saved_at, &Rfc3339)
            .map_err(|_| "草稿恢复时间格式无效。".to_string())?;
    }
    Ok(index)
}

fn recovery_list_from_index(
    relative: &Path,
    current_content_sha256: &str,
    index: PromptDraftRecoveryIndex,
) -> PromptDraftRecoveryList {
    let snapshots = index
        .snapshots
        .into_iter()
        .rev()
        .map(|entry| PromptDraftRecoverySummary {
            recovery_id: entry.recovery_id,
            saved_at: entry.saved_at,
            kind: entry.kind,
            bytes: entry.bytes,
            matches_repository: entry.body_sha256 == current_content_sha256,
            body_sha256: entry.body_sha256,
            source_content_sha256: entry.source_content_sha256,
            source_manifest_sha256: entry.source_manifest_sha256,
        })
        .collect();
    PromptDraftRecoveryList {
        stable_reference: index.stable_reference,
        recovery_directory: relative.to_string_lossy().replace('\\', "/"),
        snapshots,
    }
}

fn canonical_repository_root(repository_path: &Path) -> Result<PathBuf, String> {
    let repository = validate_repository_path(repository_path)?;
    Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))
}

fn recovery_relative_directory(
    prompt_id: &str,
    version: &str,
    language: &str,
) -> Result<PathBuf, String> {
    validate_identifier(prompt_id, version)?;
    if !matches!(language, "zh-CN" | "en-US" | "skill" | "skill-review-zh-CN") {
        return Err("草稿内容选择器必须是 zh-CN、en-US、skill 或 skill-review-zh-CN。".into());
    }
    Ok(PathBuf::from(".fr-meta-prompt")
        .join("yuancipu")
        .join("recovery")
        .join("prompt")
        .join(prompt_id)
        .join(version)
        .join(language))
}

fn safe_recovery_file(directory: &Path, file_name: &str) -> Result<PathBuf, String> {
    let relative = Path::new(file_name);
    if relative.is_absolute()
        || relative.components().count() != 1
        || relative
            .components()
            .any(|part| matches!(part, Component::ParentDir | Component::Prefix(_)))
    {
        return Err("恢复点文件名越界。".into());
    }
    Ok(directory.join(relative))
}

fn valid_recovery_id(value: &str) -> bool {
    value.len() >= 2
        && value.len() <= 40
        && value.starts_with('r')
        && value[1..].bytes().all(|byte| byte.is_ascii_digit())
}

fn write_bytes_atomic(target: &Path, bytes: &[u8]) -> Result<(), String> {
    let temporary = target.with_extension("md.tmp");
    fs::write(&temporary, bytes).map_err(|error| format!("无法写入草稿恢复临时文件：{error}"))?;
    fs::rename(&temporary, target).map_err(|error| format!("无法原子保存草稿恢复正文：{error}"))
}

fn write_json_atomic<T: Serialize>(target: &Path, value: &T) -> Result<(), String> {
    let temporary = target.with_extension("json.tmp");
    let payload = serde_json::to_vec_pretty(value)
        .map_err(|error| format!("无法生成草稿恢复索引：{error}"))?;
    fs::write(&temporary, payload)
        .map_err(|error| format!("无法写入草稿恢复索引临时文件：{error}"))?;
    let backup = target.with_extension("json.bak");
    if target.exists() {
        if backup.exists() {
            fs::remove_file(&backup).map_err(|error| format!("无法清理旧恢复索引备份：{error}"))?;
        }
        fs::rename(target, &backup).map_err(|error| format!("无法备份草稿恢复索引：{error}"))?;
    }
    if let Err(error) = fs::rename(&temporary, target) {
        if backup.exists() {
            let _ = fs::rename(&backup, target);
        }
        return Err(format!("无法原子保存草稿恢复索引：{error}"));
    }
    if backup.exists() {
        fs::remove_file(&backup)
            .map_err(|error| format!("恢复索引已保存，但无法清理备份：{error}"))?;
    }
    Ok(())
}

struct ResolvedPromptDraft {
    manifest_path: PathBuf,
    content_path: PathBuf,
    manifest: Value,
    content_type: String,
}

fn resolve_prompt_draft(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    language: &str,
) -> Result<ResolvedPromptDraft, String> {
    validate_identifier(prompt_id, version)?;
    if !matches!(language, "zh-CN" | "en-US" | "skill" | "skill-review-zh-CN") {
        return Err("草稿内容选择器必须是 zh-CN、en-US、skill 或 skill-review-zh-CN。".into());
    }
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry = read_json(&root.join("registry.json"), "registry.json")?;
    let family = registry
        .get("prompt_families")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("prompt_id").and_then(Value::as_str) == Some(prompt_id))
        })
        .ok_or_else(|| format!("未登记 Prompt 家族：{prompt_id}"))?;
    let record = family
        .get("versions")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("version").and_then(Value::as_str) == Some(version))
        })
        .ok_or_else(|| format!("未登记版本：{prompt_id}@{version}"))?;
    if record.get("status").and_then(Value::as_str) != Some("draft") {
        return Err(format!(
            "只允许编辑 lifecycle draft；{prompt_id}@{version} 不是可编辑草稿。"
        ));
    }
    let manifest_path = resolve_registered_path(
        &root,
        record
            .get("manifest")
            .and_then(Value::as_str)
            .ok_or("版本记录缺少 manifest。")?,
    )?;
    let manifest = read_json(&manifest_path, "Manifest")?;
    if manifest.pointer("/source_architecture_contract/modular_state").and_then(Value::as_str) == Some("canonical") {
        return Err("完整提示词由模块源码生成，请在“模块与构建”创建变更集。".into());
    }
    let content_type = manifest
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("prompt")
        .to_string();
    if manifest.get("prompt_id").and_then(Value::as_str) != Some(prompt_id)
        || manifest.get("version").and_then(Value::as_str) != Some(version)
        || manifest.get("status").and_then(Value::as_str) != Some("draft")
        || !matches!(content_type.as_str(), "prompt" | "skill")
    {
        return Err("Manifest 身份、生命周期或内容类型不允许版本草稿编辑。".into());
    }
    let relative = match (content_type.as_str(), language) {
        ("prompt", "zh-CN" | "en-US") => manifest
            .get("files")
            .and_then(|files| files.get(language))
            .and_then(Value::as_str)
            .ok_or_else(|| format!("Manifest 未登记 {language} Prompt 文件。"))?,
        ("skill", "skill") => manifest
            .pointer("/package/entrypoint")
            .and_then(Value::as_str)
            .filter(|value| *value == "SKILL.md")
            .ok_or("Skill Manifest 未登记固定入口 SKILL.md。")?,
        ("skill", "skill-review-zh-CN") => manifest
            .pointer("/package/review_file")
            .and_then(Value::as_str)
            .ok_or("Skill Manifest 未登记中文审阅文件。")?,
        ("prompt", _) => return Err("Prompt 草稿只接受 zh-CN 或 en-US。".into()),
        ("skill", _) => return Err("Skill 草稿只接受 skill 或 skill-review-zh-CN。".into()),
        _ => return Err("不支持的草稿内容类型。".into()),
    };
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|part| matches!(part, Component::ParentDir | Component::Prefix(_)))
    {
        return Err("版本草稿路径越出版本目录。".into());
    }
    let version_root = manifest_path.parent().ok_or("Manifest 缺少版本目录。")?;
    let content_path = version_root
        .join(relative_path)
        .canonicalize()
        .map_err(|_| "版本草稿文件不存在或无法访问。".to_string())?;
    if !content_path.starts_with(version_root) || !content_path.is_file() {
        return Err("版本草稿文件越出版本目录或不是普通文件。".into());
    }
    Ok(ResolvedPromptDraft {
        manifest_path,
        content_path,
        manifest,
        content_type,
    })
}

fn validate_save_input(
    body: &str,
    expected_content_sha256: &str,
    expected_manifest_sha256: &str,
    utf8_bom: bool,
    current: &PromptDraftContent,
) -> Result<(), String> {
    let bytes = body.as_bytes().len() + if utf8_bom { 3 } else { 0 };
    if bytes > MAX_PROMPT_BYTES {
        return Err("版本草稿超过 10 MB 安全上限。".into());
    }
    if body.trim().is_empty() {
        return Err("版本草稿不能保存为空内容。".into());
    }
    if body.contains('\0') {
        return Err("版本草稿包含 NUL 字符。".into());
    }
    if body.starts_with('\u{feff}') {
        return Err("正文不应包含可见 BOM；编码标记由保存器单独保留。".into());
    }
    if utf8_bom != current.utf8_bom {
        return Err("编辑期间 UTF-8 BOM 状态发生变化，已停止保存。".into());
    }
    if !is_sha256(expected_content_sha256) || !is_sha256(expected_manifest_sha256) {
        return Err("草稿并发指纹格式无效。".into());
    }
    if expected_content_sha256 != current.content_sha256
        || expected_manifest_sha256 != current.manifest_sha256
    {
        return Err("检测到外部修改：正文或 Manifest 已变化，没有覆盖仓库版本。".into());
    }
    Ok(())
}

fn encode_candidate(body: &str, utf8_bom: bool) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(body.len() + if utf8_bom { 3 } else { 0 });
    if utf8_bom {
        bytes.extend_from_slice(&[0xef, 0xbb, 0xbf]);
    }
    bytes.extend_from_slice(body.as_bytes());
    bytes
}

fn count_line_endings(body: &str) -> LineEndingCounts {
    let bytes = body.as_bytes();
    let mut counts = LineEndingCounts {
        lf: 0,
        crlf: 0,
        cr: 0,
    };
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\r' {
            if bytes.get(index + 1) == Some(&b'\n') {
                counts.crlf += 1;
                index += 2;
            } else {
                counts.cr += 1;
                index += 1;
            }
        } else if bytes[index] == b'\n' {
            counts.lf += 1;
            index += 1;
        } else {
            index += 1;
        }
    }
    counts
}

#[allow(clippy::too_many_arguments)]
fn run_save_script(
    script: &Path,
    root: &Path,
    candidate: &Path,
    prompt_id: &str,
    version: &str,
    language: &str,
    expected_content_sha256: &str,
    expected_manifest_sha256: &str,
) -> Result<Output, String> {
    let mut candidates = vec![OsString::from("pwsh.exe")];
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        candidates.push(
            PathBuf::from(program_files)
                .join("PowerShell/7/pwsh.exe")
                .into_os_string(),
        );
    }
    candidates.push(OsString::from("powershell.exe"));
    let mut missing = Vec::new();
    for shell in candidates {
        let mut command = Command::new(&shell);
        command
            .arg("-NoProfile")
            .arg("-NonInteractive")
            .arg("-ExecutionPolicy")
            .arg("Bypass")
            .arg("-File")
            .arg(script)
            .arg("-PromptId")
            .arg(prompt_id)
            .arg("-Version")
            .arg(version)
            .arg("-Language")
            .arg(language)
            .arg("-CandidatePath")
            .arg(candidate)
            .arg("-ExpectedContentSha256")
            .arg(expected_content_sha256)
            .arg("-ExpectedManifestSha256")
            .arg(expected_manifest_sha256)
            .arg("-RepositoryRoot")
            .arg(root);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        match command.output() {
            Ok(output) => return Ok(output),
            Err(error) if error.kind() == ErrorKind::NotFound => missing.push(shell),
            Err(error) => return Err(format!("无法启动 Prompt 草稿保存器：{error}")),
        }
    }
    Err(format!(
        "未找到 PowerShell 7 或 Windows PowerShell：{missing:?}"
    ))
}

fn read_json(path: &Path, label: &str) -> Result<Value, String> {
    let body = fs::read_to_string(path).map_err(|error| format!("无法读取 {label}：{error}"))?;
    serde_json::from_str(body.strip_prefix('\u{feff}').unwrap_or(&body))
        .map_err(|error| format!("{label} 无法解析：{error}"))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|error| format!("无法计算文件指纹：{error}"))?;
    Ok(sha256_bytes(&bytes))
}

fn sha256_bytes(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn validate_identifier(prompt_id: &str, version: &str) -> Result<(), String> {
    let prompt_safe = prompt_id.starts_with("MP-")
        && prompt_id.len() <= 100
        && prompt_id
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-');
    let version_safe = !version.is_empty()
        && version.len() <= 80
        && version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'));
    if !prompt_safe || !version_safe {
        return Err("Prompt ID 或版本号格式不安全。".into());
    }
    Ok(())
}

fn draft_error(code: &'static str, message: impl Into<String>) -> CommandError {
    CommandError::new(code, message, true)
}

fn prompt_draft_save_error(message: String) -> CommandError {
    if message.contains("检测到外部修改") {
        draft_error("prompt_draft_conflict", message)
    } else {
        draft_error("prompt_draft_save_failed", message)
    }
}

fn prompt_draft_recovery_error(message: String) -> CommandError {
    if message.contains("检测到外部修改") {
        draft_error("prompt_draft_conflict", message)
    } else {
        draft_error("prompt_draft_recovery_save_failed", message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn current_repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn reads_a_real_registered_prompt_draft_with_lossless_line_endings() {
        let draft =
            read_prompt_draft_path(&current_repository(), "MP-ECOM-TOPS-001", "6.0.0", "zh-CN")
                .expect("registered draft");
        assert_eq!(draft.stable_reference, "MP-ECOM-TOPS-001@6.0.0#zh-CN");
        assert!(draft.line_endings.lf + draft.line_endings.crlf > 0);
        assert!(draft.trailing_newline);
        assert_eq!(
            sha256_bytes(&encode_candidate(&draft.body, draft.utf8_bom)),
            draft.content_sha256
        );
    }

    #[test]
    fn released_prompt_content_cannot_enter_the_editor() {
        let error = read_prompt_draft_path(
            &current_repository(),
            "MP-ECOM-TROUSERS-001",
            "1.0.0",
            "zh-CN",
        )
        .expect_err("released content must be immutable");
        assert!(error.contains("不是可编辑草稿"));
    }

    #[test]
    fn preserves_mixed_newlines_and_optional_bom_byte_for_byte() {
        let body = "第一行\r\n第二行\n第三行\r末行";
        assert_eq!(encode_candidate(body, false), body.as_bytes());
        let with_bom = encode_candidate(body, true);
        assert_eq!(&with_bom[..3], &[0xef, 0xbb, 0xbf]);
        assert_eq!(&with_bom[3..], body.as_bytes());
        let counts = count_line_endings(body);
        assert_eq!(counts.crlf, 1);
        assert_eq!(counts.lf, 1);
        assert_eq!(counts.cr, 1);
    }

    #[test]
    fn stale_or_empty_editor_input_is_rejected_before_write() {
        let current = PromptDraftContent {
            stable_reference: "MP-TEST-DEMO-001@1.0.0#zh-CN".into(),
            prompt_id: "MP-TEST-DEMO-001".into(),
            version: "1.0.0".into(),
            content_type: "prompt".into(),
            language: "zh-CN".into(),
            body: "正文\n".into(),
            content_sha256: "a".repeat(64),
            manifest_sha256: "b".repeat(64),
            bytes: 7,
            utf8_bom: false,
            trailing_newline: true,
            line_endings: LineEndingCounts {
                lf: 1,
                crlf: 0,
                cr: 0,
            },
            english_synced: true,
            static_validation_state: None,
            semantic_review_state: None,
            saved_at: None,
        };
        assert!(
            validate_save_input(
                "",
                &current.content_sha256,
                &current.manifest_sha256,
                false,
                &current,
            )
            .is_err()
        );
        assert!(
            validate_save_input(
                "正文\n",
                &"c".repeat(64),
                &current.manifest_sha256,
                false,
                &current,
            )
            .is_err()
        );
    }

    fn temporary_recovery_directory(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        std::env::temp_dir().join(format!("yuancipu-{label}-{}-{unique}", std::process::id()))
    }

    fn temporary_skill_repository(status: &str) -> PathBuf {
        let root = temporary_recovery_directory("skill-draft-repository");
        let version_root = root.join("prompts/MP-TEST-SKILL-001/versions/2.0.0");
        fs::create_dir_all(version_root.join("references")).unwrap();
        fs::create_dir_all(root.join("evaluations")).unwrap();
        fs::create_dir_all(root.join("scripts")).unwrap();
        fs::write(root.join("AGENTS.md"), "# isolated test\n").unwrap();
        fs::write(
            root.join("scripts/Test-PromptRepository.ps1"),
            "Write-Output 'isolated'\n",
        )
        .unwrap();
        fs::write(
            root.join("scripts/Test-YuancipuContracts.ps1"),
            "Write-Output 'isolated'\n",
        )
        .unwrap();
        fs::copy(
            current_repository().join("scripts/Set-YuancipuPromptDraftContent.ps1"),
            root.join("scripts/Set-YuancipuPromptDraftContent.ps1"),
        )
        .unwrap();
        fs::write(
            root.join("registry.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "schema_version": 1,
                "repository_id": "FR-META-PROMPT",
                "updated_at": "2026-08-28",
                "prompt_families": [{
                    "prompt_id": "MP-TEST-SKILL-001",
                    "versions": [{
                        "version": "2.0.0",
                        "status": status,
                        "manifest": "prompts/MP-TEST-SKILL-001/versions/2.0.0/manifest.json"
                    }]
                }],
                "evaluation_cases": [],
                "evaluation_runs": [],
                "comparisons": []
            }))
            .unwrap(),
        )
        .unwrap();
        fs::write(
            version_root.join("SKILL.md"),
            "---\nname: demo\ndescription: Demo Skill\n---\n\n# Demo\n",
        )
        .unwrap();
        fs::write(
            version_root.join("references/skill-review.zh-CN.md"),
            "# 中文语义审阅\n\n待复核。\n",
        )
        .unwrap();
        fs::write(
            version_root.join("manifest.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "content_type": "skill",
                "prompt_id": "MP-TEST-SKILL-001",
                "version": "2.0.0",
                "status": status,
                "package": {
                    "entrypoint": "SKILL.md",
                    "review_file": "references/skill-review.zh-CN.md"
                },
                "static_validation": {
                    "state": "passed",
                    "checked_at": "2026-08-28T01:02:03Z",
                    "errors": [],
                    "warnings": []
                },
                "release_readiness": {
                    "semantic_review": "passed",
                    "source_traceability": true,
                    "iteration_summary_complete": true
                },
                "content_hashes": {}
            }))
            .unwrap(),
        )
        .unwrap();
        root
    }

    #[test]
    fn reads_registered_skill_master_and_chinese_review_without_executing_package_content() {
        let root = temporary_skill_repository("draft");
        let master = read_prompt_draft_path(&root, "MP-TEST-SKILL-001", "2.0.0", "skill")
            .expect("Skill master should be editable");
        let review =
            read_prompt_draft_path(&root, "MP-TEST-SKILL-001", "2.0.0", "skill-review-zh-CN")
                .expect("Skill review should be editable");
        assert_eq!(master.content_type, "skill");
        assert_eq!(master.stable_reference, "MP-TEST-SKILL-001@2.0.0#skill");
        assert_eq!(master.static_validation_state.as_deref(), Some("passed"));
        assert_eq!(
            review.stable_reference,
            "MP-TEST-SKILL-001@2.0.0#skill-review-zh-CN"
        );
        assert!(review.body.contains("中文语义审阅"));
        assert!(read_prompt_draft_path(&root, "MP-TEST-SKILL-001", "2.0.0", "en-US").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn released_skill_content_cannot_enter_the_editor() {
        let root = temporary_skill_repository("released");
        let error = read_prompt_draft_path(&root, "MP-TEST-SKILL-001", "2.0.0", "skill")
            .expect_err("released Skill must be immutable");
        assert!(error.contains("不是可编辑草稿"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn skill_save_is_atomic_and_invalidates_static_and_semantic_release_gates() {
        let root = temporary_skill_repository("draft");
        let current = read_prompt_draft_path(&root, "MP-TEST-SKILL-001", "2.0.0", "skill")
            .expect("Skill draft should load");
        let body = current.body.replace("# Demo", "# Edited demo");
        let saved = save_prompt_draft_path(
            &root,
            "MP-TEST-SKILL-001",
            "2.0.0",
            "skill",
            &body,
            &current.content_sha256,
            &current.manifest_sha256,
            current.utf8_bom,
        )
        .expect("Skill draft should save through the fixed PowerShell transaction");
        assert_eq!(saved.body, body);
        assert_eq!(saved.static_validation_state.as_deref(), Some("pending"));
        assert_eq!(saved.semantic_review_state.as_deref(), Some("pending"));
        let manifest = read_json(
            &root.join("prompts/MP-TEST-SKILL-001/versions/2.0.0/manifest.json"),
            "isolated Skill Manifest",
        )
        .unwrap();
        assert_eq!(
            manifest
                .pointer("/static_validation/state")
                .and_then(Value::as_str),
            Some("pending")
        );
        assert_eq!(
            manifest.pointer("/static_validation/checked_at"),
            Some(&Value::Null)
        );
        assert_eq!(
            manifest
                .pointer("/release_readiness/semantic_review")
                .and_then(Value::as_str),
            Some("pending")
        );
        assert!(
            manifest
                .pointer("/content_hashes/SKILL.md")
                .and_then(Value::as_str)
                .is_some()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn recovery_snapshot_is_byte_exact_and_duplicate_content_is_coalesced() {
        let directory = temporary_recovery_directory("recovery-byte-exact");
        let body = "第一行\r\n第二行\n末行";
        let stable = "MP-TEST-DEMO-001@1.0.0#zh-CN";
        let saved_at = "2026-08-28T01:02:03Z";
        let first = append_recovery_snapshot(
            &directory,
            stable,
            body,
            true,
            &"a".repeat(64),
            &"b".repeat(64),
            saved_at,
        )
        .expect("first recovery should save");
        let second = append_recovery_snapshot(
            &directory,
            stable,
            body,
            true,
            &"a".repeat(64),
            &"b".repeat(64),
            saved_at,
        )
        .expect("duplicate recovery should coalesce");
        assert_eq!(first.snapshots.len(), 1);
        assert_eq!(second.snapshots.len(), 1);
        let bytes = fs::read(directory.join(&first.snapshots[0].file))
            .expect("recovery content should be readable");
        assert_eq!(bytes, encode_candidate(body, true));
        fs::remove_dir_all(directory).expect("temporary recovery should be removable");
    }

    #[test]
    fn recovery_history_retains_only_the_newest_thirty_snapshots() {
        let directory = temporary_recovery_directory("recovery-retention");
        let stable = "MP-TEST-DEMO-001@1.0.0#en-US";
        let mut oldest_file = String::new();
        let mut index = PromptDraftRecoveryIndex {
            schema_version: 1,
            stable_reference: stable.into(),
            snapshots: Vec::new(),
        };
        for number in 0..=MAX_RECOVERY_SNAPSHOTS {
            index = append_recovery_snapshot(
                &directory,
                stable,
                &format!("snapshot {number}\n"),
                false,
                &"c".repeat(64),
                &"d".repeat(64),
                "2026-08-28T01:02:03Z",
            )
            .expect("recovery should save");
            if number == 0 {
                oldest_file = index.snapshots[0].file.clone();
            }
        }
        assert_eq!(index.snapshots.len(), MAX_RECOVERY_SNAPSHOTS);
        assert!(!directory.join(oldest_file).exists());
        assert_eq!(
            read_recovery_index(&directory, stable)
                .expect("recovery index should remain valid")
                .snapshots
                .len(),
            MAX_RECOVERY_SNAPSHOTS
        );
        fs::remove_dir_all(directory).expect("temporary recovery should be removable");
    }

    #[test]
    fn recovery_paths_are_stable_and_cannot_escape_the_local_root() {
        let relative = recovery_relative_directory("MP-ECOM-TOPS-001", "6.0.0", "zh-CN")
            .expect("valid recovery path");
        assert_eq!(
            relative.to_string_lossy().replace('\\', "/"),
            ".fr-meta-prompt/yuancipu/recovery/prompt/MP-ECOM-TOPS-001/6.0.0/zh-CN"
        );
        assert!(recovery_relative_directory("MP-../BAD", "6.0.0", "zh-CN").is_err());
        assert!(safe_recovery_file(Path::new("recovery"), "../escape.md").is_err());
    }

    #[test]
    fn external_changes_use_a_distinct_conflict_error_code() {
        let manual = prompt_draft_save_error(
            "检测到外部修改：正文或 Manifest 已变化，没有覆盖仓库版本。".into(),
        );
        let recovery = prompt_draft_recovery_error("检测到外部修改：已暂停自动恢复。".into());
        assert_eq!(manual.code, "prompt_draft_conflict");
        assert_eq!(recovery.code, "prompt_draft_conflict");
        assert_eq!(
            prompt_draft_save_error("普通保存失败".into()).code,
            "prompt_draft_save_failed"
        );
    }
}
