use crate::{
    error::CommandError, indexer::resolve_registered_path, repository::validate_repository_path,
    resource_current,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const MANAGEMENT_SCHEMA: &str = "../../schemas/yuancipu/management-annotations.schema.json";

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionManagementDraft {
    display_name: String,
    notes: String,
    satisfaction_grade: Option<String>,
    iteration_summary: IterationSummary,
    #[serde(default)]
    usage_guide: Option<crate::usage_guide::UsageGuide>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyManagementDraft {
    display_name: String,
    notes: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct IterationSummary {
    reason: String,
    #[serde(alias = "solvedIssues")]
    solved_issues: Vec<String>,
    #[serde(alias = "remainingIssues")]
    remaining_issues: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IterationSummaryResult {
    reason: String,
    solved_issues: Vec<String>,
    remaining_issues: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagementSaveResult {
    prompt_id: String,
    version: String,
    updated_at: String,
    display_name: String,
    notes: String,
    satisfaction_grade: Option<String>,
    iteration_summary: IterationSummaryResult,
    usage_guide: Option<crate::usage_guide::UsageGuide>,
    usage_guide_source: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyManagementSaveResult {
    prompt_id: String,
    updated_at: String,
    display_name: String,
    notes: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagementLinkResult {
    prompt_id: String,
    version: Option<String>,
    updated_at: String,
    representative_run: Option<String>,
    cover_mode: String,
    cover_run_id: Option<String>,
    cover_image: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagementVisibilityResult {
    prompt_id: String,
    version: String,
    updated_at: String,
    visibility: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageWorkflowResult {
    prompt_id: String,
    version: String,
    stable_reference: String,
    content_type: String,
    lifecycle_status: String,
    master_language: String,
    secondary_language: String,
    secondary_state: String,
    semantic_review: String,
    publish_blocked: bool,
    blockers: Vec<String>,
    can_change: bool,
    manifest_sha256: String,
    management_sha256: Option<String>,
    management_updated_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalHistoryPreflight {
    ready: bool,
    head: Option<String>,
    branch: Option<String>,
    #[serde(alias = "target_files")]
    target_files: Vec<String>,
    #[serde(alias = "unrelated_changes_present")]
    unrelated_changes_present: bool,
    #[serde(alias = "unrelated_change_count")]
    unrelated_change_count: usize,
    blockers: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendationPreflight {
    prompt_id: String,
    version: String,
    stable_reference: String,
    content_type: String,
    lifecycle_status: String,
    previous_recommended_version: Option<String>,
    already_recommended: bool,
    can_execute: bool,
    blockers: Vec<String>,
    warnings: Vec<String>,
    changed_files: Vec<String>,
    registry_sha256: String,
    management_sha256: Option<String>,
    management_updated_at: Option<String>,
    local_history: LocalHistoryPreflight,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendationResult {
    prompt_id: String,
    version: String,
    previous_recommended_version: Option<String>,
    lifecycle_status: String,
    warnings: Vec<String>,
    changed_files: Vec<String>,
    management_updated_at: String,
    history_commit: String,
    history_files: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicationCheck {
    id: String,
    label: String,
    state: String,
    detail: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicationPreflight {
    prompt_id: String,
    version: String,
    stable_reference: String,
    content_type: String,
    lifecycle_status: String,
    already_released: bool,
    can_publish: bool,
    requires_evidence_confirmation: bool,
    registered_run_count: usize,
    blockers: Vec<String>,
    warnings: Vec<String>,
    checks: Vec<PublicationCheck>,
    changed_files: Vec<String>,
    current_recommended_version: Option<String>,
    next_latest_release: Option<String>,
    next_latest_draft: Option<String>,
    registry_sha256: String,
    manifest_sha256: String,
    management_sha256: Option<String>,
    local_history: LocalHistoryPreflight,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicationResult {
    prompt_id: String,
    version: String,
    stable_reference: String,
    content_type: String,
    previous_status: String,
    latest_release: Option<String>,
    latest_draft: Option<String>,
    recommended_version: Option<String>,
    evidence_override_used: bool,
    changed_files: Vec<String>,
    history_commit: String,
    history_files: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RegistryDocument {
    prompt_families: Vec<RegistryFamily>,
    #[serde(default)]
    evaluation_runs: Vec<RegistryRun>,
}

#[derive(Debug, Deserialize)]
struct RegistryFamily {
    prompt_id: String,
    title: BTreeMap<String, String>,
    path: String,
    recommended_version: Option<String>,
    latest_release: Option<String>,
    latest_draft: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    versions: Vec<RegistryVersion>,
}

#[derive(Debug, Deserialize)]
struct RegistryVersion {
    version: String,
    status: String,
    manifest: String,
}

#[derive(Debug, Deserialize)]
struct RegistryRun {
    run_id: String,
    prompt_reference: String,
    contact_sheet: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ManagementDocument {
    #[serde(rename = "$schema")]
    schema: String,
    schema_version: u64,
    prompt_id: String,
    updated_at: String,
    family: ManagementFamily,
    versions: BTreeMap<String, ManagementVersion>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ManagementFamily {
    display_name: String,
    notes: String,
    recommended_version: Option<String>,
    cover: ManagementCover,
    tags: Vec<String>,
    reference_role_templates: Vec<Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ManagementCover {
    mode: String,
    run_id: Option<String>,
    image_path: Option<String>,
    updated_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ManagementVersion {
    content_type: String,
    display_name: String,
    notes: String,
    satisfaction_grade: Option<String>,
    iteration_summary: IterationSummary,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    usage_guide: Option<crate::usage_guide::UsageGuide>,
    representative_run: Option<String>,
    visibility: String,
    language_workflow: LanguageWorkflow,
    updated_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct LanguageWorkflow {
    master_language: String,
    secondary_languages: BTreeMap<String, String>,
    semantic_review: String,
}

struct ManagementContext {
    root: PathBuf,
    target: PathBuf,
    now: String,
    family: RegistryFamily,
    runs: Vec<RegistryRun>,
    document: ManagementDocument,
}

struct LanguageWorkflowContext {
    root: PathBuf,
    manifest_path: PathBuf,
    lifecycle_status: String,
    manifest: Value,
    document: ManagementDocument,
    now: String,
    manifest_sha256: String,
    management_sha256: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReferenceRoleTemplateDraft {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub required_by_default: bool,
}

#[tauri::command]
pub async fn read_recommendation_preflight(
    repository_path: String,
    prompt_id: String,
    version: String,
) -> Result<RecommendationPreflight, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        read_recommendation_preflight_path(Path::new(&repository_path), &prompt_id, &version)
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "recommendation_read_failed",
            format!("推荐版本预检任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| CommandError::new("recommendation_read_failed", message, true))
}

#[tauri::command]
pub async fn set_recommended_version(
    repository_path: String,
    prompt_id: String,
    version: String,
    expected_registry_sha256: String,
    expected_management_sha256: String,
    expected_git_head: String,
    confirmed: bool,
) -> Result<RecommendationResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        set_recommended_version_path(
            Path::new(&repository_path),
            &prompt_id,
            &version,
            &expected_registry_sha256,
            &expected_management_sha256,
            &expected_git_head,
            confirmed,
        )
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "recommendation_save_failed",
            format!("推荐版本保存任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| {
        let code = if message.starts_with("推荐版本上下文已被外部修改") {
            "recommendation_conflict"
        } else {
            "recommendation_save_failed"
        };
        CommandError::new(code, message, true)
    })
}

#[tauri::command]
pub async fn read_publication_preflight(
    repository_path: String,
    prompt_id: String,
    version: String,
) -> Result<PublicationPreflight, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        read_publication_preflight_path(Path::new(&repository_path), &prompt_id, &version)
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "publication_read_failed",
            format!("发布预检任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| CommandError::new("publication_read_failed", message, true))
}

#[tauri::command]
pub async fn publish_version(
    repository_path: String,
    prompt_id: String,
    version: String,
    expected_registry_sha256: String,
    expected_manifest_sha256: String,
    expected_management_sha256: String,
    expected_git_head: String,
    confirmed: bool,
    allow_insufficient_evidence: bool,
) -> Result<PublicationResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        publish_version_path(
            Path::new(&repository_path),
            &prompt_id,
            &version,
            &expected_registry_sha256,
            &expected_manifest_sha256,
            &expected_management_sha256,
            &expected_git_head,
            confirmed,
            allow_insufficient_evidence,
        )
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "publication_save_failed",
            format!("发布任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| {
        let code = if message.starts_with("发布上下文已被外部修改") {
            "publication_conflict"
        } else {
            "publication_save_failed"
        };
        CommandError::new(code, message, true)
    })
}

#[tauri::command]
pub async fn save_family_management_annotations(
    repository_path: String,
    prompt_id: String,
    expected_updated_at: Option<String>,
    draft: FamilyManagementDraft,
) -> Result<FamilyManagementSaveResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        save_family_management_path(
            Path::new(&repository_path),
            &prompt_id,
            expected_updated_at.as_deref(),
            draft,
        )
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "family_management_save_failed",
            format!("家族管理信息保存任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| {
        let code = if message.starts_with("管理注释已被外部修改") {
            "management_conflict"
        } else {
            "family_management_save_failed"
        };
        CommandError::new(code, message, true)
    })
}

#[tauri::command]
pub async fn save_version_management_annotations(
    repository_path: String,
    prompt_id: String,
    version: String,
    expected_updated_at: Option<String>,
    draft: VersionManagementDraft,
) -> Result<ManagementSaveResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        save_version_management_path(
            Path::new(&repository_path),
            &prompt_id,
            &version,
            expected_updated_at.as_deref(),
            draft,
        )
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "management_save_failed",
            format!("管理注释保存任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| {
        let code = if message.starts_with("管理注释已被外部修改") {
            "management_conflict"
        } else {
            "management_save_failed"
        };
        CommandError::new(code, message, true)
    })
}

#[tauri::command]
pub async fn set_version_representative_run(
    repository_path: String,
    prompt_id: String,
    version: String,
    run_id: Option<String>,
    expected_updated_at: Option<String>,
) -> Result<ManagementLinkResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        set_version_representative_run_path(
            Path::new(&repository_path),
            &prompt_id,
            &version,
            run_id.as_deref(),
            expected_updated_at.as_deref(),
        )
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "management_save_failed",
            format!("代表 Run 保存任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(management_command_error)
}

#[tauri::command]
pub async fn set_family_cover_run(
    repository_path: String,
    prompt_id: String,
    run_id: Option<String>,
    expected_updated_at: Option<String>,
) -> Result<ManagementLinkResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        set_family_cover_run_path(
            Path::new(&repository_path),
            &prompt_id,
            run_id.as_deref(),
            expected_updated_at.as_deref(),
        )
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "management_save_failed",
            format!("家族封面保存任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(management_command_error)
}

#[tauri::command]
pub async fn set_version_visibility(
    repository_path: String,
    prompt_id: String,
    version: String,
    visibility: String,
    expected_updated_at: Option<String>,
) -> Result<ManagementVisibilityResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        set_version_visibility_path(
            Path::new(&repository_path),
            &prompt_id,
            &version,
            &visibility,
            expected_updated_at.as_deref(),
        )
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "management_save_failed",
            format!("版本可见性保存任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(management_command_error)
}

#[tauri::command]
pub async fn read_version_language_workflow(
    repository_path: String,
    prompt_id: String,
    version: String,
) -> Result<LanguageWorkflowResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let context =
            load_language_workflow_context(Path::new(&repository_path), &prompt_id, &version)?;
        language_workflow_result(&context, &prompt_id, &version)
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "language_workflow_read_failed",
            format!("语言状态读取任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| CommandError::new("language_workflow_read_failed", message, true))
}

#[tauri::command]
pub async fn set_version_language_workflow(
    repository_path: String,
    prompt_id: String,
    version: String,
    action: String,
    confirm_semantic_equivalence: bool,
    expected_manifest_sha256: String,
    expected_management_sha256: Option<String>,
) -> Result<LanguageWorkflowResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        set_version_language_workflow_path(
            Path::new(&repository_path),
            &prompt_id,
            &version,
            &action,
            confirm_semantic_equivalence,
            &expected_manifest_sha256,
            expected_management_sha256.as_deref(),
        )
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "language_workflow_save_failed",
            format!("语言状态保存任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| {
        let code = if message.starts_with("语言状态已被外部修改") {
            "language_workflow_conflict"
        } else {
            "language_workflow_save_failed"
        };
        CommandError::new(code, message, true)
    })
}

fn load_language_workflow_context(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
) -> Result<LanguageWorkflowContext, String> {
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry: RegistryDocument = read_json(&root.join("registry.json"), "registry.json")?;
    let family = registry
        .prompt_families
        .into_iter()
        .find(|item| item.prompt_id == prompt_id)
        .ok_or_else(|| format!("未登记 Prompt 家族：{prompt_id}"))?;
    let registered = family
        .versions
        .iter()
        .find(|item| item.version == version)
        .ok_or_else(|| format!("未登记版本：{prompt_id}@{version}"))?;
    let manifest_path = resolve_registered_path(&root, &registered.manifest)?;
    let manifest: Value = read_json(&manifest_path, "版本 Manifest")?;
    if manifest.get("prompt_id").and_then(Value::as_str) != Some(prompt_id)
        || manifest.get("version").and_then(Value::as_str) != Some(version)
    {
        return Err(format!(
            "Manifest 身份与注册表不一致：{prompt_id}@{version}"
        ));
    }
    if manifest.get("status").and_then(Value::as_str) != Some(registered.status.as_str()) {
        return Err(format!(
            "Manifest 与注册表生命周期不一致：{prompt_id}@{version}"
        ));
    }
    let family_path = resolve_registered_path(&root, &family.path)?;
    let management_target = family_path.join("management.json");
    let management_sha256 = if management_target.is_file() {
        Some(sha256_file_hex(&management_target)?)
    } else {
        None
    };
    let now = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|error| format!("无法生成语言状态时间：{error}"))?;
    let document = if management_target.is_file() {
        let existing: ManagementDocument = read_json(&management_target, "management.json")?;
        if existing.prompt_id != prompt_id {
            return Err("management.json 的家族身份不一致。".into());
        }
        existing
    } else {
        default_document(&root, &family, &now)?
    };
    if document.family.recommended_version != family.recommended_version {
        return Err("management.json 的推荐版本镜像与 registry.json 不一致；请先诊断修复。".into());
    }
    if !document.versions.contains_key(version) {
        return Err(format!(
            "management.json 缺少已登记版本：{prompt_id}@{version}"
        ));
    }
    Ok(LanguageWorkflowContext {
        root,
        manifest_path: manifest_path.clone(),
        lifecycle_status: registered.status.clone(),
        manifest,
        document,
        now,
        manifest_sha256: sha256_file_hex(&manifest_path)?,
        management_sha256,
    })
}

fn language_workflow_result(
    context: &LanguageWorkflowContext,
    prompt_id: &str,
    version: &str,
) -> Result<LanguageWorkflowResult, String> {
    let annotation = context
        .document
        .versions
        .get(version)
        .ok_or_else(|| format!("management.json 缺少已登记版本：{prompt_id}@{version}"))?;
    let content_type = context
        .manifest
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("prompt");
    if annotation.content_type != content_type {
        return Err(format!(
            "Manifest 与管理注释内容类型不一致：{prompt_id}@{version}"
        ));
    }
    let (master_language, secondary_language) = if content_type == "skill" {
        ("en-US", "zh-CN")
    } else {
        ("zh-CN", "en-US")
    };
    let secondary_state = annotation
        .language_workflow
        .secondary_languages
        .get(secondary_language)
        .cloned()
        .unwrap_or_else(|| "pending_sync".into());
    let semantic_review = annotation.language_workflow.semantic_review.clone();
    let mut blockers = Vec::new();
    if annotation.language_workflow.master_language != master_language {
        blockers.push(format!("母版语言必须是 {master_language}"));
    }
    if semantic_review != "passed" {
        blockers.push("双语语义复核尚未通过".into());
    }
    if secondary_state != "synced" {
        blockers.push(format!("{secondary_language} 尚未确认同步"));
    }
    if context.management_sha256.is_none() {
        blockers.push("管理注释尚未落盘；执行复核动作后将创建".into());
    }
    if content_type == "skill" {
        if let Err(message) =
            verify_skill_language_artifacts(&context.manifest, &context.manifest_path)
        {
            blockers.push(message);
        }
        let manifest_review = context
            .manifest
            .pointer("/release_readiness/semantic_review")
            .and_then(Value::as_str);
        if manifest_review != Some(semantic_review.as_str()) {
            blockers.push("Skill Manifest 与管理注释的语义复核状态不一致".into());
        }
        if context
            .manifest
            .pointer("/static_validation/state")
            .and_then(Value::as_str)
            != Some("passed")
        {
            blockers.push("Skill 静态校验尚未通过".into());
        }
    } else {
        if context
            .manifest
            .get("source_language")
            .and_then(Value::as_str)
            != Some("zh-CN")
        {
            blockers.push("Prompt Manifest 未声明中文为母版".into());
        }
        if let Err(message) =
            verify_prompt_language_artifacts(&context.manifest, &context.manifest_path)
        {
            blockers.push(message);
        }
        let manifest_synced = context
            .manifest
            .get("synced_languages")
            .and_then(Value::as_array)
            .is_some_and(|items| items.iter().any(|item| item.as_str() == Some("en-US")));
        if manifest_synced != (secondary_state == "synced") {
            blockers.push("Prompt Manifest 与管理注释的英文同步状态不一致".into());
        }
    }
    blockers.sort();
    blockers.dedup();
    Ok(LanguageWorkflowResult {
        prompt_id: prompt_id.into(),
        version: version.into(),
        stable_reference: format!(
            "{prompt_id}@{version}#{}",
            if content_type == "skill" {
                "skill"
            } else {
                "zh-CN"
            }
        ),
        content_type: content_type.into(),
        lifecycle_status: context.lifecycle_status.clone(),
        master_language: master_language.into(),
        secondary_language: secondary_language.into(),
        secondary_state,
        semantic_review,
        publish_blocked: !blockers.is_empty(),
        blockers,
        can_change: matches!(
            context.lifecycle_status.as_str(),
            "draft" | "release-candidate"
        ),
        manifest_sha256: context.manifest_sha256.clone(),
        management_sha256: context.management_sha256.clone(),
        management_updated_at: context
            .management_sha256
            .as_ref()
            .map(|_| context.document.updated_at.clone()),
    })
}

fn set_version_language_workflow_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    action: &str,
    confirm_semantic_equivalence: bool,
    expected_manifest_sha256: &str,
    expected_management_sha256: Option<&str>,
) -> Result<LanguageWorkflowResult, String> {
    if !matches!(action, "pending_review" | "passed" | "failed") {
        return Err("语言复核动作必须是待复核、通过或未通过。".into());
    }
    if action == "passed" && !confirm_semantic_equivalence {
        return Err("确认通过前必须明确勾选：已人工复核两种语言语义等价。".into());
    }
    if !is_sha256_hex(expected_manifest_sha256)
        || expected_management_sha256.is_some_and(|value| !is_sha256_hex(value))
    {
        return Err("语言状态并发指纹无效；请刷新后重试。".into());
    }
    let mut context = load_language_workflow_context(repository_path, prompt_id, version)?;
    if context.manifest_sha256 != expected_manifest_sha256
        || context.management_sha256.as_deref() != expected_management_sha256
    {
        return Err("语言状态已被外部修改；已暂停保存，请刷新后重新确认。".into());
    }
    if !matches!(
        context.lifecycle_status.as_str(),
        "draft" | "release-candidate"
    ) {
        return Err("只有草稿或候选发布版可以修改语言复核状态。".into());
    }
    let content_type = context
        .manifest
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("prompt")
        .to_string();
    if action == "passed" {
        if content_type == "skill" {
            verify_skill_language_artifacts(&context.manifest, &context.manifest_path)?;
        } else {
            verify_prompt_language_artifacts(&context.manifest, &context.manifest_path)?;
        }
    }
    let (master, secondary, secondary_state, semantic_state) =
        language_transition(&content_type, action)?;
    if content_type == "skill" {
        let review = context
            .manifest
            .pointer_mut("/release_readiness/semantic_review")
            .ok_or("Skill Manifest 缺少 release_readiness.semantic_review。")?;
        *review = Value::String(semantic_state.into());
    } else {
        let object = context
            .manifest
            .as_object_mut()
            .ok_or("Prompt Manifest 顶层必须是对象。")?;
        object.insert("source_language".into(), Value::String("zh-CN".into()));
        let synced = object
            .entry("synced_languages")
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or("Prompt Manifest 的 synced_languages 必须是数组。")?;
        synced.retain(|value| value.as_str() != Some("en-US"));
        if action == "passed" {
            synced.push(Value::String("en-US".into()));
        }
    }
    {
        let annotation = context
            .document
            .versions
            .get_mut(version)
            .ok_or_else(|| format!("management.json 缺少已登记版本：{prompt_id}@{version}"))?;
        if annotation.content_type != content_type {
            return Err("Manifest 与管理注释内容类型不一致。".into());
        }
        annotation.language_workflow = LanguageWorkflow {
            master_language: master.into(),
            secondary_languages: BTreeMap::from([(secondary.into(), secondary_state.into())]),
            semantic_review: semantic_state.into(),
        };
        annotation.updated_at = context.now.clone();
    }
    touch_document(&mut context.document, &context.now);
    let (manifest_candidate, management_candidate) =
        language_candidate_paths(&context.root, prompt_id)?;
    write_json(&manifest_candidate, &context.manifest)?;
    write_json(&management_candidate, &context.document)?;
    let operation = invoke_language_workflow_script(
        &context.root,
        &manifest_candidate,
        &management_candidate,
        expected_manifest_sha256,
        expected_management_sha256,
    );
    let _ = fs::remove_file(&manifest_candidate);
    let _ = fs::remove_file(&management_candidate);
    operation?;
    let saved = load_language_workflow_context(repository_path, prompt_id, version)?;
    language_workflow_result(&saved, prompt_id, version)
}

fn verify_prompt_language_artifacts(manifest: &Value, manifest_path: &Path) -> Result<(), String> {
    if manifest.get("source_language").and_then(Value::as_str) != Some("zh-CN") {
        return Err("Prompt 中文母版声明无效。".into());
    }
    for language in ["zh-CN", "en-US"] {
        let relative = manifest
            .pointer(&format!("/files/{language}"))
            .and_then(Value::as_str)
            .ok_or_else(|| format!("Prompt 缺少 {language} 文件登记。"))?;
        verify_declared_content(manifest, manifest_path, relative)?;
    }
    Ok(())
}

fn language_transition(
    content_type: &str,
    action: &str,
) -> Result<(&'static str, &'static str, &'static str, &'static str), String> {
    match (content_type, action) {
        ("skill", "pending_review") => Ok(("en-US", "zh-CN", "pending_semantic_review", "pending")),
        ("skill", "passed") => Ok(("en-US", "zh-CN", "synced", "passed")),
        ("skill", "failed") => Ok(("en-US", "zh-CN", "pending_semantic_review", "failed")),
        ("prompt", "pending_review") => {
            Ok(("zh-CN", "en-US", "pending_semantic_review", "pending"))
        }
        ("prompt", "passed") => Ok(("zh-CN", "en-US", "synced", "passed")),
        ("prompt", "failed") => Ok(("zh-CN", "en-US", "pending_sync", "failed")),
        ("prompt" | "skill", _) => Err("语言复核动作无效。".into()),
        _ => Err(format!("不支持的内容类型：{content_type}")),
    }
}

fn verify_skill_language_artifacts(manifest: &Value, manifest_path: &Path) -> Result<(), String> {
    if manifest
        .pointer("/authority/master_language")
        .and_then(Value::as_str)
        != Some("en-US")
        || manifest
            .pointer("/authority/entrypoint")
            .and_then(Value::as_str)
            != Some("SKILL.md")
        || manifest
            .pointer("/authority/review_language")
            .and_then(Value::as_str)
            != Some("zh-CN")
    {
        return Err("Skill 必须以英文 SKILL.md 为母版、中文文件为审阅版。".into());
    }
    for pointer in [
        "/package/entrypoint",
        "/package/review_file",
        "/package/source_prompt_files/zh-CN",
        "/package/source_prompt_files/en-US",
    ] {
        let relative = manifest
            .pointer(pointer)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("Skill Manifest 缺少文件登记：{pointer}"))?;
        verify_declared_content(manifest, manifest_path, relative)?;
    }
    Ok(())
}

fn verify_declared_content(
    manifest: &Value,
    manifest_path: &Path,
    relative: &str,
) -> Result<(), String> {
    let expected = manifest
        .get("content_hashes")
        .and_then(Value::as_object)
        .and_then(|hashes| hashes.get(relative))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("内容哈希未登记：{relative}"))?;
    let version_directory = manifest_path.parent().ok_or("Manifest 缺少版本目录。")?;
    let target = resolve_contained_version_file(version_directory, relative)?;
    let actual = format!("sha256:{}", sha256_file_hex(&target)?);
    if actual != expected {
        return Err(format!("内容哈希不一致：{relative}"));
    }
    Ok(())
}

fn resolve_contained_version_file(base: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path.components().any(|component| {
            matches!(
                component,
                std::path::Component::ParentDir
                    | std::path::Component::RootDir
                    | std::path::Component::Prefix(_)
            )
        })
    {
        return Err(format!("版本内容路径越界：{relative}"));
    }
    let base = base
        .canonicalize()
        .map_err(|error| format!("无法解析版本目录：{error}"))?;
    let target = base
        .join(relative_path)
        .canonicalize()
        .map_err(|error| format!("版本内容不存在：{relative}（{error}）"))?;
    if !target.starts_with(&base) || !target.is_file() {
        return Err(format!("版本内容路径越界或不是文件：{relative}"));
    }
    Ok(target)
}

fn language_candidate_paths(root: &Path, prompt_id: &str) -> Result<(PathBuf, PathBuf), String> {
    let directory = root.join(".fr-meta-prompt/yuancipu/temp/language-workflow");
    fs::create_dir_all(&directory).map_err(|error| format!("无法创建语言状态临时目录：{error}"))?;
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("系统时间无效：{error}"))?
        .as_nanos();
    let prefix = format!("{prompt_id}-{}-{unique}", std::process::id());
    Ok((
        directory.join(format!("{prefix}-manifest.json")),
        directory.join(format!("{prefix}-management.json")),
    ))
}

fn invoke_language_workflow_script(
    root: &Path,
    manifest_candidate: &Path,
    management_candidate: &Path,
    expected_manifest_sha256: &str,
    expected_management_sha256: Option<&str>,
) -> Result<(), String> {
    let script = root.join("scripts/Set-YuancipuLanguageWorkflow.ps1");
    if !script.is_file() {
        return Err("语言状态写入脚本不存在。".into());
    }
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(powershell_compatible_path(&script))
        .arg("-ManifestCandidatePath")
        .arg(powershell_compatible_path(manifest_candidate))
        .arg("-ManagementCandidatePath")
        .arg(powershell_compatible_path(management_candidate))
        .arg("-ExpectedManifestSha256")
        .arg(expected_manifest_sha256)
        .arg("-ExpectedManagementSha256")
        .arg(expected_management_sha256.unwrap_or("missing"))
        .arg("-RepositoryRoot")
        .arg(powershell_compatible_path(root));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .map_err(|error| format!("无法启动语言状态校验脚本：{error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Err(format!(
        "语言状态未保存，事务已回滚：{}",
        if stderr.is_empty() { stdout } else { stderr }
    ))
}

fn powershell_compatible_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let value = path.to_string_lossy();
        if let Some(rest) = value.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = value.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    path.to_path_buf()
}

fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|error| format!("无法读取文件指纹：{error}"))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_git_object_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn read_local_history_preflight(
    root: &Path,
    prompt_id: &str,
    version: &str,
    operation: &str,
) -> LocalHistoryPreflight {
    let blocked = |message: String| LocalHistoryPreflight {
        ready: false,
        head: None,
        branch: None,
        target_files: Vec::new(),
        unrelated_changes_present: false,
        unrelated_change_count: 0,
        blockers: vec![message],
    };
    let script = root.join("scripts/New-YuancipuLocalHistory.ps1");
    if !script.is_file() {
        return blocked("本地历史固定脚本不存在。".into());
    }
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(powershell_compatible_path(&script))
        .arg("-Operation")
        .arg(operation)
        .arg("-Mode")
        .arg("Preflight")
        .arg("-PromptId")
        .arg(prompt_id)
        .arg("-Version")
        .arg(version)
        .arg("-RepositoryRoot")
        .arg(powershell_compatible_path(root));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = match command.output() {
        Ok(output) => output,
        Err(error) => return blocked(format!("无法启动本地历史预检：{error}")),
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return blocked(format!(
            "本地历史预检失败：{}",
            if stderr.is_empty() { stdout } else { stderr }
        ));
    }
    match serde_json::from_slice::<LocalHistoryPreflight>(&output.stdout) {
        Ok(result) => result,
        Err(error) => blocked(format!("本地历史预检返回无法解析：{error}")),
    }
}

fn parse_history_commit(output: &str) -> Result<String, String> {
    output
        .lines()
        .rev()
        .find_map(|line| line.trim().strip_prefix("YUANCIPU_HISTORY_COMMIT="))
        .filter(|value| is_git_object_id(value))
        .map(str::to_lowercase)
        .ok_or_else(|| "关键状态写入成功但缺少可核验的本地历史提交 ID。".into())
}

fn save_family_management_path(
    repository_path: &Path,
    prompt_id: &str,
    expected_updated_at: Option<&str>,
    draft: FamilyManagementDraft,
) -> Result<FamilyManagementSaveResult, String> {
    validate_family_draft(&draft)?;
    let mut context = load_management_context(repository_path, prompt_id, expected_updated_at)?;
    context.document.family.display_name = draft.display_name.trim().to_string();
    context.document.family.notes = draft.notes.trim().to_string();
    touch_document(&mut context.document, &context.now);
    let saved = persist_document(&context.root, &context.target, prompt_id, &context.document)?;
    Ok(FamilyManagementSaveResult {
        prompt_id: prompt_id.into(),
        updated_at: saved.updated_at,
        display_name: saved.family.display_name,
        notes: saved.family.notes,
    })
}

fn save_version_management_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    expected_updated_at: Option<&str>,
    draft: VersionManagementDraft,
) -> Result<ManagementSaveResult, String> {
    validate_draft(&draft)?;
    let mut context = load_management_context(repository_path, prompt_id, expected_updated_at)?;
    let annotation = context
        .document
        .versions
        .get_mut(version)
        .ok_or_else(|| format!("管理注释缺少已登记版本：{prompt_id}@{version}"))?;
    annotation.display_name = draft.display_name.trim().to_string();
    annotation.notes = draft.notes.trim().to_string();
    annotation.satisfaction_grade = draft.satisfaction_grade.clone();
    annotation.iteration_summary = normalize_summary(draft.iteration_summary.clone());
    annotation.usage_guide = draft.usage_guide.map(crate::usage_guide::UsageGuide::normalized);
    annotation.updated_at = context.now.clone();
    touch_document(&mut context.document, &context.now);
    let saved = persist_document(&context.root, &context.target, prompt_id, &context.document)?;
    let saved_version = saved
        .versions
        .get(version)
        .ok_or("保存后找不到目标版本管理注释。")?;
    let registered = context.family.versions.iter().find(|item| item.version == version)
        .ok_or("目标版本未登记。")?;
    let manifest: Value = read_json(&resolve_registered_path(&context.root, &registered.manifest)?, "Manifest")?;
    let (usage_guide, usage_guide_source) = crate::usage_guide::resolve(&manifest, saved_version.usage_guide.as_ref());
    Ok(ManagementSaveResult {
        prompt_id: prompt_id.into(),
        version: version.into(),
        updated_at: saved.updated_at,
        display_name: saved_version.display_name.clone(),
        notes: saved_version.notes.clone(),
        satisfaction_grade: saved_version.satisfaction_grade.clone(),
        usage_guide,
        usage_guide_source,
        iteration_summary: IterationSummaryResult {
            reason: saved_version.iteration_summary.reason.clone(),
            solved_issues: saved_version.iteration_summary.solved_issues.clone(),
            remaining_issues: saved_version.iteration_summary.remaining_issues.clone(),
        },
    })
}

fn set_version_representative_run_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    run_id: Option<&str>,
    expected_updated_at: Option<&str>,
) -> Result<ManagementLinkResult, String> {
    let mut context = load_management_context(repository_path, prompt_id, expected_updated_at)?;
    if !context.document.versions.contains_key(version) {
        return Err(format!("管理注释缺少已登记版本：{prompt_id}@{version}"));
    }
    if let Some(run_id) = run_id {
        let run = context
            .runs
            .iter()
            .find(|run| run.run_id == run_id)
            .ok_or_else(|| format!("未登记 Run：{run_id}"))?;
        let expected = format!("{prompt_id}@{version}#");
        if !run.prompt_reference.starts_with(&expected) {
            return Err(format!("Run 不属于目标版本：{run_id}"));
        }
    }
    let annotation = context
        .document
        .versions
        .get_mut(version)
        .expect("version checked");
    annotation.representative_run = run_id.map(str::to_string);
    annotation.updated_at = context.now.clone();
    touch_document(&mut context.document, &context.now);
    let saved = persist_document(&context.root, &context.target, prompt_id, &context.document)?;
    link_result(prompt_id, Some(version), &saved)
}

fn set_family_cover_run_path(
    repository_path: &Path,
    prompt_id: &str,
    run_id: Option<&str>,
    expected_updated_at: Option<&str>,
) -> Result<ManagementLinkResult, String> {
    let mut context = load_management_context(repository_path, prompt_id, expected_updated_at)?;
    let (mode, saved_run, image) = if let Some(run_id) = run_id {
        let run = context
            .runs
            .iter()
            .find(|run| run.run_id == run_id)
            .ok_or_else(|| format!("未登记 Run：{run_id}"))?;
        if !run.prompt_reference.starts_with(&format!("{prompt_id}@")) {
            return Err(format!("Run 不属于目标家族：{run_id}"));
        }
        let contact_sheet = run
            .contact_sheet
            .as_deref()
            .ok_or_else(|| format!("Run 没有登记九宫格，不能设为家族封面：{run_id}"))?;
        let image_path = resolve_registered_path(&context.root, contact_sheet)?;
        if !image_path.is_file() {
            return Err(format!("Run 九宫格不存在：{contact_sheet}"));
        }
        (
            "manual".to_string(),
            Some(run_id.to_string()),
            Some(contact_sheet.to_string()),
        )
    } else {
        ("auto".to_string(), None, None)
    };
    context.document.family.cover = ManagementCover {
        mode,
        run_id: saved_run,
        image_path: image,
        updated_at: context.now.clone(),
    };
    touch_document(&mut context.document, &context.now);
    let saved = persist_document(&context.root, &context.target, prompt_id, &context.document)?;
    link_result(prompt_id, None, &saved)
}

fn set_version_visibility_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    visibility: &str,
    expected_updated_at: Option<&str>,
) -> Result<ManagementVisibilityResult, String> {
    let mut context = load_management_context(repository_path, prompt_id, expected_updated_at)?;
    validate_visibility_change(&context.family, version, visibility)?;
    let annotation = context
        .document
        .versions
        .get_mut(version)
        .ok_or_else(|| format!("管理注释缺少已登记版本：{prompt_id}@{version}"))?;
    annotation.visibility = visibility.into();
    annotation.updated_at = context.now.clone();
    touch_document(&mut context.document, &context.now);
    let saved = persist_document(&context.root, &context.target, prompt_id, &context.document)?;
    let saved_version = saved
        .versions
        .get(version)
        .ok_or("保存后找不到目标版本管理注释。")?;
    Ok(ManagementVisibilityResult {
        prompt_id: prompt_id.into(),
        version: version.into(),
        updated_at: saved.updated_at,
        visibility: saved_version.visibility.clone(),
    })
}

pub(crate) fn add_family_reference_role_templates_path(
    repository_path: &Path,
    prompt_id: &str,
    expected_updated_at: Option<&str>,
    templates: &[ReferenceRoleTemplateDraft],
) -> Result<Option<String>, String> {
    if templates.is_empty() {
        return Ok(None);
    }
    let mut context = load_management_context(repository_path, prompt_id, expected_updated_at)?;
    let mut changed = false;
    for template in templates {
        if template.id.len() < 2
            || template.id.len() > 64
            || !template
                .id
                .starts_with(|character: char| character.is_ascii_lowercase())
            || !template.id.chars().all(|character| {
                character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
            })
        {
            return Err(format!("默认参考职责 ID 无效：{}", template.id));
        }
        let display_name = template.display_name.trim();
        if display_name.is_empty()
            || display_name.chars().count() > 80
            || template.description.chars().count() > 1000
        {
            return Err(format!("默认参考职责名称或说明超出限制：{}", template.id));
        }
        if context
            .document
            .family
            .reference_role_templates
            .iter()
            .any(|value| value.get("id").and_then(Value::as_str) == Some(template.id.as_str()))
        {
            continue;
        }
        let sort_order = context.document.family.reference_role_templates.len() * 10 + 10;
        context
            .document
            .family
            .reference_role_templates
            .push(serde_json::json!({
                "id": template.id,
                "display_name": display_name,
                "description": template.description.trim(),
                "required_by_default": template.required_by_default,
                "sort_order": sort_order,
            }));
        changed = true;
    }
    if !changed {
        return Ok(None);
    }
    touch_document(&mut context.document, &context.now);
    let saved = persist_document(&context.root, &context.target, prompt_id, &context.document)?;
    Ok(Some(saved.updated_at))
}

fn load_management_context(
    repository_path: &Path,
    prompt_id: &str,
    expected_updated_at: Option<&str>,
) -> Result<ManagementContext, String> {
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry: RegistryDocument = read_json(&root.join("registry.json"), "registry.json")?;
    let family = registry
        .prompt_families
        .into_iter()
        .find(|item| item.prompt_id == prompt_id)
        .ok_or_else(|| format!("未登记 Prompt 家族：{prompt_id}"))?;
    let target = resolve_registered_path(&root, &family.path)?.join("management.json");
    let now = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|error| format!("无法生成管理注释时间：{error}"))?;
    let mut document = if target.is_file() {
        let existing: ManagementDocument = read_json(&target, "management.json")?;
        if existing.prompt_id != prompt_id {
            return Err("management.json 的家族身份不一致。".into());
        }
        ensure_expected_timestamp(Some(existing.updated_at.as_str()), expected_updated_at)?;
        existing
    } else {
        ensure_expected_timestamp(None, expected_updated_at)?;
        default_document(&root, &family, &now)?
    };
    ensure_registered_versions(&root, &family, &mut document, &now)?;
    if document.family.recommended_version != family.recommended_version {
        return Err("management.json 的推荐版本镜像与 registry.json 不一致；请先诊断修复。".into());
    }
    Ok(ManagementContext {
        root,
        target,
        now,
        family,
        runs: registry.evaluation_runs,
        document,
    })
}

fn touch_document(document: &mut ManagementDocument, now: &str) {
    document.schema = MANAGEMENT_SCHEMA.into();
    document.schema_version = 1;
    document.updated_at = now.into();
}

fn persist_document(
    root: &Path,
    target: &Path,
    prompt_id: &str,
    document: &ManagementDocument,
) -> Result<ManagementDocument, String> {
    let candidate = candidate_path(root, prompt_id)?;
    write_json(&candidate, document)?;
    let operation = invoke_management_script(root, &candidate);
    let _ = fs::remove_file(&candidate);
    operation?;
    read_json(target, "已保存的 management.json")
}

fn link_result(
    prompt_id: &str,
    version: Option<&str>,
    saved: &ManagementDocument,
) -> Result<ManagementLinkResult, String> {
    let representative_run = version
        .and_then(|value| saved.versions.get(value))
        .and_then(|item| item.representative_run.clone());
    Ok(ManagementLinkResult {
        prompt_id: prompt_id.into(),
        version: version.map(str::to_string),
        updated_at: saved.updated_at.clone(),
        representative_run,
        cover_mode: saved.family.cover.mode.clone(),
        cover_run_id: saved.family.cover.run_id.clone(),
        cover_image: saved.family.cover.image_path.clone(),
    })
}

fn management_command_error(message: String) -> CommandError {
    let code = if message.starts_with("管理注释已被外部修改") {
        "management_conflict"
    } else {
        "management_save_failed"
    };
    CommandError::new(code, message, true)
}

fn validate_visibility_change(
    family: &RegistryFamily,
    version: &str,
    visibility: &str,
) -> Result<(), String> {
    if !matches!(visibility, "visible" | "hidden" | "archived") {
        return Err("可见性必须是正常显示、隐藏或归档。".into());
    }
    if !family.versions.iter().any(|item| item.version == version) {
        return Err(format!("未登记版本：{}@{version}", family.prompt_id));
    }
    if visibility == "visible" {
        return Ok(());
    }
    let anchors = [
        (family.recommended_version.as_deref(), "推荐版本"),
        (family.latest_release.as_deref(), "最新正式版"),
        (family.latest_draft.as_deref(), "当前草稿"),
    ];
    if let Some((_, label)) = anchors
        .into_iter()
        .find(|(value, _)| *value == Some(version))
    {
        return Err(format!(
            "{label}不能直接隐藏或归档；请先把对应指针调整到其他版本。"
        ));
    }
    Ok(())
}

fn ensure_registered_versions(
    root: &Path,
    family: &RegistryFamily,
    document: &mut ManagementDocument,
    now: &str,
) -> Result<(), String> {
    for registered in &family.versions {
        if document.versions.contains_key(&registered.version) {
            continue;
        }
        let manifest_path = resolve_registered_path(root, &registered.manifest)?;
        let manifest: Value = read_json(&manifest_path, "版本 Manifest")?;
        if manifest.get("prompt_id").and_then(Value::as_str) != Some(family.prompt_id.as_str())
            || manifest.get("version").and_then(Value::as_str) != Some(registered.version.as_str())
        {
            return Err(format!(
                "Manifest 身份与注册表不一致：{}@{}",
                family.prompt_id, registered.version
            ));
        }
        let content_type = manifest
            .get("content_type")
            .and_then(Value::as_str)
            .unwrap_or("prompt");
        if !matches!(content_type, "prompt" | "skill") {
            return Err(format!("不支持的内容类型：{content_type}"));
        }
        document.versions.insert(
            registered.version.clone(),
            default_version(&manifest, content_type, &registered.status, now),
        );
    }
    Ok(())
}

fn default_document(
    root: &Path,
    family: &RegistryFamily,
    now: &str,
) -> Result<ManagementDocument, String> {
    let mut versions = BTreeMap::new();
    for registered in &family.versions {
        let manifest_path = resolve_registered_path(root, &registered.manifest)?;
        let manifest: Value = read_json(&manifest_path, "版本 Manifest")?;
        if manifest.get("prompt_id").and_then(Value::as_str) != Some(family.prompt_id.as_str())
            || manifest.get("version").and_then(Value::as_str) != Some(registered.version.as_str())
        {
            return Err(format!(
                "Manifest 身份与注册表不一致：{}@{}",
                family.prompt_id, registered.version
            ));
        }
        let content_type = manifest
            .get("content_type")
            .and_then(Value::as_str)
            .unwrap_or("prompt")
            .to_string();
        if !matches!(content_type.as_str(), "prompt" | "skill") {
            return Err(format!("不支持的内容类型：{content_type}"));
        }
        versions.insert(
            registered.version.clone(),
            default_version(&manifest, &content_type, &registered.status, now),
        );
    }
    Ok(ManagementDocument {
        schema: MANAGEMENT_SCHEMA.into(),
        schema_version: 1,
        prompt_id: family.prompt_id.clone(),
        updated_at: now.into(),
        family: ManagementFamily {
            display_name: family
                .title
                .get("zh-CN")
                .cloned()
                .unwrap_or_else(|| family.prompt_id.clone()),
            notes: String::new(),
            recommended_version: family.recommended_version.clone(),
            cover: ManagementCover {
                mode: "auto".into(),
                run_id: None,
                image_path: None,
                updated_at: now.into(),
            },
            tags: family.tags.clone(),
            reference_role_templates: Vec::new(),
        },
        versions,
    })
}

fn default_version(
    manifest: &Value,
    content_type: &str,
    status: &str,
    now: &str,
) -> ManagementVersion {
    let released = status == "released";
    let historical_summary = manifest
        .get("change_summary")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Existing released version imported from its registered Manifest.");
    let recorded_summary = manifest_iteration_summary(manifest);
    let (master_language, secondary_language, secondary_status) = if content_type == "skill" {
        (
            "en-US",
            "zh-CN",
            if released {
                "synced"
            } else {
                "pending_semantic_review"
            },
        )
    } else {
        let has_english = manifest
            .get("synced_languages")
            .and_then(Value::as_array)
            .is_some_and(|items| items.iter().any(|item| item.as_str() == Some("en-US")));
        (
            "zh-CN",
            "en-US",
            if has_english {
                "synced"
            } else {
                "pending_sync"
            },
        )
    };
    ManagementVersion {
        content_type: content_type.into(),
        display_name: String::new(),
        notes: String::new(),
        satisfaction_grade: None,
        iteration_summary: recorded_summary.unwrap_or_else(|| IterationSummary {
            reason: if released {
                historical_summary.into()
            } else {
                String::new()
            },
            solved_issues: if released {
                vec![historical_summary.into()]
            } else {
                Vec::new()
            },
            remaining_issues: Vec::new(),
        }),
        representative_run: None,
        visibility: "visible".into(),
        usage_guide: None,
        language_workflow: LanguageWorkflow {
            master_language: master_language.into(),
            secondary_languages: BTreeMap::from([(
                secondary_language.into(),
                secondary_status.into(),
            )]),
            semantic_review: if released {
                "passed".into()
            } else {
                "pending".into()
            },
        },
        updated_at: now.into(),
    }
}

fn manifest_iteration_summary(manifest: &Value) -> Option<IterationSummary> {
    let record = manifest.get("iteration_record")?.as_object()?;
    let reason = record
        .get("reason")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    let solved_issues = manifest_string_list(record.get("solved_issues"));
    let remaining_issues = manifest_string_list(record.get("remaining_issues"));
    if reason.is_empty() && solved_issues.is_empty() && remaining_issues.is_empty() {
        return None;
    }
    Some(IterationSummary {
        reason,
        solved_issues,
        remaining_issues,
    })
}

fn manifest_string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn validate_family_draft(draft: &FamilyManagementDraft) -> Result<(), String> {
    let name_length = draft.display_name.trim().chars().count();
    if name_length == 0 || name_length > 160 {
        return Err("家族显示名称必须为 1—160 个字符。".into());
    }
    if draft.notes.chars().count() > 10_000 {
        return Err("家族备注不能超过 10000 个字符。".into());
    }
    Ok(())
}

fn validate_draft(draft: &VersionManagementDraft) -> Result<(), String> {
    if let Some(guide) = &draft.usage_guide { guide.validate()?; }
    if draft.display_name.chars().count() > 160 {
        return Err("版本名称不能超过 160 个字符。".into());
    }
    if draft.notes.chars().count() > 10_000
        || draft.iteration_summary.reason.chars().count() > 10_000
    {
        return Err("备注或迭代原因不能超过 10000 个字符。".into());
    }
    if draft
        .satisfaction_grade
        .as_deref()
        .is_some_and(|grade| !matches!(grade, "C" | "B" | "A" | "S" | "SS" | "SSS"))
    {
        return Err("满意度必须是未评级、C、B、A、S、SS 或 SSS。".into());
    }
    for issue in draft
        .iteration_summary
        .solved_issues
        .iter()
        .chain(&draft.iteration_summary.remaining_issues)
    {
        let length = issue.trim().chars().count();
        if length == 0 || length > 2_000 {
            return Err("每条问题必须为 1—2000 个字符。".into());
        }
    }
    Ok(())
}

fn normalize_summary(summary: IterationSummary) -> IterationSummary {
    IterationSummary {
        reason: summary.reason.trim().to_string(),
        solved_issues: summary
            .solved_issues
            .into_iter()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .collect(),
        remaining_issues: summary
            .remaining_issues
            .into_iter()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .collect(),
    }
}

fn ensure_expected_timestamp(current: Option<&str>, expected: Option<&str>) -> Result<(), String> {
    if current == expected {
        return Ok(());
    }
    Err(if current.is_none() {
        "管理注释已被外部修改；文件已不存在，请刷新后再决定。".into()
    } else {
        "管理注释已被外部修改；已暂停保存，请刷新后比较两份内容。".into()
    })
}

fn candidate_path(root: &Path, prompt_id: &str) -> Result<PathBuf, String> {
    let directory = root.join(".fr-meta-prompt/yuancipu/temp/app-management");
    fs::create_dir_all(&directory).map_err(|error| format!("无法创建管理注释临时目录：{error}"))?;
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("系统时间无效：{error}"))?
        .as_nanos();
    Ok(directory.join(format!("{prompt_id}-{}-{unique}.json", std::process::id())))
}

fn invoke_management_script(root: &Path, candidate: &Path) -> Result<(), String> {
    let script = root.join("scripts/Set-YuancipuManagement.ps1");
    if !script.is_file() {
        return Err("管理注释写入脚本不存在。".into());
    }
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(powershell_compatible_path(&script))
        .arg("-InputPath")
        .arg(powershell_compatible_path(candidate))
        .arg("-RepositoryRoot")
        .arg(powershell_compatible_path(root));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .map_err(|error| format!("无法启动管理注释校验脚本：{error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Err(format!(
        "管理注释未保存，校验已回滚：{}",
        if stderr.is_empty() { stdout } else { stderr }
    ))
}

fn read_recommendation_preflight_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
) -> Result<RecommendationPreflight, String> {
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry_path = root.join("registry.json");
    let registry: RegistryDocument = read_json(&registry_path, "registry.json")?;
    let family = registry
        .prompt_families
        .iter()
        .find(|item| item.prompt_id == prompt_id)
        .ok_or_else(|| format!("未登记 Prompt 家族：{prompt_id}"))?;
    let registered = family
        .versions
        .iter()
        .find(|item| item.version == version)
        .ok_or_else(|| format!("未登记版本：{prompt_id}@{version}"))?;
    let manifest_path = resolve_registered_path(&root, &registered.manifest)?;
    let manifest: Value = read_json(&manifest_path, "版本 Manifest")?;
    if manifest.get("prompt_id").and_then(Value::as_str) != Some(prompt_id)
        || manifest.get("version").and_then(Value::as_str) != Some(version)
    {
        return Err("Manifest 身份与推荐目标不一致。".into());
    }
    let content_type = manifest
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("prompt");
    if !matches!(content_type, "prompt" | "skill") {
        return Err(format!("不支持的内容类型：{content_type}"));
    }
    let selector = if content_type == "skill" {
        "skill"
    } else {
        "zh-CN"
    };
    let management_path = resolve_registered_path(&root, &family.path)?.join("management.json");
    let changed_files = vec![
        "registry.json".into(),
        format!("{}/management.json", family.path.trim_end_matches('/')),
    ];
    let mut blockers = Vec::new();
    let mut warnings = Vec::new();
    let mut management_sha256 = None;
    let mut management_updated_at = None;
    if registered.status != "released" {
        warnings.push(format!(
            "目标版本当前为 {}；确认后会显示为“未发布推荐版本”，但不会自动发布。",
            registered.status
        ));
    }
    if !management_path.is_file() {
        blockers.push(
            "该家族尚无 management.json；请先在“编辑管理信息”中保存一次，再设置推荐版本。".into(),
        );
    } else {
        let management: ManagementDocument = read_json(&management_path, "management.json")?;
        if management.prompt_id != prompt_id {
            blockers.push("management.json 的家族身份与推荐目标不一致。".into());
        }
        if management.family.recommended_version != family.recommended_version {
            blockers.push(
                "management.json 的推荐版本镜像与 registry.json 不一致；请先诊断修复。".into(),
            );
        }
        match management.versions.get(version) {
            Some(item) if item.visibility == "visible" => {}
            Some(_) => blockers.push("隐藏或归档版本不能直接设为推荐版本；请先恢复显示。".into()),
            None => blockers.push("management.json 尚未包含目标版本的管理注释。".into()),
        }
        management_sha256 = Some(sha256_file_hex(&management_path)?);
        management_updated_at = Some(management.updated_at);
    }
    let local_history = read_local_history_preflight(&root, prompt_id, version, "recommendation");
    if local_history.target_files != changed_files {
        blockers.push("本地历史目标与推荐事务影响文件不一致；请运行诊断。".into());
    }
    blockers.extend(
        local_history
            .blockers
            .iter()
            .map(|item| format!("本地历史：{item}")),
    );
    if local_history.ready && local_history.unrelated_changes_present {
        warnings.push(format!(
            "工作树还有 {} 项无关改动；本次本地历史只记录两个目标文件，不会纳入其他改动。",
            local_history.unrelated_change_count
        ));
    }
    let already_recommended =
        family.recommended_version.as_deref() == Some(version) && blockers.is_empty();
    if already_recommended {
        warnings.push("该版本已经是当前推荐版本，无需重复写入。".into());
    }
    Ok(RecommendationPreflight {
        prompt_id: prompt_id.into(),
        version: version.into(),
        stable_reference: format!("{prompt_id}@{version}#{selector}"),
        content_type: content_type.into(),
        lifecycle_status: registered.status.clone(),
        previous_recommended_version: family.recommended_version.clone(),
        already_recommended,
        can_execute: blockers.is_empty() && !already_recommended,
        blockers,
        warnings,
        changed_files,
        registry_sha256: sha256_file_hex(&registry_path)?,
        management_sha256,
        management_updated_at,
        local_history,
    })
}

fn set_recommended_version_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    expected_registry_sha256: &str,
    expected_management_sha256: &str,
    expected_git_head: &str,
    confirmed: bool,
) -> Result<RecommendationResult, String> {
    if !confirmed {
        return Err("必须先明确确认推荐版本和影响文件。".into());
    }
    if !is_sha256_hex(expected_registry_sha256)
        || !is_sha256_hex(expected_management_sha256)
        || !is_git_object_id(expected_git_head)
    {
        return Err("推荐版本并发指纹无效，请刷新后重试。".into());
    }
    let root = Path::new(&validate_repository_path(repository_path)?.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    // Share the composition/resource commit lock across preflight, script writes,
    // validation and rollback. The separate read-only preflight command stays unlocked.
    let _repository_guard = resource_current::lock_repository(&root)?;
    let before = read_recommendation_preflight_path(&root, prompt_id, version)?;
    if !before.can_execute {
        return Err(if before.already_recommended {
            "目标版本已经是推荐版本，无需重复写入。".into()
        } else {
            format!("推荐版本预检未通过：{}", before.blockers.join("；"))
        });
    }
    if before.registry_sha256 != expected_registry_sha256
        || before.management_sha256.as_deref() != Some(expected_management_sha256)
        || before.local_history.head.as_deref() != Some(expected_git_head)
    {
        return Err("推荐版本上下文已被外部修改；已暂停保存，请刷新后重新确认。".into());
    }
    let history_commit = invoke_recommendation_script(
        &root,
        prompt_id,
        version,
        expected_registry_sha256,
        expected_management_sha256,
        expected_git_head,
    )?;
    let after = read_recommendation_preflight_path(&root, prompt_id, version)?;
    if !after.already_recommended || !after.blockers.is_empty() {
        return Err("推荐版本写后重读不一致；事务未形成可确认结果。".into());
    }
    Ok(RecommendationResult {
        prompt_id: prompt_id.into(),
        version: version.into(),
        previous_recommended_version: before.previous_recommended_version,
        lifecycle_status: after.lifecycle_status,
        warnings: after.warnings,
        changed_files: after.changed_files,
        management_updated_at: after
            .management_updated_at
            .ok_or_else(|| "推荐版本写后缺少管理时间。".to_string())?,
        history_commit,
        history_files: before.changed_files,
    })
}

fn invoke_recommendation_script(
    root: &Path,
    prompt_id: &str,
    version: &str,
    expected_registry_sha256: &str,
    expected_management_sha256: &str,
    expected_git_head: &str,
) -> Result<String, String> {
    let script = root.join("scripts/Set-YuancipuRecommendedVersion.ps1");
    if !script.is_file() {
        return Err("推荐版本事务脚本不存在。".into());
    }
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(powershell_compatible_path(&script))
        .arg("-PromptId")
        .arg(prompt_id)
        .arg("-Version")
        .arg(version)
        .arg("-ExpectedRegistrySha256")
        .arg(expected_registry_sha256)
        .arg("-ExpectedManagementSha256")
        .arg(expected_management_sha256)
        .arg("-ExpectedGitHead")
        .arg(expected_git_head)
        .arg("-RepositoryRoot")
        .arg(powershell_compatible_path(root));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .map_err(|error| format!("无法启动推荐版本事务脚本：{error}"))?;
    if output.status.success() {
        return parse_history_commit(&String::from_utf8_lossy(&output.stdout));
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Err(format!(
        "推荐版本未保存，校验已回滚：{}",
        if stderr.is_empty() { stdout } else { stderr }
    ))
}

fn read_publication_preflight_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
) -> Result<PublicationPreflight, String> {
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry_path = root.join("registry.json");
    let registry: RegistryDocument = read_json(&registry_path, "registry.json")?;
    let family = registry
        .prompt_families
        .iter()
        .find(|item| item.prompt_id == prompt_id)
        .ok_or_else(|| format!("未登记 Prompt 家族：{prompt_id}"))?;
    let registered = family
        .versions
        .iter()
        .find(|item| item.version == version)
        .ok_or_else(|| format!("未登记版本：{prompt_id}@{version}"))?;
    let manifest_path = resolve_registered_path(&root, &registered.manifest)?;
    let manifest: Value = read_json(&manifest_path, "版本 Manifest")?;
    let content_type = manifest
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("prompt")
        .to_string();
    let selector = if content_type == "skill" {
        "skill"
    } else {
        "zh-CN"
    };
    let stable_reference = format!("{prompt_id}@{version}#{selector}");
    let already_released =
        registered.status == "released" && text_value(&manifest, "status") == "released";
    let mut blockers = Vec::new();
    let mut warnings = Vec::new();
    let mut checks = Vec::new();

    let identity_result = if text_value(&manifest, "prompt_id") != prompt_id
        || text_value(&manifest, "version") != version
    {
        Err("Manifest 身份与发布目标不一致。".into())
    } else if text_value(&manifest, "status") != registered.status {
        Err("Manifest 与 registry 生命周期状态不一致。".into())
    } else if !matches!(
        registered.status.as_str(),
        "draft" | "release-candidate" | "released"
    ) {
        Err(format!("当前状态 {} 不能发布。", registered.status))
    } else if !matches!(content_type.as_str(), "prompt" | "skill") {
        Err(format!("不支持的内容类型：{content_type}"))
    } else {
        Ok(())
    };
    add_publication_check(
        &mut checks,
        &mut blockers,
        "identity",
        "登记身份与生命周期",
        identity_result,
    );
    if already_released {
        warnings.push("该版本已经发布，历史正文保持不可变，无需重复发布。".into());
    }

    let management_path = resolve_registered_path(&root, &family.path)?.join("management.json");
    let mut management_sha256 = None;
    let mut annotation: Option<&ManagementVersion> = None;
    let management = if management_path.is_file() {
        let document: ManagementDocument = read_json(&management_path, "management.json")?;
        management_sha256 = Some(sha256_file_hex(&management_path)?);
        Some(document)
    } else {
        None
    };
    if let Some(document) = management.as_ref() {
        let result = if document.prompt_id != prompt_id {
            Err("management.json 家族身份不一致。".into())
        } else if document.family.recommended_version != family.recommended_version {
            Err("management 推荐镜像与 registry 不一致。".into())
        } else if let Some(item) = document.versions.get(version) {
            if item.content_type != content_type {
                Err("management 内容类型与 Manifest 不一致。".into())
            } else {
                annotation = Some(item);
                Ok(())
            }
        } else {
            Err("management.json 缺少目标版本管理注释。".into())
        };
        add_publication_check(&mut checks, &mut blockers, "management", "管理镜像", result);
    } else {
        add_publication_check(
            &mut checks,
            &mut blockers,
            "management",
            "管理镜像",
            Err("发布前必须先保存 management.json。".into()),
        );
    }

    let summary_result = annotation
        .ok_or_else(|| "缺少可核验的版本管理注释。".to_string())
        .and_then(|item| {
            if item.iteration_summary.reason.trim().is_empty()
                || item.iteration_summary.solved_issues.is_empty()
            {
                Err("发布需要填写迭代原因和至少一条已解决问题。".into())
            } else {
                Ok(())
            }
        });
    add_publication_check(
        &mut checks,
        &mut blockers,
        "iteration_summary",
        "迭代总结",
        summary_result,
    );

    let language_review_result = annotation
        .ok_or_else(|| "缺少语言复核状态。".to_string())
        .and_then(|item| {
            if item.language_workflow.semantic_review == "passed" {
                Ok(())
            } else {
                Err("双语语义复核尚未通过。".into())
            }
        });
    add_publication_check(
        &mut checks,
        &mut blockers,
        "semantic_review",
        "双语语义复核",
        language_review_result,
    );

    let changelog_path = resolve_registered_path(&root, &family.path)?.join("CHANGELOG.md");
    let changelog_result = fs::read_to_string(&changelog_path)
        .map_err(|error| format!("无法读取 CHANGELOG.md：{error}"))
        .and_then(|body| {
            let bracketed = format!("## [{version}]");
            let plain = format!("## {version}");
            if body.lines().any(|line| {
                let line = line.trim_start();
                line.starts_with(&bracketed) || line.starts_with(&plain)
            }) {
                Ok(())
            } else {
                Err(format!("CHANGELOG.md 缺少 {version} 标题。"))
            }
        });
    add_publication_check(
        &mut checks,
        &mut blockers,
        "changelog",
        "Changelog",
        changelog_result,
    );

    if content_type == "prompt" {
        let prompt_result =
            verify_prompt_language_artifacts(&manifest, &manifest_path).and_then(|_| {
                let english_declared = manifest
                    .get("synced_languages")
                    .and_then(Value::as_array)
                    .is_some_and(|items| items.iter().any(|item| item.as_str() == Some("en-US")));
                let english_reviewed = annotation.is_some_and(|item| {
                    item.language_workflow
                        .secondary_languages
                        .get("en-US")
                        .is_some_and(|state| state == "synced")
                });
                if english_declared && english_reviewed {
                    Ok(())
                } else {
                    Err("Prompt 英文同步声明或管理状态未通过。".into())
                }
            });
        add_publication_check(
            &mut checks,
            &mut blockers,
            "prompt_content",
            "Prompt 双语文件与内容哈希",
            prompt_result,
        );
    } else if content_type == "skill" {
        let skill_result = verify_skill_release_package(&manifest, &manifest_path);
        add_publication_check(
            &mut checks,
            &mut blockers,
            "skill_static_gate",
            "Skill 静态安全与文件包",
            skill_result,
        );
    }

    let run_prefix = format!("{prompt_id}@{version}#");
    let registered_run_count = registry
        .evaluation_runs
        .iter()
        .filter(|run| run.prompt_reference.starts_with(&run_prefix))
        .count();
    let requires_evidence_confirmation = registered_run_count == 0;
    if requires_evidence_confirmation {
        let detail =
            "评估证据不足：目标版本没有已登记 Run；这是唯一可由用户单独确认后继续的发布风险。"
                .to_string();
        warnings.push(detail.clone());
        checks.push(PublicationCheck {
            id: "evaluation_evidence".into(),
            label: "评估证据".into(),
            state: "risk".into(),
            detail,
        });
    } else {
        checks.push(PublicationCheck {
            id: "evaluation_evidence".into(),
            label: "评估证据".into(),
            state: "passed".into(),
            detail: format!("已登记 {registered_run_count} 个 Run。"),
        });
    }

    let changed_files = vec!["registry.json".into(), registered.manifest.clone()];
    let local_history = read_local_history_preflight(&root, prompt_id, version, "publication");
    let history_result = if local_history.target_files != changed_files {
        Err("本地历史目标与发布事务影响文件不一致；请运行诊断。".into())
    } else if local_history.ready {
        Ok(())
    } else {
        Err(local_history.blockers.join("；"))
    };
    add_publication_check(
        &mut checks,
        &mut blockers,
        "local_history",
        "本地 Git 历史",
        history_result,
    );
    if local_history.ready && local_history.unrelated_changes_present {
        warnings.push(format!(
            "工作树还有 {} 项无关改动；发布历史只记录 registry 与目标 Manifest。",
            local_history.unrelated_change_count
        ));
    }
    let (next_latest_release, next_latest_draft) =
        next_lifecycle_pointers(family, version, !already_released);
    Ok(PublicationPreflight {
        prompt_id: prompt_id.into(),
        version: version.into(),
        stable_reference,
        content_type,
        lifecycle_status: registered.status.clone(),
        already_released,
        can_publish: blockers.is_empty() && !already_released && management_sha256.is_some(),
        requires_evidence_confirmation,
        registered_run_count,
        blockers,
        warnings,
        checks,
        changed_files,
        current_recommended_version: family.recommended_version.clone(),
        next_latest_release,
        next_latest_draft,
        registry_sha256: sha256_file_hex(&registry_path)?,
        manifest_sha256: sha256_file_hex(&manifest_path)?,
        management_sha256,
        local_history,
    })
}

fn publish_version_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    expected_registry_sha256: &str,
    expected_manifest_sha256: &str,
    expected_management_sha256: &str,
    expected_git_head: &str,
    confirmed: bool,
    allow_insufficient_evidence: bool,
) -> Result<PublicationResult, String> {
    if !confirmed {
        return Err("必须先明确确认发布对象和影响文件。".into());
    }
    if !is_sha256_hex(expected_registry_sha256)
        || !is_sha256_hex(expected_manifest_sha256)
        || !is_sha256_hex(expected_management_sha256)
        || !is_git_object_id(expected_git_head)
    {
        return Err("发布并发指纹无效，请刷新后重试。".into());
    }
    let root = Path::new(&validate_repository_path(repository_path)?.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    // Share the composition/resource commit lock across preflight, script writes,
    // validation and rollback. The separate read-only preflight command stays unlocked.
    let _repository_guard = resource_current::lock_repository(&root)?;
    let before = read_publication_preflight_path(&root, prompt_id, version)?;
    if before.already_released {
        return Err("目标版本已经发布，不能重复写入。".into());
    }
    if !before.can_publish {
        return Err(format!("发布预检未通过：{}", before.blockers.join("；")));
    }
    if before.requires_evidence_confirmation && !allow_insufficient_evidence {
        return Err("评估证据不足；只有明确确认该风险后才能继续发布。".into());
    }
    if before.registry_sha256 != expected_registry_sha256
        || before.manifest_sha256 != expected_manifest_sha256
        || before.management_sha256.as_deref() != Some(expected_management_sha256)
        || before.local_history.head.as_deref() != Some(expected_git_head)
    {
        return Err("发布上下文已被外部修改；已暂停发布，请刷新后重新确认。".into());
    }
    let history_commit = invoke_publication_script(
        &root,
        prompt_id,
        version,
        expected_registry_sha256,
        expected_manifest_sha256,
        expected_management_sha256,
        expected_git_head,
        allow_insufficient_evidence,
    )?;
    let after = read_publication_preflight_path(&root, prompt_id, version)?;
    if !after.already_released || !after.blockers.is_empty() {
        return Err("发布写后重读不一致；事务未形成正式不可变版本。".into());
    }
    if after.current_recommended_version != before.current_recommended_version {
        return Err("发布意外改变了推荐版本；请立即运行诊断。".into());
    }
    Ok(PublicationResult {
        prompt_id: prompt_id.into(),
        version: version.into(),
        stable_reference: after.stable_reference,
        content_type: after.content_type,
        previous_status: before.lifecycle_status,
        latest_release: after.next_latest_release,
        latest_draft: after.next_latest_draft,
        recommended_version: after.current_recommended_version,
        evidence_override_used: before.requires_evidence_confirmation,
        changed_files: after.changed_files,
        history_commit,
        history_files: before.changed_files,
    })
}

fn verify_skill_release_package(manifest: &Value, manifest_path: &Path) -> Result<(), String> {
    verify_skill_language_artifacts(manifest, manifest_path)?;
    verify_skill_entrypoint_structure(manifest, manifest_path)?;
    for policy in [
        "manager_may_install",
        "manager_may_invoke",
        "manager_may_execute_scripts",
    ] {
        if manifest
            .pointer(&format!("/execution_policy/{policy}"))
            .and_then(Value::as_bool)
            != Some(false)
        {
            return Err(format!("Skill 执行策略 {policy} 必须为 false。"));
        }
    }
    if manifest
        .pointer("/static_validation/state")
        .and_then(Value::as_str)
        != Some("passed")
        || manifest
            .pointer("/release_readiness/semantic_review")
            .and_then(Value::as_str)
            != Some("passed")
        || manifest
            .pointer("/release_readiness/source_traceability")
            .and_then(Value::as_bool)
            != Some(true)
        || manifest
            .pointer("/release_readiness/iteration_summary_complete")
            .and_then(Value::as_bool)
            != Some(true)
    {
        return Err("Skill 静态检查、语义复核、来源追溯或迭代总结尚未全部通过。".into());
    }
    let version_directory = manifest_path.parent().ok_or("Manifest 缺少版本目录。")?;
    let files = collect_version_files(version_directory)?;
    let hashes = manifest
        .get("content_hashes")
        .and_then(Value::as_object)
        .ok_or("Skill Manifest 缺少 content_hashes。")?;
    for file in files {
        if file == manifest_path {
            continue;
        }
        let relative = file
            .strip_prefix(version_directory)
            .map_err(|_| "Skill 文件路径越界。")?
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        let expected = hashes
            .get(&relative)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("Skill 文件未被内容哈希覆盖：{relative}"))?;
        let actual = format!("sha256:{}", sha256_file_hex(&file)?);
        if actual != expected {
            return Err(format!("Skill 文件内容哈希不一致：{relative}"));
        }
    }
    Ok(())
}

fn verify_skill_entrypoint_structure(manifest: &Value, manifest_path: &Path) -> Result<(), String> {
    let relative = manifest
        .pointer("/package/entrypoint")
        .and_then(Value::as_str)
        .filter(|value| *value == "SKILL.md")
        .ok_or("Skill package entrypoint 必须是 SKILL.md。")?;
    let version_directory = manifest_path.parent().ok_or("Manifest 缺少版本目录。")?;
    let entrypoint = resolve_contained_version_file(version_directory, relative)?;
    let bytes = fs::read(&entrypoint).map_err(|error| format!("无法读取 SKILL.md：{error}"))?;
    if bytes.len() > 10 * 1024 * 1024 {
        return Err("SKILL.md 超过 10 MB 安全上限。".into());
    }
    let body = std::str::from_utf8(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes))
        .map_err(|error| format!("SKILL.md 不是有效 UTF-8：{error}"))?;
    let lines = body.lines().collect::<Vec<_>>();
    if lines.first().map(|line| line.trim()) != Some("---") {
        return Err("SKILL.md 必须以 YAML front matter 开始。".into());
    }
    let end = lines
        .iter()
        .enumerate()
        .skip(1)
        .find_map(|(index, line)| (line.trim() == "---").then_some(index))
        .filter(|index| *index >= 2)
        .ok_or("SKILL.md front matter 未闭合。")?;
    for key in ["name", "description"] {
        let matches = lines[1..end]
            .iter()
            .filter(|line| {
                line.trim()
                    .strip_prefix(&format!("{key}:"))
                    .is_some_and(|value| !value.trim().is_empty())
            })
            .count();
        if matches != 1 {
            return Err(format!(
                "SKILL.md front matter 必须有且仅有一个非空 {key}。"
            ));
        }
    }
    Ok(())
}

fn collect_version_files(directory: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory).map_err(|error| format!("无法枚举版本目录：{error}"))?
    {
        let entry = entry.map_err(|error| format!("无法读取版本目录项：{error}"))?;
        let file_type = entry
            .file_type()
            .map_err(|error| format!("无法读取版本文件类型：{error}"))?;
        if file_type.is_symlink() {
            return Err(format!(
                "Skill 正式包不允许符号链接或联接：{}",
                entry.path().display()
            ));
        }
        if file_type.is_dir() {
            files.extend(collect_version_files(&entry.path())?);
        } else if file_type.is_file() {
            files.push(entry.path());
        }
    }
    Ok(files)
}

fn add_publication_check(
    checks: &mut Vec<PublicationCheck>,
    blockers: &mut Vec<String>,
    id: &str,
    label: &str,
    result: Result<(), String>,
) {
    match result {
        Ok(()) => checks.push(PublicationCheck {
            id: id.into(),
            label: label.into(),
            state: "passed".into(),
            detail: "已通过".into(),
        }),
        Err(detail) => {
            blockers.push(detail.clone());
            checks.push(PublicationCheck {
                id: id.into(),
                label: label.into(),
                state: "blocked".into(),
                detail,
            });
        }
    }
}

fn next_lifecycle_pointers(
    family: &RegistryFamily,
    target_version: &str,
    publish_target: bool,
) -> (Option<String>, Option<String>) {
    let mut released = Vec::new();
    let mut drafts = Vec::new();
    for item in &family.versions {
        let status = if publish_target && item.version == target_version {
            "released"
        } else {
            item.status.as_str()
        };
        if status == "released" {
            released.push(item.version.clone());
        } else if matches!(status, "draft" | "release-candidate") {
            drafts.push(item.version.clone());
        }
    }
    released.sort_by_key(|value| semantic_key(value));
    drafts.sort_by_key(|value| semantic_key(value));
    (released.pop(), drafts.pop())
}

fn semantic_key(value: &str) -> (u64, u64, u64) {
    let mut parts = value
        .split(".")
        .map(|part| part.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn text_value<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn invoke_publication_script(
    root: &Path,
    prompt_id: &str,
    version: &str,
    expected_registry_sha256: &str,
    expected_manifest_sha256: &str,
    expected_management_sha256: &str,
    expected_git_head: &str,
    allow_insufficient_evidence: bool,
) -> Result<String, String> {
    let script = root.join("scripts/Publish-YuancipuVersion.ps1");
    if !script.is_file() {
        return Err("发布事务脚本不存在。".into());
    }
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(powershell_compatible_path(&script))
        .arg("-PromptId")
        .arg(prompt_id)
        .arg("-Version")
        .arg(version)
        .arg("-ExpectedRegistrySha256")
        .arg(expected_registry_sha256)
        .arg("-ExpectedManifestSha256")
        .arg(expected_manifest_sha256)
        .arg("-ExpectedManagementSha256")
        .arg(expected_management_sha256)
        .arg("-ExpectedGitHead")
        .arg(expected_git_head)
        .arg("-Confirmed")
        .arg("-RepositoryRoot")
        .arg(powershell_compatible_path(root));
    if allow_insufficient_evidence {
        command.arg("-AllowInsufficientEvidence");
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .map_err(|error| format!("无法启动发布事务脚本：{error}"))?;
    if output.status.success() {
        return parse_history_commit(&String::from_utf8_lossy(&output.stdout));
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Err(format!(
        "版本未发布，校验已回滚：{}",
        if stderr.is_empty() { stdout } else { stderr }
    ))
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path, label: &str) -> Result<T, String> {
    let body = fs::read_to_string(path).map_err(|error| format!("无法读取 {label}：{error}"))?;
    serde_json::from_str(&body).map_err(|error| format!("{label} 无法解析：{error}"))
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let mut body = serde_json::to_vec_pretty(value)
        .map_err(|error| format!("无法生成管理注释候选：{error}"))?;
    body.push(b'\n');
    fs::write(path, body).map_err(|error| format!("无法写入管理注释候选：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct PreflightFixture(PathBuf);
    impl PreflightFixture {
        fn without_management_with_one_run() -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock should be valid")
                .as_nanos();
            let fixture = Self(std::env::temp_dir().join(format!(
                "yuancipu-management-preflight-{}-{unique}",
                std::process::id()
            )));
            let family = fixture.0.join("prompts/MP-ECOM-TROUSERS-001");
            let version = family.join("versions/10.0.0");
            fs::create_dir_all(&version).unwrap();
            fs::create_dir_all(fixture.0.join("evaluations")).unwrap();
            fs::create_dir_all(fixture.0.join("scripts")).unwrap();
            fs::write(fixture.0.join("AGENTS.md"), b"Isolated test repository.\n").unwrap();
            fs::write(
                fixture.0.join("scripts/Test-PromptRepository.ps1"),
                b"# Repository identity marker; this preflight does not invoke validation.\n",
            )
            .unwrap();
            fs::write(
                family.join("CHANGELOG.md"),
                b"## [10.0.0]\n\nIsolated draft fixture.\n",
            )
            .unwrap();
            fs::write(version.join("prompt.zh-CN.md"), "# 测试母版\n").unwrap();
            fs::write(version.join("prompt.en-US.md"), "# Test master\n").unwrap();
            write_json(
                &version.join("manifest.json"),
                &serde_json::json!({
                    "schema_version":1,"prompt_id":"MP-ECOM-TROUSERS-001","version":"10.0.0",
                    "status":"draft","content_type":"prompt","source_language":"zh-CN",
                    "synced_languages":["en-US"],
                    "files":{"zh-CN":"prompt.zh-CN.md","en-US":"prompt.en-US.md"},
                    "content_hashes":{
                        "prompt.zh-CN.md":format!("sha256:{}",sha256_file_hex(&version.join("prompt.zh-CN.md")).unwrap()),
                        "prompt.en-US.md":format!("sha256:{}",sha256_file_hex(&version.join("prompt.en-US.md")).unwrap())
                    }
                }),
            ).unwrap();
            write_json(
                &fixture.0.join("registry.json"),
                &serde_json::json!({
                    "schema_version":1,"repository_id":"FR-META-PROMPT",
                    "prompt_families":[{
                        "prompt_id":"MP-ECOM-TROUSERS-001","path":"prompts/MP-ECOM-TROUSERS-001",
                        "title":{"zh-CN":"预检夹具","en-US":"Preflight fixture"},
                        "recommended_version":null,"latest_release":null,"latest_draft":"10.0.0",
                        "versions":[{"version":"10.0.0","status":"draft",
                            "manifest":"prompts/MP-ECOM-TROUSERS-001/versions/10.0.0/manifest.json"}]
                    }],
                    "evaluation_runs":[{"run_id":"RUN-PREFLIGHT-001",
                        "prompt_reference":"MP-ECOM-TROUSERS-001@10.0.0#en-US","contact_sheet":null}]
                }),
            ).unwrap();
            assert!(!family.join("management.json").exists());
            fixture
        }
    }
    impl Drop for PreflightFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn skill_entrypoint_structure_gate_rejects_invalid_front_matter() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "yuancipu-skill-structure-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        let manifest_path = root.join("manifest.json");
        fs::write(&manifest_path, "{}\n").unwrap();
        let manifest = serde_json::json!({ "package": { "entrypoint": "SKILL.md" } });
        fs::write(
            root.join("SKILL.md"),
            "---\nname: demo\ndescription: Managed demo Skill\n---\n\n# Demo\n",
        )
        .unwrap();
        verify_skill_entrypoint_structure(&manifest, &manifest_path)
            .expect("valid Skill front matter should pass");
        fs::write(root.join("SKILL.md"), "# Missing front matter\n").unwrap();
        let error = verify_skill_entrypoint_structure(&manifest, &manifest_path)
            .expect_err("invalid Skill front matter must block publication");
        assert!(error.contains("front matter"));
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    fn mirror_repository_for_write_test(source: &Path, target: &Path) -> Result<(), String> {
        fs::create_dir_all(target).map_err(|error| error.to_string())?;
        for entry in fs::read_dir(source).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let name = entry.file_name();
            if matches!(
                name.to_string_lossy().as_ref(),
                ".git"
                    | ".fr-meta-prompt"
                    | ".playwright-cli"
                    | ".codex"
                    | ".agents"
                    | "apps"
                    | "target"
                    | "inbox"
                    | "management.json"
            ) {
                continue;
            }
            let source_path = entry.path();
            let target_path = target.join(&name);
            if source_path.is_dir() {
                mirror_repository_for_write_test(&source_path, &target_path)?;
            } else {
                fs::hard_link(&source_path, &target_path)
                    .or_else(|_| fs::copy(&source_path, &target_path).map(|_| ()))
                    .map_err(|error| format!("无法镜像隔离测试文件：{error}"))?;
            }
        }
        Ok(())
    }

    #[cfg(windows)]
    fn run_test_git(root: &Path, arguments: &[&str]) -> Result<String, String> {
        let output = Command::new("git.exe")
            .args(["-c", "core.safecrlf=false", "-C"])
            .arg(root)
            .args(arguments)
            .output()
            .map_err(|error| format!("无法启动隔离 Git：{error}"))?;
        if !output.status.success() {
            return Err(format!(
                "隔离 Git 失败：{}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    #[cfg(windows)]
    fn initialize_test_git(root: &Path) -> Result<String, String> {
        fs::write(root.join("p7-unrelated.txt"), b"baseline\n")
            .map_err(|error| format!("无法创建无关文件基线：{error}"))?;
        run_test_git(root, &["init"])?;
        run_test_git(root, &["add", "-A"])?;
        run_test_git(
            root,
            &[
                "-c",
                "user.name=Yuancipu Test",
                "-c",
                "user.email=yuancipu-test@local",
                "commit",
                "--no-gpg-sign",
                "--no-verify",
                "-m",
                "test baseline",
            ],
        )?;
        fs::write(
            root.join("p7-unrelated.txt"),
            b"existing staged user change\n",
        )
        .map_err(|error| format!("无法创建无关暂存改动：{error}"))?;
        run_test_git(root, &["add", "--", "p7-unrelated.txt"])?;
        run_test_git(root, &["rev-parse", "HEAD"])
    }

    #[cfg(windows)]
    fn assert_isolated_history(
        root: &Path,
        expected_commit: &str,
        expected_files: &[&str],
    ) -> Result<(), String> {
        let head = run_test_git(root, &["rev-parse", "HEAD"])?;
        if head != expected_commit {
            return Err("本地历史返回值与隔离 HEAD 不一致。".into());
        }
        let mut actual = run_test_git(
            root,
            &["diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD"],
        )?
        .lines()
        .map(str::to_string)
        .collect::<Vec<_>>();
        actual.sort();
        let mut expected = expected_files
            .iter()
            .map(|value| (*value).to_string())
            .collect::<Vec<_>>();
        expected.sort();
        if actual != expected {
            return Err(format!("关键状态提交文件不精确：{actual:?}"));
        }
        let staged = run_test_git(root, &["diff", "--cached", "--name-only"])?;
        if staged != "p7-unrelated.txt" {
            return Err(format!("既有无关暂存区未被原样保留：{staged}"));
        }
        Ok(())
    }

    fn current_repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    fn draft() -> VersionManagementDraft {
        VersionManagementDraft {
            usage_guide: None,
            display_name: "稳定灯光".into(),
            notes: "只改管理注释".into(),
            satisfaction_grade: Some("SS".into()),
            iteration_summary: IterationSummary {
                reason: "固定灯光".into(),
                solved_issues: vec!["解决漂移".into()],
                remaining_issues: vec![],
            },
        }
    }

    #[test]
    fn accepts_the_supported_management_fields_and_grades() {
        validate_draft(&draft()).expect("valid draft should pass");
        let normalized = normalize_summary(IterationSummary {
            reason: " 原因 ".into(),
            solved_issues: vec![" 问题 ".into()],
            remaining_issues: vec![],
        });
        assert_eq!(normalized.reason, "原因");
        assert_eq!(normalized.solved_issues, vec!["问题"]);
    }

    #[test]
    fn rejects_invalid_grades_and_oversized_names() {
        let mut invalid = draft();
        invalid.satisfaction_grade = Some("AAA".into());
        assert!(validate_draft(&invalid).is_err());
        invalid.satisfaction_grade = None;
        invalid.display_name = "长".repeat(161);
        assert!(validate_draft(&invalid).is_err());
    }

    #[test]
    fn builds_a_complete_candidate_without_writing_the_repository() {
        let root = current_repository()
            .canonicalize()
            .expect("repository should resolve");
        let target = root.join("prompts/MP-ECOM-TROUSERS-001/management.json");
        let existed_before = target.exists();
        let registry: RegistryDocument =
            read_json(&root.join("registry.json"), "registry").expect("registry should parse");
        let family = registry
            .prompt_families
            .into_iter()
            .find(|item| item.prompt_id == "MP-ECOM-TROUSERS-001")
            .expect("family should exist");
        let document = default_document(&root, &family, "2026-08-27T00:00:00Z")
            .expect("candidate should build");
        assert_eq!(document.versions.len(), family.versions.len());
        assert_eq!(
            document.family.recommended_version,
            family.recommended_version
        );
        assert!(
            document
                .versions
                .values()
                .all(|item| item.content_type == "prompt")
        );
        assert_eq!(target.exists(), existed_before);
    }

    #[test]
    fn stops_when_the_management_timestamp_changed_or_disappeared() {
        ensure_expected_timestamp(Some("2026-08-27T00:00:00Z"), Some("2026-08-27T00:00:00Z"))
            .expect("matching token should pass");
        ensure_expected_timestamp(None, None).expect("matching absence should pass");
        assert!(ensure_expected_timestamp(Some("new"), Some("old")).is_err());
        assert!(ensure_expected_timestamp(None, Some("old")).is_err());
    }

    #[test]
    fn visibility_is_recoverable_and_registry_anchors_stay_visible() {
        let family = RegistryFamily {
            prompt_id: "MP-TEST-001".into(),
            title: BTreeMap::new(),
            path: "prompts/MP-TEST-001".into(),
            recommended_version: Some("1.0.0".into()),
            latest_release: Some("2.0.0".into()),
            latest_draft: Some("4.0.0".into()),
            tags: Vec::new(),
            versions: ["1.0.0", "2.0.0", "3.0.0", "4.0.0"]
                .into_iter()
                .map(|version| RegistryVersion {
                    version: version.into(),
                    status: "draft".into(),
                    manifest: format!("versions/{version}/manifest.json"),
                })
                .collect(),
        };
        validate_visibility_change(&family, "3.0.0", "hidden")
            .expect("ordinary version can be hidden");
        validate_visibility_change(&family, "3.0.0", "archived")
            .expect("ordinary version can be archived");
        validate_visibility_change(&family, "1.0.0", "visible")
            .expect("an anchor can always be restored");
        assert!(
            validate_visibility_change(&family, "1.0.0", "hidden")
                .unwrap_err()
                .contains("推荐版本")
        );
        assert!(
            validate_visibility_change(&family, "2.0.0", "archived")
                .unwrap_err()
                .contains("最新正式版")
        );
        assert!(
            validate_visibility_change(&family, "4.0.0", "hidden")
                .unwrap_err()
                .contains("当前草稿")
        );
        assert!(validate_visibility_change(&family, "3.0.0", "deleted").is_err());
        assert!(validate_visibility_change(&family, "9.0.0", "hidden").is_err());
    }

    #[test]
    fn prompt_and_skill_language_transitions_keep_distinct_authority_rules() {
        assert_eq!(
            language_transition("prompt", "passed").expect("prompt transition"),
            ("zh-CN", "en-US", "synced", "passed")
        );
        assert_eq!(
            language_transition("prompt", "failed").expect("prompt transition"),
            ("zh-CN", "en-US", "pending_sync", "failed")
        );
        assert_eq!(
            language_transition("skill", "pending_review").expect("skill transition"),
            ("en-US", "zh-CN", "pending_semantic_review", "pending")
        );
        assert!(language_transition("skill", "automatic_pass").is_err());
        assert!(language_transition("unknown", "passed").is_err());
    }

    #[test]
    fn skill_default_uses_english_authority_and_chinese_review() {
        let root = current_repository();
        let manifest: Value = read_json(
            &root.join("schemas/yuancipu/examples/skill-version-manifest.example.json"),
            "Skill example",
        )
        .expect("Skill example should parse");
        let version = default_version(&manifest, "skill", "draft", "2026-08-28T00:00:00Z");
        assert_eq!(version.language_workflow.master_language, "en-US");
        assert_eq!(
            version
                .language_workflow
                .secondary_languages
                .get("zh-CN")
                .map(String::as_str),
            Some("pending_semantic_review")
        );
        assert_eq!(version.language_workflow.semantic_review, "pending");
    }

    #[test]
    fn language_artifact_paths_cannot_escape_a_version_directory() {
        let root = current_repository();
        let version = root.join("prompts/MP-ECOM-TROUSERS-001/versions/10.0.0");
        assert!(resolve_contained_version_file(&version, "prompt.zh-CN.md").is_ok());
        assert!(resolve_contained_version_file(&version, "../README.md").is_err());
        assert!(resolve_contained_version_file(&version, "missing.md").is_err());
    }

    #[test]
    fn powershell_paths_do_not_keep_the_windows_verbatim_prefix() {
        #[cfg(windows)]
        assert_eq!(
            powershell_compatible_path(Path::new(r"\\?\D:\FR_AI\repo")),
            PathBuf::from(r"D:\FR_AI\repo")
        );
    }

    #[test]
    fn recommendation_preflight_blocks_a_missing_management_mirror() {
        let fixture = PreflightFixture::without_management_with_one_run();
        let result =
            read_recommendation_preflight_path(&fixture.0, "MP-ECOM-TROUSERS-001", "10.0.0")
                .expect("recommendation preflight");
        assert!(!result.can_execute);
        assert!(result.management_sha256.is_none());
        assert!(
            result
                .blockers
                .iter()
                .any(|item| item.contains("management.json"))
        );
        assert!(result.warnings.iter().any(|item| item.contains("未发布")));
        assert_eq!(result.stable_reference, "MP-ECOM-TROUSERS-001@10.0.0#zh-CN");
    }

    #[test]
    #[cfg(windows)]
    fn recommendation_transaction_writes_only_the_two_isolated_files() {
        let source = current_repository()
            .canonicalize()
            .expect("repository should resolve");
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let sandbox = source.join(format!(
            ".fr-meta-prompt/p7-09-{}-{unique}",
            std::process::id()
        ));
        let outcome = (|| -> Result<(), String> {
            mirror_repository_for_write_test(&source, &sandbox)?;
            let language_before =
                load_language_workflow_context(&sandbox, "MP-ECOM-TROUSERS-001", "10.0.0")?;
            set_version_language_workflow_path(
                &sandbox,
                "MP-ECOM-TROUSERS-001",
                "10.0.0",
                "passed",
                true,
                &language_before.manifest_sha256,
                None,
            )?;
            let baseline_head = initialize_test_git(&sandbox)?;
            let before =
                read_recommendation_preflight_path(&sandbox, "MP-ECOM-TROUSERS-001", "2.0.0")?;
            if !before.local_history.ready
                || before.local_history.head.as_deref() != Some(baseline_head.as_str())
                || !before.local_history.unrelated_changes_present
            {
                return Err(format!("推荐本地历史预检异常：{:?}", before.local_history));
            }
            let management_sha256 = before
                .management_sha256
                .as_deref()
                .ok_or_else(|| "隔离管理镜像未创建。".to_string())?;
            let result = set_recommended_version_path(
                &sandbox,
                "MP-ECOM-TROUSERS-001",
                "2.0.0",
                &before.registry_sha256,
                management_sha256,
                &baseline_head,
                true,
            )?;
            if result.previous_recommended_version.as_deref() != Some("1.0.0")
                || result.version != "2.0.0"
                || result.changed_files.len() != 2
            {
                return Err("推荐事务返回值不完整。".into());
            }
            let registry: RegistryDocument =
                read_json(&sandbox.join("registry.json"), "isolated registry")?;
            let family = registry
                .prompt_families
                .iter()
                .find(|item| item.prompt_id == "MP-ECOM-TROUSERS-001")
                .ok_or_else(|| "隔离家族不存在。".to_string())?;
            let management: ManagementDocument = read_json(
                &sandbox.join("prompts/MP-ECOM-TROUSERS-001/management.json"),
                "isolated management",
            )?;
            if family.recommended_version.as_deref() != Some("2.0.0")
                || management.family.recommended_version.as_deref() != Some("2.0.0")
            {
                return Err("registry 与 management 推荐镜像未保持一致。".into());
            }
            assert_isolated_history(
                &sandbox,
                &result.history_commit,
                &[
                    "registry.json",
                    "prompts/MP-ECOM-TROUSERS-001/management.json",
                ],
            )?;
            Ok(())
        })();
        let _ = fs::remove_dir_all(&sandbox);
        outcome.expect("isolated recommendation transaction should pass");
    }

    #[test]
    #[cfg(windows)]
    fn family_display_name_is_editable_without_mutating_registry_or_manifest() {
        let source = current_repository()
            .canonicalize()
            .expect("repository should resolve");
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let sandbox = source.join(format!(
            ".fr-meta-prompt/family-management-{}-{unique}",
            std::process::id()
        ));
        let outcome = (|| -> Result<(), String> {
            mirror_repository_for_write_test(&source, &sandbox)?;
            let registry_path = sandbox.join("registry.json");
            let manifest_path =
                sandbox.join("prompts/MP-ECOM-TROUSERS-001/versions/1.0.0/manifest.json");
            let registry_before = fs::read(&registry_path).map_err(|error| error.to_string())?;
            let manifest_before = fs::read(&manifest_path).map_err(|error| error.to_string())?;
            let result = save_family_management_path(
                &sandbox,
                "MP-ECOM-TROUSERS-001",
                None,
                FamilyManagementDraft {
                    display_name: "裤装九机位商品演进".into(),
                    notes: "只改变元词谱中的家族显示信息。".into(),
                },
            )?;
            if result.display_name != "裤装九机位商品演进"
                || result.notes != "只改变元词谱中的家族显示信息。"
            {
                return Err("家族管理保存结果不正确。".into());
            }
            let management: Value = read_json(
                &sandbox.join("prompts/MP-ECOM-TROUSERS-001/management.json"),
                "family management",
            )?;
            if management
                .pointer("/family/display_name")
                .and_then(Value::as_str)
                != Some("裤装九机位商品演进")
            {
                return Err("家族显示名称没有写入独立管理文件。".into());
            }
            if fs::read(&registry_path).map_err(|error| error.to_string())? != registry_before
                || fs::read(&manifest_path).map_err(|error| error.to_string())? != manifest_before
            {
                return Err("修改家族显示名称时不应改写 registry 或版本 Manifest。".into());
            }
            Ok(())
        })();
        let _ = fs::remove_dir_all(&sandbox);
        outcome.expect("family management transaction should pass");
    }

    #[test]
    #[cfg(windows)]
    fn released_version_keeps_content_immutable_but_allows_management_annotations() {
        let source = current_repository()
            .canonicalize()
            .expect("repository should resolve");
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let sandbox = source.join(format!(
            ".fr-meta-prompt/p8-04-{}-{unique}",
            std::process::id()
        ));
        let outcome = (|| -> Result<(), String> {
            mirror_repository_for_write_test(&source, &sandbox)?;
            let version_root = sandbox.join("prompts/MP-ECOM-TROUSERS-001/versions/1.0.0");
            let registry_path = sandbox.join("registry.json");
            let manifest_path = version_root.join("manifest.json");
            let manifest: Value = read_json(&manifest_path, "released Manifest")?;
            if text_value(&manifest, "status") != "released" {
                return Err("P8-04 requires a released fixture.".into());
            }
            let zh_relative = manifest
                .pointer("/files/zh-CN")
                .and_then(Value::as_str)
                .ok_or_else(|| "released Prompt is missing zh-CN.".to_string())?;
            let en_relative = manifest
                .pointer("/files/en-US")
                .and_then(Value::as_str)
                .ok_or_else(|| "released Prompt is missing en-US.".to_string())?;
            let zh_path = version_root.join(zh_relative);
            let en_path = version_root.join(en_relative);
            let registry_before = fs::read(&registry_path).map_err(|error| error.to_string())?;
            let manifest_before = fs::read(&manifest_path).map_err(|error| error.to_string())?;
            let zh_before = fs::read(&zh_path).map_err(|error| error.to_string())?;
            let en_before = fs::read(&en_path).map_err(|error| error.to_string())?;

            let mut edited = draft();
            edited.usage_guide = Some(crate::usage_guide::UsageGuide {
                reference_order: "图1＝人物\n图2＝产品\n图3＝搭配\n图4＝摄影风格".into(),
                instructions: "先推理，再逐条配原图生图。\n可自由补充操作步骤。".into(),
            });
            let result = save_version_management_path(&sandbox, "MP-ECOM-TROUSERS-001", "1.0.0", None, edited.clone())?;
            if result.usage_guide != edited.usage_guide || result.usage_guide_source.as_deref() != Some("management") {
                return Err("使用说明保存回读不一致。".into());
            }
            let management_path = sandbox.join("prompts/MP-ECOM-TROUSERS-001/management.json");
            let management_after = fs::read(&management_path).map_err(|error| error.to_string())?;
            let management: Value = read_json(&management_path, "released management")?;
            if management.pointer("/versions/1.0.0/usage_guide/instructions").and_then(Value::as_str)
                != Some("先推理，再逐条配原图生图。\n可自由补充操作步骤。") {
                return Err("使用说明未保存到独立管理注释。".into());
            }
            if management
                .pointer("/versions/1.0.0/display_name")
                .and_then(Value::as_str)
                != Some("稳定灯光")
            {
                return Err("released version management annotation was not saved.".into());
            }

            let editor_error = crate::draft_editor::read_prompt_draft(
                sandbox.to_string_lossy().into_owned(),
                "MP-ECOM-TROUSERS-001".into(),
                "1.0.0".into(),
                "zh-CN".into(),
            )
            .expect_err("released Prompt must not enter the editor");
            if !editor_error.message.contains("不是可编辑草稿") {
                return Err(format!(
                    "released Prompt editor rejection was unclear: {}",
                    editor_error.message
                ));
            }

            let language_before =
                load_language_workflow_context(&sandbox, "MP-ECOM-TROUSERS-001", "1.0.0")?;
            let language_error = set_version_language_workflow_path(
                &sandbox,
                "MP-ECOM-TROUSERS-001",
                "1.0.0",
                "passed",
                true,
                &language_before.manifest_sha256,
                language_before.management_sha256.as_deref(),
            )
            .expect_err("released language workflow must stay immutable");
            if !language_error.contains("只有草稿或候选发布版") {
                return Err(format!(
                    "released language rejection was unclear: {language_error}"
                ));
            }
            let publication =
                read_publication_preflight_path(&sandbox, "MP-ECOM-TROUSERS-001", "1.0.0")?;
            if !publication.already_released || publication.can_publish {
                return Err("released version must not be publishable again.".into());
            }

            if fs::read(&registry_path).map_err(|error| error.to_string())? != registry_before
                || fs::read(&manifest_path).map_err(|error| error.to_string())? != manifest_before
                || fs::read(&zh_path).map_err(|error| error.to_string())? != zh_before
                || fs::read(&en_path).map_err(|error| error.to_string())? != en_before
                || fs::read(&management_path).map_err(|error| error.to_string())?
                    != management_after
            {
                return Err(
                    "released immutable artifacts or allowed management changed unexpectedly."
                        .into(),
                );
            }
            Ok(())
        })();
        let _ = fs::remove_dir_all(&sandbox);
        outcome.expect("released immutability regression should pass");
    }

    #[test]
    fn publication_preflight_keeps_hard_blockers_separate_from_evidence_risk() {
        let fixture = PreflightFixture::without_management_with_one_run();
        let result = read_publication_preflight_path(&fixture.0, "MP-ECOM-TROUSERS-001", "10.0.0")
            .expect("publication preflight");
        assert!(!result.can_publish);
        assert!(
            result
                .blockers
                .iter()
                .any(|item| item.contains("management"))
        );
        assert!(!result.requires_evidence_confirmation);
        assert_eq!(result.registered_run_count, 1);
        assert!(
            result
                .checks
                .iter()
                .any(|item| item.id == "evaluation_evidence" && item.state == "passed")
        );
    }

    #[test]
    #[cfg(windows)]
    fn publication_requires_the_only_risk_override_and_writes_an_isolated_repository() {
        let source = current_repository()
            .canonicalize()
            .expect("repository should resolve");
        let source_registry = fs::read(source.join("registry.json")).expect("source registry");
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let sandbox = source.join(format!(
            ".fr-meta-prompt/p7-10-{}-{unique}",
            std::process::id()
        ));
        let outcome = (|| -> Result<(), String> {
            mirror_repository_for_write_test(&source, &sandbox)?;
            save_version_management_path(&sandbox, "MP-ECOM-TOPS-001", "6.0.0", None, draft())?;
            let language_before =
                load_language_workflow_context(&sandbox, "MP-ECOM-TOPS-001", "6.0.0")?;
            set_version_language_workflow_path(
                &sandbox,
                "MP-ECOM-TOPS-001",
                "6.0.0",
                "passed",
                true,
                &language_before.manifest_sha256,
                language_before.management_sha256.as_deref(),
            )?;
            let baseline_head = initialize_test_git(&sandbox)?;
            let before = read_publication_preflight_path(&sandbox, "MP-ECOM-TOPS-001", "6.0.0")?;
            if !before.can_publish
                || !before.requires_evidence_confirmation
                || before.registered_run_count != 0
                || !before.blockers.is_empty()
            {
                return Err(format!(
                    "隔离发布预检不符合预期：blockers={:?}",
                    before.blockers
                ));
            }
            let management_sha256 = before
                .management_sha256
                .as_deref()
                .ok_or_else(|| "隔离发布缺少管理指纹。".to_string())?;
            let rejected = publish_version_path(
                &sandbox,
                "MP-ECOM-TOPS-001",
                "6.0.0",
                &before.registry_sha256,
                &before.manifest_sha256,
                management_sha256,
                &baseline_head,
                true,
                false,
            )
            .expect_err("evidence risk needs confirmation");
            if !rejected.contains("评估证据不足") {
                return Err("证据不足没有形成独立风险阻断。".into());
            }
            let result = publish_version_path(
                &sandbox,
                "MP-ECOM-TOPS-001",
                "6.0.0",
                &before.registry_sha256,
                &before.manifest_sha256,
                management_sha256,
                &baseline_head,
                true,
                true,
            )?;
            if !result.evidence_override_used
                || result.latest_release.as_deref() != Some("6.0.0")
                || result.recommended_version.is_some()
                || result.changed_files.len() != 2
            {
                return Err("发布结果指针或影响文件不正确。".into());
            }
            let registry: RegistryDocument =
                read_json(&sandbox.join("registry.json"), "isolated registry")?;
            let family = registry
                .prompt_families
                .iter()
                .find(|item| item.prompt_id == "MP-ECOM-TOPS-001")
                .ok_or_else(|| "隔离上衣家族不存在。".to_string())?;
            let record = family
                .versions
                .iter()
                .find(|item| item.version == "6.0.0")
                .ok_or_else(|| "隔离版本不存在。".to_string())?;
            let manifest: Value = read_json(
                &sandbox.join("prompts/MP-ECOM-TOPS-001/versions/6.0.0/manifest.json"),
                "isolated manifest",
            )?;
            if record.status != "released"
                || text_value(&manifest, "status") != "released"
                || family.latest_release.as_deref() != Some("6.0.0")
                || family.recommended_version.is_some()
            {
                return Err("发布后 registry/Manifest/推荐指针不一致。".into());
            }
            assert_isolated_history(
                &sandbox,
                &result.history_commit,
                &[
                    "registry.json",
                    "prompts/MP-ECOM-TOPS-001/versions/6.0.0/manifest.json",
                ],
            )?;
            Ok(())
        })();
        let _ = fs::remove_dir_all(&sandbox);
        assert_eq!(
            fs::read(source.join("registry.json")).expect("source registry after test"),
            source_registry
        );
        outcome.expect("isolated publication transaction should pass");
    }

    #[test]
    #[cfg(windows)]
    fn language_workflow_transaction_writes_only_an_isolated_repository() {
        let source = current_repository()
            .canonicalize()
            .expect("repository should resolve");
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let sandbox = source.join(format!(
            ".fr-meta-prompt/p7-04-{}-{unique}",
            std::process::id()
        ));
        let outcome = (|| -> Result<(), String> {
            mirror_repository_for_write_test(&source, &sandbox)?;
            let before =
                load_language_workflow_context(&sandbox, "MP-ECOM-TROUSERS-001", "10.0.0")?;
            if before.management_sha256.is_some() {
                return Err("隔离副本不应预先包含 management.json。".into());
            }
            let saved = set_version_language_workflow_path(
                &sandbox,
                "MP-ECOM-TROUSERS-001",
                "10.0.0",
                "passed",
                true,
                &before.manifest_sha256,
                None,
            )?;
            if saved.semantic_review != "passed"
                || saved.secondary_state != "synced"
                || saved.management_sha256.is_none()
                || saved.publish_blocked
            {
                return Err("隔离事务没有形成已通过的同步状态。".into());
            }
            let manifest: Value = read_json(
                &sandbox.join("prompts/MP-ECOM-TROUSERS-001/versions/10.0.0/manifest.json"),
                "isolated Manifest",
            )?;
            if !manifest
                .get("synced_languages")
                .and_then(Value::as_array)
                .is_some_and(|items| items.iter().any(|item| item.as_str() == Some("en-US")))
            {
                return Err("隔离 Manifest 未登记英文同步状态。".into());
            }
            Ok(())
        })();
        let _ = fs::remove_dir_all(&sandbox);
        outcome.expect("isolated language transaction should pass");
    }

    #[test]
    fn initializes_editable_management_from_codex_manifest_summary() {
        let manifest = serde_json::json!({
            "change_summary": "fallback",
            "iteration_record": {
                "reason": "根据聊天反馈建立结构化约束。",
                "solved_issues": ["解决领口结构漂移"],
                "remaining_issues": ["等待新 Run 验证"]
            }
        });
        let version = default_version(&manifest, "prompt", "draft", "2026-09-14T00:00:00Z");
        assert_eq!(
            version.iteration_summary.reason,
            "根据聊天反馈建立结构化约束。"
        );
        assert_eq!(
            version.iteration_summary.solved_issues,
            vec!["解决领口结构漂移"]
        );
        assert_eq!(
            version.iteration_summary.remaining_issues,
            vec!["等待新 Run 验证"]
        );
    }
}
