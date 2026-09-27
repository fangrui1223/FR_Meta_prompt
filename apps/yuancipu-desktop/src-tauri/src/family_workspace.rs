use crate::{error::CommandError, repository::validate_repository_path};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const MAX_WORKSPACE_JSON_BYTES: u64 = 256 * 1024;
const MAX_DRAFT_BYTES: usize = 10 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyWorkspaceIndex {
    workspaces: Vec<FamilyWorkspaceSummary>,
    diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyWorkspaceSummary {
    workspace_id: String,
    prompt_id: String,
    display_name: String,
    initial_version: String,
    content_type: String,
    created_at: String,
    updated_at: String,
    chinese_state: String,
    english_state: String,
    publish_blockers: Vec<String>,
    stable_reference_available: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyWorkspaceContent {
    #[serde(flatten)]
    summary: FamilyWorkspaceSummary,
    language: String,
    body: String,
    content_sha256: String,
    workspace_sha256: String,
    bytes: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateFamilyWorkspaceRequest {
    prompt_id: String,
    display_name: String,
    creation_mode: String,
    chinese_body: Option<String>,
    english_body: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    responsibility_templates: Vec<String>,
}

#[tauri::command]
pub fn list_family_workspaces(
    repository_path: String,
) -> Result<FamilyWorkspaceIndex, CommandError> {
    list_family_workspaces_path(Path::new(&repository_path))
        .map_err(|message| CommandError::new("family_workspace_list_failed", message, true))
}

#[tauri::command]
pub fn read_family_workspace_draft(
    repository_path: String,
    prompt_id: String,
    language: String,
) -> Result<FamilyWorkspaceContent, CommandError> {
    read_family_workspace_draft_path(Path::new(&repository_path), &prompt_id, &language)
        .map_err(|message| CommandError::new("family_workspace_read_failed", message, true))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn save_family_workspace_draft(
    repository_path: String,
    prompt_id: String,
    language: String,
    body: String,
    expected_content_sha256: String,
    expected_workspace_sha256: String,
) -> Result<FamilyWorkspaceContent, CommandError> {
    save_family_workspace_draft_path(
        Path::new(&repository_path),
        &prompt_id,
        &language,
        &body,
        &expected_content_sha256,
        &expected_workspace_sha256,
    )
    .map_err(|message| {
        let code = if message.starts_with("外部修改冲突：") {
            "family_workspace_conflict"
        } else {
            "family_workspace_save_failed"
        };
        CommandError::new(code, message, true)
    })
}

#[tauri::command]
pub fn create_family_workspace(
    repository_path: String,
    request: CreateFamilyWorkspaceRequest,
) -> Result<FamilyWorkspaceSummary, CommandError> {
    create_family_workspace_path(Path::new(&repository_path), request)
        .map_err(|message| CommandError::new("family_workspace_create_failed", message, true))
}

fn list_family_workspaces_path(repository_path: &Path) -> Result<FamilyWorkspaceIndex, String> {
    let root = validated_root(repository_path)?;
    let directory = workspace_directory(&root);
    if !directory.exists() {
        return Ok(FamilyWorkspaceIndex {
            workspaces: Vec::new(),
            diagnostics: Vec::new(),
        });
    }
    let mut workspaces = Vec::new();
    let mut diagnostics = Vec::new();
    let entries =
        fs::read_dir(&directory).map_err(|error| format!("无法读取未登记家族工作台：{error}"))?;
    for entry in entries {
        let entry = match entry {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(format!("无法读取一个工作台目录项：{error}"));
                continue;
            }
        };
        let file_type = match entry.file_type() {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(format!("无法判断工作台类型：{error}"));
                continue;
            }
        };
        if !file_type.is_dir() || file_type.is_symlink() {
            continue;
        }
        let prompt_id = entry.file_name().to_string_lossy().to_string();
        match resolve_workspace(&root, &prompt_id) {
            Ok(resolved) => workspaces.push(summary_from_value(&resolved.value)?),
            Err(error) => diagnostics.push(format!("{prompt_id}：{error}")),
        }
    }
    workspaces.sort_by(|left, right| {
        right
            .updated_at
            .cmp(&left.updated_at)
            .then_with(|| left.prompt_id.cmp(&right.prompt_id))
    });
    Ok(FamilyWorkspaceIndex {
        workspaces,
        diagnostics,
    })
}

fn read_family_workspace_draft_path(
    repository_path: &Path,
    prompt_id: &str,
    language: &str,
) -> Result<FamilyWorkspaceContent, String> {
    let root = validated_root(repository_path)?;
    let resolved = resolve_workspace(&root, prompt_id)?;
    let content_path = language_path(&resolved.directory, language)?;
    let bytes = fs::read(&content_path).map_err(|error| format!("无法读取工作台草稿：{error}"))?;
    let body = decode_body(&bytes)?;
    Ok(FamilyWorkspaceContent {
        summary: summary_from_value(&resolved.value)?,
        language: language.into(),
        body,
        content_sha256: sha256_bytes(&bytes),
        workspace_sha256: sha256_file(&resolved.workspace_path)?,
        bytes: bytes.len(),
    })
}

fn save_family_workspace_draft_path(
    repository_path: &Path,
    prompt_id: &str,
    language: &str,
    body: &str,
    expected_content_sha256: &str,
    expected_workspace_sha256: &str,
) -> Result<FamilyWorkspaceContent, String> {
    validate_body(body)?;
    let root = validated_root(repository_path)?;
    let mut resolved = resolve_workspace(&root, prompt_id)?;
    let content_path = language_path(&resolved.directory, language)?;
    let old_content =
        fs::read(&content_path).map_err(|error| format!("无法读取原草稿：{error}"))?;
    let current_content_sha = sha256_bytes(&old_content);
    let current_workspace_sha = sha256_file(&resolved.workspace_path)?;
    if !eq_hash(expected_content_sha256, &current_content_sha)
        || !eq_hash(expected_workspace_sha256, &current_workspace_sha)
    {
        return Err(
            "外部修改冲突：Codex 或其他程序已修改工作台，已停止保存；请重新载入后再决定。".into(),
        );
    }

    let old_workspace = fs::read(&resolved.workspace_path)
        .map_err(|error| format!("无法备份工作台元数据：{error}"))?;
    let now = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|error| error.to_string())?;
    let state = if body.trim().is_empty() {
        if language == "zh-CN" {
            "missing"
        } else {
            "pending_sync"
        }
    } else if language == "zh-CN" {
        "draft"
    } else {
        "pending_semantic_review"
    };
    resolved.value["updated_at"] = Value::String(now);
    resolved.value["content_status"][language] = Value::String(state.into());
    resolved.value["publish_blockers"] = Value::Array(
        workspace_blockers(&resolved.value)
            .into_iter()
            .map(Value::String)
            .collect(),
    );

    atomic_write(&content_path, body.as_bytes())?;
    let workspace_bytes = serde_json::to_vec_pretty(&resolved.value)
        .map_err(|error| format!("无法序列化工作台元数据：{error}"))?;
    if let Err(error) = atomic_write(
        &resolved.workspace_path,
        &[workspace_bytes, vec![b'\n']].concat(),
    ) {
        let _ = atomic_write(&content_path, &old_content);
        let _ = atomic_write(&resolved.workspace_path, &old_workspace);
        return Err(format!("工作台元数据保存失败，草稿已回滚：{error}"));
    }
    read_family_workspace_draft_path(&root, prompt_id, language)
}

fn create_family_workspace_path(
    repository_path: &Path,
    request: CreateFamilyWorkspaceRequest,
) -> Result<FamilyWorkspaceSummary, String> {
    let root = validated_root(repository_path)?;
    validate_prompt_id(&request.prompt_id)?;
    let display_name = request.display_name.trim();
    if display_name.is_empty() || display_name.chars().count() > 160 {
        return Err("家族名称必须为 1—160 个字符。".into());
    }
    if !matches!(request.creation_mode.as_str(), "codex" | "paste") {
        return Err("创建入口只允许 codex 或 paste。".into());
    }
    validate_labels(&request.tags, 12, 40, "标签")?;
    validate_labels(&request.responsibility_templates, 12, 80, "职责模板")?;
    ensure_not_registered(&root, &request.prompt_id)?;
    let target = workspace_directory(&root).join(&request.prompt_id);
    if target.exists() {
        return Err("同 ID 的未登记家族工作台已存在，不会覆盖。".into());
    }

    let zh = request.chinese_body.unwrap_or_default();
    let en = request.english_body.unwrap_or_default();
    validate_body(&zh)?;
    validate_body(&en)?;
    if request.creation_mode == "paste" && zh.trim().is_empty() && en.trim().is_empty() {
        return Err("粘贴入口至少需要中文母版或英文草稿之一。".into());
    }
    let now = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|error| error.to_string())?;
    let zh_state = if zh.trim().is_empty() {
        "missing"
    } else {
        "draft"
    };
    let en_state = if en.trim().is_empty() {
        "pending_sync"
    } else {
        "pending_semantic_review"
    };
    let mut workspace = json!({
        "schema_version": 1,
        "workspace_id": format!("FAMILY-WORKSPACE-{}", request.prompt_id),
        "prompt_id": request.prompt_id,
        "display_name": display_name,
        "initial_version": "1.0.0",
        "content_type": "prompt",
        "registration_state": "unregistered",
        "created_at": now,
        "updated_at": now,
        "creation_mode": request.creation_mode,
        "tags": request.tags,
        "responsibility_templates": request.responsibility_templates,
        "language_plan": {
            "authority": "zh-CN",
            "secondary": "en-US",
            "semantic_equivalence_required": true
        },
        "content_status": { "zh-CN": zh_state, "en-US": en_state },
        "files": {
            "zh-CN": "drafts/prompt.zh-CN.md",
            "en-US": "drafts/prompt.en-US.md",
            "codex_task": "codex-task.zh-CN.md"
        },
        "publish_blockers": [],
        "safety": {
            "may_update_registry": false,
            "may_publish": false,
            "stable_reference_available": false
        }
    });
    workspace["publish_blockers"] = Value::Array(
        workspace_blockers(&workspace)
            .into_iter()
            .map(Value::String)
            .collect(),
    );
    let temp = root
        .join(".fr-meta-prompt/yuancipu/temp/family-workspaces")
        .join(format!("{}-{}", std::process::id(), unique_suffix()));
    fs::create_dir_all(temp.join("drafts"))
        .map_err(|error| format!("无法创建临时工作台：{error}"))?;
    let create_result = (|| {
        atomic_write(&temp.join("drafts/prompt.zh-CN.md"), zh.as_bytes())?;
        atomic_write(&temp.join("drafts/prompt.en-US.md"), en.as_bytes())?;
        let task = family_codex_task(&workspace);
        atomic_write(&temp.join("codex-task.zh-CN.md"), task.as_bytes())?;
        let data = serde_json::to_vec_pretty(&workspace).map_err(|error| error.to_string())?;
        atomic_write(&temp.join("workspace.json"), &[data, vec![b'\n']].concat())?;
        fs::create_dir_all(workspace_directory(&root))
            .map_err(|error| format!("无法创建工作台根目录：{error}"))?;
        fs::rename(&temp, &target).map_err(|error| format!("无法原子登记本机工作台：{error}"))?;
        Ok::<(), String>(())
    })();
    if create_result.is_err() {
        let _ = fs::remove_dir_all(&temp);
    }
    create_result?;
    summary_from_value(&workspace)
}

struct ResolvedWorkspace {
    directory: PathBuf,
    workspace_path: PathBuf,
    value: Value,
}

fn resolve_workspace(root: &Path, prompt_id: &str) -> Result<ResolvedWorkspace, String> {
    validate_prompt_id(prompt_id)?;
    ensure_not_registered(root, prompt_id)?;
    let directory = workspace_directory(root).join(prompt_id);
    let metadata =
        fs::symlink_metadata(&directory).map_err(|_| "未找到该未登记家族工作台。".to_string())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err("工作台必须是普通目录，不能是链接。".into());
    }
    let workspace_path = directory.join("workspace.json");
    let metadata =
        fs::metadata(&workspace_path).map_err(|_| "工作台缺少 workspace.json。".to_string())?;
    if metadata.len() > MAX_WORKSPACE_JSON_BYTES {
        return Err("workspace.json 超过 256 KB。".into());
    }
    let value: Value =
        serde_json::from_slice(&fs::read(&workspace_path).map_err(|error| error.to_string())?)
            .map_err(|error| format!("workspace.json 不是有效 JSON：{error}"))?;
    validate_workspace_value(&value, prompt_id)?;
    Ok(ResolvedWorkspace {
        directory,
        workspace_path,
        value,
    })
}

fn validate_workspace_value(value: &Value, prompt_id: &str) -> Result<(), String> {
    let expected_id = format!("FAMILY-WORKSPACE-{prompt_id}");
    if value.get("workspace_id").and_then(Value::as_str) != Some(expected_id.as_str())
        || value.get("prompt_id").and_then(Value::as_str) != Some(prompt_id)
        || value.get("registration_state").and_then(Value::as_str) != Some("unregistered")
        || value.get("content_type").and_then(Value::as_str) != Some("prompt")
    {
        return Err("工作台身份或未登记状态不一致。".into());
    }
    let safety = value.get("safety").ok_or("工作台缺少安全声明。")?;
    if safety.get("may_update_registry").and_then(Value::as_bool) != Some(false)
        || safety.get("may_publish").and_then(Value::as_bool) != Some(false)
        || safety
            .get("stable_reference_available")
            .and_then(Value::as_bool)
            != Some(false)
    {
        return Err("工作台安全声明不允许注册、发布或稳定引用。".into());
    }
    let files = value.get("files").ok_or("工作台缺少文件声明。")?;
    if files.get("zh-CN").and_then(Value::as_str) != Some("drafts/prompt.zh-CN.md")
        || files.get("en-US").and_then(Value::as_str) != Some("drafts/prompt.en-US.md")
    {
        return Err("工作台草稿路径不是固定白名单。".into());
    }
    Ok(())
}

fn summary_from_value(value: &Value) -> Result<FamilyWorkspaceSummary, String> {
    let text = |name: &str| {
        value
            .get(name)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| format!("工作台缺少 {name}。"))
    };
    let states = value
        .get("content_status")
        .ok_or("工作台缺少 content_status。")?;
    Ok(FamilyWorkspaceSummary {
        workspace_id: text("workspace_id")?,
        prompt_id: text("prompt_id")?,
        display_name: text("display_name")?,
        initial_version: text("initial_version")?,
        content_type: text("content_type")?,
        created_at: text("created_at")?,
        updated_at: text("updated_at")?,
        chinese_state: states
            .get("zh-CN")
            .and_then(Value::as_str)
            .unwrap_or("missing")
            .into(),
        english_state: states
            .get("en-US")
            .and_then(Value::as_str)
            .unwrap_or("pending_sync")
            .into(),
        publish_blockers: value
            .get("publish_blockers")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        stable_reference_available: false,
    })
}

fn workspace_blockers(value: &Value) -> Vec<String> {
    let states = value.get("content_status").and_then(Value::as_object);
    let zh = states
        .and_then(|item| item.get("zh-CN"))
        .and_then(Value::as_str)
        .unwrap_or("missing");
    let en = states
        .and_then(|item| item.get("en-US"))
        .and_then(Value::as_str)
        .unwrap_or("pending_sync");
    let mut result = Vec::new();
    if zh == "missing" {
        result.push("中文母版缺失".into());
    }
    if en == "pending_sync" || en == "missing" {
        result.push("英文同步版待创建".into());
    } else if en != "passed" {
        result.push("英文同步版待语义复核".into());
    }
    result.push("尚未登记为正式家族".into());
    result
}

fn validated_root(path: &Path) -> Result<PathBuf, String> {
    let summary = validate_repository_path(path)?;
    Ok(PathBuf::from(summary.path))
}

fn workspace_directory(root: &Path) -> PathBuf {
    root.join(".fr-meta-prompt/yuancipu/workspaces/families")
}

fn language_path(directory: &Path, language: &str) -> Result<PathBuf, String> {
    match language {
        "zh-CN" => Ok(directory.join("drafts/prompt.zh-CN.md")),
        "en-US" => Ok(directory.join("drafts/prompt.en-US.md")),
        _ => Err("未登记 Prompt 草稿只支持 zh-CN 或 en-US。".into()),
    }
}

fn validate_prompt_id(value: &str) -> Result<(), String> {
    if !value.starts_with("MP-")
        || value.len() > 100
        || value.contains(['/', '\\', '.', ':'])
        || !value
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '-')
        || value.split('-').any(str::is_empty)
    {
        return Err("Prompt ID 必须是安全的 MP-... 大写字母、数字和连字符格式。".into());
    }
    let last = value.rsplit('-').next().unwrap_or_default();
    if last.len() != 3 || !last.chars().all(|ch| ch.is_ascii_digit()) {
        return Err("Prompt ID 必须以三位数字结尾。".into());
    }
    Ok(())
}

fn ensure_not_registered(root: &Path, prompt_id: &str) -> Result<(), String> {
    let registry: Value = serde_json::from_slice(
        &fs::read(root.join("registry.json"))
            .map_err(|error| format!("无法读取 registry.json：{error}"))?,
    )
    .map_err(|error| format!("registry.json 无效：{error}"))?;
    let registered = registry
        .get("prompt_families")
        .and_then(Value::as_array)
        .is_some_and(|items| {
            items
                .iter()
                .any(|item| item.get("prompt_id").and_then(Value::as_str) == Some(prompt_id))
        });
    if registered {
        return Err("该 Prompt ID 已正式登记；未登记工作台不能覆盖或伪装正式家族。".into());
    }
    Ok(())
}

fn validate_body(body: &str) -> Result<(), String> {
    if body.as_bytes().len() > MAX_DRAFT_BYTES {
        return Err("工作台草稿超过 10 MB 安全上限。".into());
    }
    if body.contains('\0') {
        return Err("工作台草稿包含 NUL，已拒绝保存。".into());
    }
    Ok(())
}

fn validate_labels(
    values: &[String],
    maximum: usize,
    maximum_chars: usize,
    label: &str,
) -> Result<(), String> {
    if values.len() > maximum {
        return Err(format!("{label}最多 {maximum} 项。"));
    }
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty()
            || trimmed.chars().count() > maximum_chars
            || trimmed.contains(['\r', '\n', '\0'])
        {
            return Err(format!("{label}每项必须为 1—{maximum_chars} 个单行字符。"));
        }
    }
    Ok(())
}

fn decode_body(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_DRAFT_BYTES {
        return Err("工作台草稿超过 10 MB 安全上限。".into());
    }
    let content = if bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
        &bytes[3..]
    } else {
        bytes
    };
    let body = std::str::from_utf8(content)
        .map_err(|error| format!("工作台草稿不是有效 UTF-8：{error}"))?
        .to_string();
    validate_body(&body)?;
    Ok(body)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("无法创建目录：{error}"))?;
    }
    let temp = path.with_extension(format!("yuancipu-{}.tmp", unique_suffix()));
    fs::write(&temp, bytes).map_err(|error| format!("无法写入临时文件：{error}"))?;
    let backup = path.with_extension(format!("yuancipu-{}.bak", unique_suffix()));
    if path.exists() {
        fs::rename(path, &backup).map_err(|error| format!("无法备份原文件：{error}"))?;
    }
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        if backup.exists() {
            let _ = fs::rename(&backup, path);
        }
        return Err(format!("无法完成原子替换：{error}"));
    }
    if backup.exists() {
        fs::remove_file(&backup).map_err(|error| format!("文件已保存，但无法清理备份：{error}"))?;
    }
    Ok(())
}

fn unique_suffix() -> String {
    OffsetDateTime::now_utc()
        .unix_timestamp_nanos()
        .unsigned_abs()
        .to_string()
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|error| format!("无法计算文件指纹：{error}"))?;
    Ok(sha256_bytes(&bytes))
}

fn sha256_bytes(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn eq_hash(left: &str, right: &str) -> bool {
    left.eq_ignore_ascii_case(right)
}

fn family_codex_task(workspace: &Value) -> String {
    let id = workspace
        .get("workspace_id")
        .and_then(Value::as_str)
        .unwrap_or("未登记工作台");
    let prompt_id = workspace
        .get("prompt_id")
        .and_then(Value::as_str)
        .unwrap_or("待确认");
    let name = workspace
        .get("display_name")
        .and_then(Value::as_str)
        .unwrap_or("待确认");
    format!(
        "# Codex 任务：新 Prompt 家族双语首版\n\n工作台：{id}\n拟用 Prompt ID：{prompt_id}\n拟用首版：1.0.0\n名称：{name}\n\n## 任务\n\n核对产品用途、输入契约、输出格式和验收标准；补齐中文母版与语义等价英文同步版。\n\n## 约束\n\n- 中文 drafts/prompt.zh-CN.md 是 Prompt 内容母版。\n- 当前工作台尚未登记，不得把拟用 ID 和版本当作正式稳定引用。\n- 只修改本工作台草稿；不要更新 registry.json，不要发布，不要执行 Git 操作。\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("yuancipu-family-workspace-{}", unique_suffix()));
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(root.join("prompts")).unwrap();
        fs::create_dir_all(root.join("evaluations")).unwrap();
        fs::create_dir_all(root.join("scripts")).unwrap();
        fs::write(root.join("PROJECT_BLUEPRINT.md"), "blueprint").unwrap();
        fs::write(root.join("AGENTS.md"), "rules").unwrap();
        fs::write(
            root.join("scripts/Test-PromptRepository.ps1"),
            "# validator",
        )
        .unwrap();
        fs::write(root.join("registry.json"), r#"{"schema_version":1,"repository_id":"FR-META-PROMPT","updated_at":"2026-08-28","prompt_families":[],"cases":[],"runs":[],"comparisons":[]}"#).unwrap();
        root
    }

    #[test]
    fn creates_reads_and_saves_only_an_unregistered_workspace() {
        let root = fixture();
        let before = fs::read(root.join("registry.json")).unwrap();
        let summary = create_family_workspace_path(
            &root,
            CreateFamilyWorkspaceRequest {
                prompt_id: "MP-ECOM-DRESSES-001".into(),
                display_name: "连衣裙元提示词".into(),
                creation_mode: "paste".into(),
                chinese_body: Some("# 中文母版\n".into()),
                english_body: None,
                tags: vec!["连衣裙".into()],
                responsibility_templates: vec!["人物身份".into(), "核心商品".into()],
            },
        )
        .unwrap();
        assert_eq!(summary.workspace_id, "FAMILY-WORKSPACE-MP-ECOM-DRESSES-001");
        assert!(!summary.stable_reference_available);
        assert_eq!(fs::read(root.join("registry.json")).unwrap(), before);
        let content =
            read_family_workspace_draft_path(&root, "MP-ECOM-DRESSES-001", "zh-CN").unwrap();
        assert_eq!(content.body, "# 中文母版\n");
        let saved = save_family_workspace_draft_path(
            &root,
            "MP-ECOM-DRESSES-001",
            "zh-CN",
            "# 中文母版\n\n补充。\n",
            &content.content_sha256,
            &content.workspace_sha256,
        )
        .unwrap();
        assert!(saved.body.contains("补充"));
        assert_eq!(fs::read(root.join("registry.json")).unwrap(), before);
        assert!(
            list_family_workspaces_path(&root)
                .unwrap()
                .diagnostics
                .is_empty()
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_registered_identity_and_stale_save() {
        let root = fixture();
        create_family_workspace_path(
            &root,
            CreateFamilyWorkspaceRequest {
                prompt_id: "MP-ECOM-DRESSES-001".into(),
                display_name: "连衣裙".into(),
                creation_mode: "codex".into(),
                chinese_body: None,
                english_body: None,
                tags: Vec::new(),
                responsibility_templates: Vec::new(),
            },
        )
        .unwrap();
        let content =
            read_family_workspace_draft_path(&root, "MP-ECOM-DRESSES-001", "zh-CN").unwrap();
        let error = save_family_workspace_draft_path(
            &root,
            "MP-ECOM-DRESSES-001",
            "zh-CN",
            "change",
            "0",
            &content.workspace_sha256,
        )
        .unwrap_err();
        assert!(error.starts_with("外部修改冲突："));
        fs::write(root.join("registry.json"), r#"{"schema_version":1,"repository_id":"FR-META-PROMPT","updated_at":"2026-08-28","prompt_families":[{"prompt_id":"MP-ECOM-DRESSES-001"}],"cases":[],"runs":[],"comparisons":[]}"#).unwrap();
        assert!(
            read_family_workspace_draft_path(&root, "MP-ECOM-DRESSES-001", "zh-CN")
                .unwrap_err()
                .contains("已正式登记")
        );
        let _ = fs::remove_dir_all(root);
    }
}
