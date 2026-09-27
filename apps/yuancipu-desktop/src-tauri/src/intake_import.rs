use crate::{
    error::CommandError,
    indexer::resolve_registered_path,
    intake::validate_explicit_image,
    management::{ReferenceRoleTemplateDraft, add_family_reference_role_templates_path},
    repository::validate_repository_path,
    resource_current,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickIntakeRequest {
    prompt_reference: String,
    case_mode: String,
    case_reference: Option<String>,
    references: Vec<QuickIntakeReference>,
    generated: Vec<QuickIntakeGenerated>,
    prompts: Vec<QuickIntakePrompt>,
    output_total: usize,
    planned_shots: Vec<String>,
    run_name: String,
    reasoning_model: String,
    image_platform: String,
    image_model: String,
    generation_date: String,
    batch_code: String,
    retry_mode: String,
    notes: String,
    management_updated_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct QuickIntakeReference {
    source_path: String,
    role_id: String,
    display_name: String,
    sequence: u32,
    save_as_default: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuickIntakeGenerated {
    source_path: String,
    shot: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuickIntakePrompt {
    name: String,
    content: String,
    shot: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickIntakeResult {
    run_id: String,
    prompt_reference: String,
    case_reference: Option<String>,
    created_case: bool,
    run_mode: String,
    generated_count: usize,
    planned_count: usize,
    contract_total: usize,
    coverage: f64,
    prompt_artifacts: String,
    contact_sheet: Option<String>,
    inbox_path: String,
    validation_passed: bool,
    evaluation_status: &'static str,
    git_status: &'static str,
    source_files_preserved: bool,
    management_updated_at: Option<String>,
    warnings: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RegistryDocument {
    prompt_families: Vec<RegistryFamily>,
    #[serde(default)]
    evaluation_cases: Vec<RegistryCase>,
}

#[derive(Debug, Deserialize)]
struct RegistryFamily {
    prompt_id: String,
    #[serde(default)]
    languages: Vec<String>,
    versions: Vec<RegistryVersion>,
}

#[derive(Debug, Deserialize)]
struct RegistryVersion {
    version: String,
    manifest: String,
}

#[derive(Debug, Deserialize)]
struct RegistryCase {
    case_id: String,
    version: String,
    prompt_family: String,
}

#[derive(Debug, Serialize)]
struct RoleManifest<'a> {
    schema_version: u32,
    roles: Vec<RoleManifestEntry<'a>>,
}

#[derive(Debug, Serialize)]
struct RoleManifestEntry<'a> {
    id: &'a str,
    display_name: &'a str,
    description: &'static str,
    required: bool,
    images: Vec<RoleManifestImage>,
}

#[derive(Debug, Serialize)]
struct RoleManifestImage {
    sequence: u32,
    file_name: String,
}

struct ImportContext {
    root: PathBuf,
    prompt_fingerprint: String,
    prompt_id: String,
    run_id: String,
    canonical_references: Vec<PathBuf>,
    canonical_generated: Vec<PathBuf>,
    warnings: Vec<String>,
}

#[tauri::command]
pub async fn execute_quick_intake(
    repository_path: String,
    request: QuickIntakeRequest,
) -> Result<QuickIntakeResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        execute_quick_intake_path(Path::new(&repository_path), &request)
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "quick_intake_failed",
            format!("正式收件任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| CommandError::new("quick_intake_failed", message, true))
}

fn execute_quick_intake_path(
    repository_path: &Path,
    request: &QuickIntakeRequest,
) -> Result<QuickIntakeResult, String> {
    let context = prepare_context(repository_path, request)?;
    let package = stage_package(&context, request)?;
    // Copying inputs is independent of formal resources. Lock only the formal import,
    // including script validation/rollback, so a fusion rebuild cannot change this Run's
    // prompt while its run.json exists but the registry has not yet been committed.
    let _repository_guard = resource_current::lock_repository(&context.root)?;
    let checked_context = prepare_context(&context.root, request)?;
    if checked_context.prompt_fingerprint != context.prompt_fingerprint {
        return Err("收件准备期间目标提示词已改变；投递包已保留，请核对版本后重新收件。".into());
    }
    // Run allocation is repeated under the lock: two concurrent staged imports must
    // never reserve the same Run ID or roll back each other's formal objects.
    let context = checked_context;
    let registry_path = context.root.join("registry.json");
    let state_path = context.root.join(".fr-meta-prompt/state.json");
    let registry_backup =
        fs::read(&registry_path).map_err(|error| format!("无法备份 registry.json：{error}"))?;
    let state_backup = fs::read(&state_path).ok();
    let runs_root = context.root.join("evaluations/runs");
    let cases_root = context.root.join("evaluations/cases");
    let runs_before = child_directories(&runs_root)?;
    let cases_before = child_directories(&cases_root)?;
    let script = context
        .root
        .join(".codex/skills/fr-meta-prompt-manager/scripts/Invoke-QuickIntake.ps1");
    if !script.is_file() {
        return Err("仓库缺少快速收件脚本。".into());
    }

    let mut command = Command::new("powershell.exe");
    let command_script = command_compatible_path(&script);
    let command_package = command_compatible_path(&package);
    let command_root = command_compatible_path(&context.root);
    command
        .arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-File")
        .arg(&command_script)
        .arg("-InboxPath")
        .arg(&command_package)
        .arg("-RunId")
        .arg(&context.run_id)
        .arg("-PromptReference")
        .arg(request.prompt_reference.trim())
        .arg("-ReasoningModel")
        .arg(request.reasoning_model.trim())
        .arg("-ImagePlatform")
        .arg(request.image_platform.trim())
        .arg("-ImageModel")
        .arg(request.image_model.trim())
        .current_dir(&command_root);
    if request.case_mode == "reuse" {
        command
            .arg("-CaseReference")
            .arg(request.case_reference.as_deref().unwrap_or_default());
    } else if request.case_mode == "none" {
        command.arg("-UnlinkedCase");
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command
        .output()
        .map_err(|error| format!("无法启动快速收件脚本：{error}"))?;
    if !output.status.success() {
        rollback_import(
            &registry_path,
            &registry_backup,
            &state_path,
            state_backup.as_deref(),
            &runs_root,
            &runs_before,
            &cases_root,
            &cases_before,
        );
        let stderr = decode_process_output(&output.stderr);
        let stdout = decode_process_output(&output.stdout);
        return Err(format!(
            "快速收件未完成，已回滚新建的 Run/Case 与注册表；投递包仍保留。{}",
            concise_process_error(&stderr, &stdout)
        ));
    }

    let run_path = runs_root.join(&context.run_id).join("run.json");
    let run: Value = match read_json_value(&run_path) {
        Ok(value) => value,
        Err(error) => {
            rollback_import(
                &registry_path,
                &registry_backup,
                &state_path,
                state_backup.as_deref(),
                &runs_root,
                &runs_before,
                &cases_root,
                &cases_before,
            );
            return Err(format!("快速收件输出不完整，已回滚新建对象：{error}"));
        }
    };
    let case_reference = run
        .get("case_reference")
        .and_then(Value::as_str)
        .map(str::to_string);
    let generated_count = run
        .pointer("/shot_contract/coverage/generated_count")
        .and_then(Value::as_u64)
        .unwrap_or_default() as usize;
    let planned_count = run
        .pointer("/shot_contract/coverage/contract_total")
        .and_then(Value::as_u64)
        .unwrap_or_default() as usize;
    let coverage = run
        .pointer("/shot_contract/coverage/ratio")
        .and_then(Value::as_f64)
        .unwrap_or_default();
    let created_case = child_directories(&cases_root)?
        .difference(&cases_before)
        .next()
        .is_some();
    let mut warnings = context.warnings.clone();
    warnings.extend(process_warnings(&decode_process_output(&output.stderr)));
    let templates = request
        .references
        .iter()
        .filter(|item| item.save_as_default)
        .map(|item| ReferenceRoleTemplateDraft {
            id: item.role_id.clone(),
            display_name: item.display_name.clone(),
            description: String::new(),
            required_by_default: true,
        })
        .collect::<Vec<_>>();
    let management_updated_at = if templates.is_empty() {
        None
    } else {
        match add_family_reference_role_templates_path(
            &context.root,
            &context.prompt_id,
            request.management_updated_at.as_deref(),
            &templates,
        ) {
            Ok(value) => value,
            Err(error) => {
                warnings.push(format!("Run 已导入，但默认职责未保存：{error}"));
                None
            }
        }
    };
    let package_relative = package
        .strip_prefix(&context.root)
        .unwrap_or(&package)
        .to_string_lossy()
        .replace('\\', "/");
    let contact_sheet = run
        .get("contact_sheet")
        .and_then(Value::as_str)
        .map(|value| format!("evaluations/runs/{}/{}", context.run_id, value));
    Ok(QuickIntakeResult {
        run_id: context.run_id,
        prompt_reference: request.prompt_reference.trim().into(),
        case_reference,
        created_case,
        run_mode: run
            .get("run_mode")
            .and_then(Value::as_str)
            .unwrap_or("partial")
            .into(),
        generated_count,
        planned_count,
        contract_total: run
            .pointer("/shot_contract/total_shots")
            .and_then(Value::as_u64)
            .unwrap_or(planned_count as u64) as usize,
        coverage,
        prompt_artifacts: run
            .pointer("/prompt_artifacts/completeness")
            .and_then(Value::as_str)
            .unwrap_or("missing")
            .into(),
        contact_sheet,
        inbox_path: package_relative,
        validation_passed: true,
        evaluation_status: "pending",
        git_status: "pending",
        source_files_preserved: true,
        management_updated_at,
        warnings,
    })
}

fn prepare_context(
    repository_path: &Path,
    request: &QuickIntakeRequest,
) -> Result<ImportContext, String> {
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let (prompt_id, version, language) = parse_prompt_reference(request.prompt_reference.trim())?;
    let registry: RegistryDocument =
        serde_json::from_str(&read_json_text(&root.join("registry.json"))?)
            .map_err(|error| format!("registry.json 无法解析：{error}"))?;
    let family = registry
        .prompt_families
        .iter()
        .find(|item| item.prompt_id == prompt_id)
        .ok_or_else(|| format!("未登记 Prompt 家族：{prompt_id}"))?;
    if !family.languages.iter().any(|item| item == language) {
        return Err(format!("家族未登记语言：{language}"));
    }
    let registered_version = family
        .versions
        .iter()
        .find(|item| item.version == version)
        .ok_or_else(|| format!("未登记 Prompt 版本：{prompt_id}@{version}"))?;
    let manifest: Value = read_json_value(&resolve_registered_path(
        &root,
        &registered_version.manifest,
    )?)?;
    let configured_output_total = manifest
        .pointer("/output_contract/standalone_prompt_count")
        .and_then(Value::as_u64)
        .map(|value| value as usize);
    if !(1..=60).contains(&request.output_total) {
        return Err("本次输出总数必须为 1—60。".into());
    }
    let contract_total = request.output_total;
    let contract_shots = (1..=contract_total)
        .map(|value| format!("{value:02}"))
        .collect::<Vec<_>>();
    let mut warnings = Vec::new();
    match configured_output_total {
        Some(expected) if expected != contract_total => warnings.push(format!(
            "本次 Run 使用 {contract_total} 个输出，与家族配置的 {expected} 个不同；已按本次实际计划归档。"
        )),
        None => warnings.push(
            "当前版本未声明 standalone_prompt_count；已按本次 Run 的输出总数归档。".into(),
        ),
        _ => {}
    }
    if let Some(expected) = manifest
        .pointer("/input_contract/reference_count")
        .and_then(Value::as_u64)
    {
        if request.references.len() as u64 != expected {
            warnings.push(format!(
                "本次 Run 使用 {} 张参考图，与家族配置建议的 {expected} 张不同；已按逐图确认的职责归档。",
                request.references.len()
            ));
        }
    }
    validate_text_fields(request)?;
    let planned = validate_shots(&request.planned_shots, &contract_shots, "计划机位")?;
    let mut generated_shots = HashSet::new();
    let mut canonical_generated = Vec::new();
    if request.generated.is_empty() || request.generated.len() > 60 {
        return Err("正式收件需要 1—60 张生成图。".into());
    }
    for item in &request.generated {
        if !planned.contains(&item.shot) || !generated_shots.insert(item.shot.clone()) {
            return Err(format!("生成图机位未计划或重复：{}", item.shot));
        }
        canonical_generated.push(validate_source_path(&item.source_path)?);
    }
    let mut canonical_references = Vec::new();
    let mut role_sequences = HashSet::new();
    for item in &request.references {
        validate_role(item)?;
        if !role_sequences.insert((item.role_id.clone(), item.sequence)) {
            return Err(format!("参考职责 {} 的顺序重复。", item.role_id));
        }
        canonical_references.push(validate_source_path(&item.source_path)?);
    }
    let mut all_sources = HashSet::new();
    for path in canonical_references
        .iter()
        .chain(canonical_generated.iter())
    {
        if !all_sources.insert(path.to_string_lossy().to_ascii_lowercase()) {
            return Err("同一来源不能同时或重复用作多张待导入图片。".into());
        }
    }
    match request.case_mode.as_str() {
        "none" if !request.references.is_empty() || request.case_reference.is_some() => {
            return Err("不关联 Case 时不能同时提交参考图或 Case 引用。".into());
        }
        "none" => {}
        "new" if request.references.is_empty() => {
            return Err("创建新 Case 至少需要一张参考图。".into());
        }
        "new" => {}
        "reuse" => {
            let requested = request
                .case_reference
                .as_deref()
                .ok_or("复用 Case 时缺少稳定引用。")?;
            let found = registry.evaluation_cases.iter().any(|item| {
                format!("{}@{}", item.case_id, item.version) == requested
                    && item.prompt_family == prompt_id
            });
            if !found {
                return Err(format!("待复用 Case 未登记或不属于当前家族：{requested}"));
            }
        }
        _ => return Err("Case 决策必须是创建新 Case 或人工确认复用。".into()),
    }
    let mut prompt_shots = HashSet::new();
    if contract_total == 1 && request.prompts.len() > 1 {
        return Err("单张结果请保留一份最终使用的提示词。".into());
    }
    for prompt in &request.prompts {
        if prompt.name.trim().is_empty()
            || prompt.name.chars().count() > 240
            || prompt.content.len() > 2 * 1024 * 1024
        {
            return Err("提示词文件名称为空、过长或内容超过 2 MB。".into());
        }
        if let Some(shot) = prompt.shot.as_deref().filter(|value| !value.is_empty()) {
            if !prompt_shots.insert(shot) {
                return Err(format!(
                    "多份提示词关联了同一编号：{shot}。请保留最终使用的一份。"
                ));
            }
            if !contract_shots.iter().any(|value| value == shot) {
                return Err(format!("提示词机位超出 Prompt 契约：{shot}"));
            }
        }
    }
    if request.prompts.len() > 20 {
        return Err("提示词来源最多 20 个。".into());
    }
    let run_id = next_run_id(&root.join("evaluations/runs"), &request.generation_date)?;
    Ok(ImportContext {
        root,
        prompt_fingerprint: resource_current::hash(&manifest),
        prompt_id: prompt_id.into(),
        run_id,
        canonical_references,
        canonical_generated,
        warnings,
    })
}

fn stage_package(context: &ImportContext, request: &QuickIntakeRequest) -> Result<PathBuf, String> {
    let inbox = context.root.join("inbox");
    fs::create_dir_all(&inbox).map_err(|error| format!("无法创建仓库投递箱：{error}"))?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("无法生成投递包编号：{error}"))?
        .as_nanos();
    let name = format!(
        "yuancipu-{}-{:x}",
        request.generation_date.replace('-', ""),
        nonce
    );
    let partial = inbox.join(format!(".{name}.partial"));
    let final_path = inbox.join(&name);
    if partial.exists() || final_path.exists() {
        return Err("投递包编号发生冲突，请重试。".into());
    }
    let operation = (|| {
        fs::create_dir(&partial).map_err(|error| format!("无法创建临时投递包：{error}"))?;
        let mut role_groups: BTreeMap<&str, Vec<(usize, &QuickIntakeReference)>> = BTreeMap::new();
        for (index, reference) in request.references.iter().enumerate() {
            role_groups
                .entry(&reference.role_id)
                .or_default()
                .push((index, reference));
        }
        let references_root = partial.join("references");
        let mut role_entries = Vec::new();
        for (role_id, mut items) in role_groups {
            items.sort_by_key(|(_, item)| item.sequence);
            let role_root = references_root.join(role_id);
            fs::create_dir_all(&role_root)
                .map_err(|error| format!("无法创建参考职责目录：{error}"))?;
            let mut images = Vec::new();
            for (index, item) in items {
                let file_name =
                    staged_file_name(item.sequence, &context.canonical_references[index])?;
                fs::copy(
                    &context.canonical_references[index],
                    role_root.join(&file_name),
                )
                .map_err(|error| format!("无法复制参考图到投递包：{error}"))?;
                images.push(RoleManifestImage {
                    sequence: item.sequence,
                    file_name,
                });
            }
            let display_name = request
                .references
                .iter()
                .find(|item| item.role_id == role_id)
                .map(|item| item.display_name.as_str())
                .unwrap_or(role_id);
            role_entries.push(RoleManifestEntry {
                id: role_id,
                display_name,
                description: "",
                required: true,
                images,
            });
        }
        if !role_entries.is_empty() {
            write_json(
                &references_root.join("roles.json"),
                &RoleManifest {
                    schema_version: 1,
                    roles: role_entries,
                },
            )?;
        }
        for (index, generated) in request.generated.iter().enumerate() {
            let extension = context.canonical_generated[index]
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or("png")
                .to_ascii_lowercase();
            fs::copy(
                &context.canonical_generated[index],
                partial.join(format!("{}.{}", generated.shot, extension)),
            )
            .map_err(|error| format!("无法复制生成图到投递包：{error}"))?;
        }
        if !request.prompts.is_empty() {
            let prompt_document = build_prompt_document(&request.prompts);
            fs::write(partial.join("prompts.md"), prompt_document.as_bytes())
                .map_err(|error| format!("无法写入 prompts.md：{error}"))?;
        }
        fs::write(
            partial.join("info.txt"),
            build_info_document(request).as_bytes(),
        )
        .map_err(|error| format!("无法写入 info.txt：{error}"))?;
        fs::rename(&partial, &final_path)
            .map_err(|error| format!("无法完成投递包原子就位：{error}"))?;
        Ok::<(), String>(())
    })();
    if let Err(error) = operation {
        let _ = fs::remove_dir_all(&partial);
        return Err(error);
    }
    Ok(final_path)
}

fn parse_prompt_reference(value: &str) -> Result<(&str, &str, &str), String> {
    let (prompt_id, remainder) = value.split_once('@').ok_or("Prompt 引用缺少 @。")?;
    let (version, language) = remainder
        .split_once('#')
        .ok_or("Prompt 引用缺少语言选择器。")?;
    let prompt_safe = prompt_id.starts_with("MP-")
        && prompt_id.len() <= 100
        && prompt_id
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-');
    let version_safe = !version.is_empty()
        && version.len() <= 64
        && version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-');
    if !prompt_safe || !version_safe || !matches!(language, "zh-CN" | "en-US") {
        return Err(format!("Prompt 稳定引用无效：{value}"));
    }
    Ok((prompt_id, version, language))
}

fn validate_text_fields(request: &QuickIntakeRequest) -> Result<(), String> {
    if request.run_name.trim().is_empty() || request.run_name.chars().count() > 200 {
        return Err("Run 名称不能为空或超过 200 字。".into());
    }
    for (label, value, limit) in [
        ("思考模型", request.reasoning_model.as_str(), 200),
        ("生图平台", request.image_platform.as_str(), 200),
        ("生图模型", request.image_model.as_str(), 200),
        ("批次变体码", request.batch_code.as_str(), 120),
        ("重试信息", request.retry_mode.as_str(), 120),
    ] {
        if value.chars().count() > limit {
            return Err(format!("{label}不能超过 {limit} 字。"));
        }
    }
    if request.notes.chars().count() > 10_000 {
        return Err("整组备注超过 10000 字。".into());
    }
    if request.generation_date.len() != 10
        || request.generation_date.as_bytes().get(4) != Some(&b'-')
        || request.generation_date.as_bytes().get(7) != Some(&b'-')
        || !request
            .generation_date
            .chars()
            .enumerate()
            .all(|(index, character)| index == 4 || index == 7 || character.is_ascii_digit())
    {
        return Err("生成日期必须使用 YYYY-MM-DD。".into());
    }
    Ok(())
}

fn validate_shots(
    values: &[String],
    contract: &[String],
    label: &str,
) -> Result<HashSet<String>, String> {
    if values.is_empty() {
        return Err(format!("{label}不能为空。"));
    }
    let mut result = HashSet::new();
    for value in values {
        if !contract.iter().any(|item| item == value) {
            return Err(format!(
                "{label}编号 {value} 超出本次 Run 的输出范围；允许的编号：{}。请调整本次输出总数后重试。",
                contract.join("、")
            ));
        }
        if !result.insert(value.clone()) {
            return Err(format!("{label}编号重复：{value}。"));
        }
    }
    Ok(result)
}

fn validate_role(item: &QuickIntakeReference) -> Result<(), String> {
    if item.role_id.len() < 2
        || item.role_id.len() > 64
        || !item
            .role_id
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase())
        || !item
            .role_id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(format!("参考职责 ID 无效：{}", item.role_id));
    }
    if item.display_name.trim().is_empty()
        || item.display_name.chars().count() > 80
        || !(1..=9999).contains(&item.sequence)
    {
        return Err(format!("参考职责名称或顺序无效：{}", item.role_id));
    }
    Ok(())
}

fn validate_source_path(value: &str) -> Result<PathBuf, String> {
    let source = PathBuf::from(value);
    let metadata =
        fs::symlink_metadata(&source).map_err(|error| format!("无法访问待导入图片：{error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("待导入图片必须是普通文件，不能是符号链接。".into());
    }
    let canonical = source
        .canonicalize()
        .map_err(|error| format!("无法解析待导入图片：{error}"))?;
    validate_explicit_image(&canonical)?;
    Ok(canonical)
}

fn next_run_id(root: &Path, date: &str) -> Result<String, String> {
    let date = date.replace('-', "");
    let prefix = format!("RUN-{date}-");
    let mut maximum = 0u32;
    for entry in fs::read_dir(root)
        .map_err(|error| format!("无法读取 Run 目录：{error}"))?
        .filter_map(Result::ok)
    {
        if let Some(number) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.strip_prefix(&prefix))
            .and_then(|value| value.parse::<u32>().ok())
        {
            maximum = maximum.max(number);
        }
    }
    if maximum >= 999 {
        return Err(format!("{date} 的 Run 编号已用完。"));
    }
    Ok(format!("{prefix}{:03}", maximum + 1))
}

fn staged_file_name(sequence: u32, source: &Path) -> Result<String, String> {
    let original = source
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or("参考图文件名不是有效文本。")?;
    let sanitized = original
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .take(120)
        .collect::<String>();
    Ok(format!("{sequence:04}-{sanitized}"))
}

fn build_prompt_document(prompts: &[QuickIntakePrompt]) -> String {
    if let [prompt] = prompts {
        if prompt.shot.as_deref().unwrap_or_default().is_empty() {
            return format!("{}\n", prompt.content.trim());
        }
    }
    let mut output = String::new();
    for prompt in prompts
        .iter()
        .filter(|item| item.shot.as_deref().unwrap_or_default().is_empty())
    {
        output.push_str(&format!(
            "# 原始整组输出：{}\n\n{}\n\n",
            one_line(&prompt.name),
            prompt.content.trim()
        ));
    }
    let mut assigned = prompts
        .iter()
        .filter_map(|item| {
            item.shot
                .as_deref()
                .filter(|value| !value.is_empty())
                .map(|shot| (shot, item))
        })
        .collect::<Vec<_>>();
    assigned.sort_by_key(|(shot, _)| *shot);
    for (shot, prompt) in assigned {
        output.push_str(&format!(
            "[PROMPT {shot} | 元词谱导入：{}]\n{}\n\n",
            one_line(&prompt.name),
            prompt.content.trim()
        ));
    }
    output
}

fn build_info_document(request: &QuickIntakeRequest) -> String {
    let case = if request.case_mode == "reuse" {
        request.case_reference.as_deref().unwrap_or_default()
    } else {
        ""
    };
    format!(
        "元提示词版本：{}\n参考案例：{}\n思考模型：{}\n生图平台：{}\n生图模型：{}\n生成语言：{}\n生成日期：{}\n收件输出总数：{}\n计划测试机位：{}\n已生成机位：{}\nRun名称：{}\n批次变体码：{}\n是否重试：{}\n备注：{}\n",
        request.prompt_reference.trim(),
        case,
        one_line(&request.reasoning_model),
        one_line(&request.image_platform),
        one_line(&request.image_model),
        request
            .prompt_reference
            .split_once('#')
            .map(|(_, value)| value)
            .unwrap_or_default(),
        request.generation_date,
        request.output_total,
        request.planned_shots.join(","),
        request
            .generated
            .iter()
            .map(|item| item.shot.as_str())
            .collect::<Vec<_>>()
            .join(","),
        one_line(&request.run_name),
        one_line(&request.batch_code),
        one_line(&request.retry_mode),
        one_line(&request.notes)
    )
}

fn one_line(value: &str) -> String {
    value.replace(['\r', '\n'], " ").trim().to_string()
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("无法创建 JSON 目录：{error}"))?;
    }
    let mut bytes =
        serde_json::to_vec_pretty(value).map_err(|error| format!("无法生成 JSON：{error}"))?;
    bytes.push(b'\n');
    fs::write(path, bytes).map_err(|error| format!("无法写入 {}：{error}", path.display()))
}

fn read_json_value(path: &Path) -> Result<Value, String> {
    serde_json::from_str(&read_json_text(path)?)
        .map_err(|error| format!("JSON 无法解析 {}：{error}", path.display()))
}

fn read_json_text(path: &Path) -> Result<String, String> {
    let content = fs::read_to_string(path)
        .map_err(|error| format!("无法读取 {}：{error}", path.display()))?;
    Ok(content
        .strip_prefix('\u{feff}')
        .unwrap_or(&content)
        .to_owned())
}

fn child_directories(root: &Path) -> Result<HashSet<String>, String> {
    Ok(fs::read_dir(root)
        .map_err(|error| format!("无法读取对象目录：{error}"))?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect())
}

fn rollback_import(
    registry_path: &Path,
    registry: &[u8],
    state_path: &Path,
    state: Option<&[u8]>,
    runs_root: &Path,
    runs_before: &HashSet<String>,
    cases_root: &Path,
    cases_before: &HashSet<String>,
) {
    let _ = fs::write(registry_path, registry);
    match state {
        Some(bytes) => {
            let _ = fs::write(state_path, bytes);
        }
        None => {
            let _ = fs::remove_file(state_path);
        }
    }
    remove_new_children(runs_root, runs_before);
    remove_new_children(cases_root, cases_before);
}

fn remove_new_children(root: &Path, before: &HashSet<String>) {
    let Ok(canonical_root) = root.canonicalize() else {
        return;
    };
    let Ok(entries) = fs::read_dir(&canonical_root) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if before.contains(&name) || !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let path = entry.path();
        if path.parent() == Some(canonical_root.as_path()) {
            let _ = fs::remove_dir_all(path);
        }
    }
}

fn decode_process_output(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xff, 0xfe]) {
        return String::from_utf16_lossy(
            &bytes[2..]
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect::<Vec<_>>(),
        );
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn command_compatible_path(path: &Path) -> PathBuf {
    let value = path.to_string_lossy();
    if let Some(remainder) = value.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{remainder}"));
    }
    if let Some(remainder) = value.strip_prefix(r"\\?\") {
        return PathBuf::from(remainder);
    }
    path.to_path_buf()
}

fn process_warnings(value: &str) -> Vec<String> {
    value
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(20)
        .map(str::to_string)
        .collect()
}

fn concise_process_error(stderr: &str, stdout: &str) -> String {
    let value = if stderr.trim().is_empty() {
        stdout
    } else {
        stderr
    };
    let lines = value
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(8)
        .collect::<Vec<_>>()
        .join(" ");
    if lines.is_empty() {
        String::new()
    } else {
        format!(" 原因：{lines}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn current_repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .canonicalize()
            .expect("repository")
    }

    fn copy_tree(source: &Path, destination: &Path) {
        fs::create_dir_all(destination).expect("destination");
        for entry in fs::read_dir(source)
            .expect("source directory")
            .filter_map(Result::ok)
        {
            let target = destination.join(entry.file_name());
            if entry.file_type().expect("type").is_dir() {
                copy_tree(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).expect("copy fixture");
            }
        }
    }

    #[test]
    fn builds_a_dynamic_role_package_without_modifying_sources() {
        let root = current_repository();
        let reference = root.join(
            "evaluations/cases/CASE-ECOM-TROUSERS-005/1.0.0/references/identity/01-identity.png",
        );
        let generated = root.join("evaluations/runs/RUN-20260825-001/generated-images/01.png");
        let temporary =
            std::env::temp_dir().join(format!("yuancipu-package-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temporary);
        fs::create_dir_all(temporary.join("inbox")).expect("temp inbox");
        let context = ImportContext {
            root: temporary.clone(),
            prompt_fingerprint: String::new(),
            prompt_id: "MP-ECOM-TROUSERS-001".into(),
            run_id: "RUN-20260827-999".into(),
            canonical_references: vec![reference.clone()],
            canonical_generated: vec![generated],
            warnings: vec![],
        };
        let request = QuickIntakeRequest {
            prompt_reference: "MP-ECOM-TROUSERS-001@10.0.0#zh-CN".into(),
            case_mode: "new".into(),
            case_reference: None,
            references: vec![QuickIntakeReference {
                source_path: reference.to_string_lossy().into(),
                role_id: "lighting-mood".into(),
                display_name: "灯光氛围".into(),
                sequence: 1,
                save_as_default: true,
            }],
            generated: vec![QuickIntakeGenerated {
                source_path: String::new(),
                shot: "01".into(),
            }],
            prompts: vec![QuickIntakePrompt {
                name: "prompt-01.md".into(),
                content: "test".into(),
                shot: Some("01".into()),
            }],
            output_total: 9,
            planned_shots: vec!["01".into()],
            run_name: "test".into(),
            reasoning_model: "gpt".into(),
            image_platform: "local".into(),
            image_model: "image".into(),
            generation_date: "2026-08-27".into(),
            batch_code: "V01".into(),
            retry_mode: "否".into(),
            notes: String::new(),
            management_updated_at: None,
        };
        let package = stage_package(&context, &request).expect("package");
        let roles: Value = read_json_value(&package.join("references/roles.json")).expect("roles");
        assert_eq!(
            roles.pointer("/roles/0/id").and_then(Value::as_str),
            Some("lighting-mood")
        );
        assert!(package.join("01.png").is_file());
        assert!(reference.is_file());
        fs::remove_dir_all(&temporary).expect("cleanup own test directory");
    }

    #[test]
    fn rejects_generated_shots_outside_the_plan() {
        let root = current_repository();
        let reference = root.join(
            "evaluations/cases/CASE-ECOM-TROUSERS-005/1.0.0/references/identity/01-identity.png",
        );
        let generated = root.join("evaluations/runs/RUN-20260825-001/generated-images/02.png");
        let request = QuickIntakeRequest {
            prompt_reference: "MP-ECOM-TROUSERS-001@10.0.0#zh-CN".into(),
            case_mode: "new".into(),
            case_reference: None,
            references: vec![QuickIntakeReference {
                source_path: reference.to_string_lossy().into(),
                role_id: "identity".into(),
                display_name: "人物身份".into(),
                sequence: 1,
                save_as_default: false,
            }],
            generated: vec![QuickIntakeGenerated {
                source_path: generated.to_string_lossy().into(),
                shot: "02".into(),
            }],
            prompts: vec![],
            output_total: 9,
            planned_shots: vec!["01".into()],
            run_name: "test".into(),
            reasoning_model: "gpt".into(),
            image_platform: "local".into(),
            image_model: "image".into(),
            generation_date: "2026-08-27".into(),
            batch_code: "V01".into(),
            retry_mode: "否".into(),
            notes: String::new(),
            management_updated_at: None,
        };
        let error = prepare_context(&root, &request).err().expect("must reject");
        assert!(error.contains("未计划或重复"));
    }

    #[test]
    fn rollback_removes_only_objects_created_by_the_failed_intake() {
        let temporary =
            std::env::temp_dir().join(format!("yuancipu-rollback-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temporary);
        let runs = temporary.join("evaluations/runs");
        let cases = temporary.join("evaluations/cases");
        fs::create_dir_all(runs.join("RUN-KEEP")).expect("existing run");
        fs::create_dir_all(cases.join("CASE-KEEP")).expect("existing case");
        fs::create_dir_all(temporary.join(".fr-meta-prompt")).expect("state parent");
        let registry = temporary.join("registry.json");
        fs::write(&registry, b"before").expect("registry");
        let state = temporary.join(".fr-meta-prompt/state.json");
        let runs_before = child_directories(&runs).expect("runs snapshot");
        let cases_before = child_directories(&cases).expect("cases snapshot");
        fs::create_dir_all(runs.join("RUN-NEW")).expect("new run");
        fs::create_dir_all(cases.join("CASE-NEW")).expect("new case");
        fs::write(&registry, b"after").expect("changed registry");
        fs::write(&state, b"new state").expect("new state");
        rollback_import(
            &registry,
            b"before",
            &state,
            None,
            &runs,
            &runs_before,
            &cases,
            &cases_before,
        );
        assert_eq!(fs::read(&registry).expect("restored"), b"before");
        assert!(runs.join("RUN-KEEP").is_dir() && !runs.join("RUN-NEW").exists());
        assert!(cases.join("CASE-KEEP").is_dir() && !cases.join("CASE-NEW").exists());
        assert!(!state.exists());
        fs::remove_dir_all(&temporary).expect("cleanup own test directory");
    }

    #[test]
    fn imports_one_partial_run_in_an_isolated_repository() {
        verify_isolated_intake("MP-ECOM-TROUSERS-001", "10.0.0", 1, 9);
    }

    #[test]
    fn imports_single_output_with_zero_to_three_references() {
        for count in 0..=3 {
            verify_isolated_intake("MP-ECOM-REFSWAP-001", "1.0.0", count, 1);
        }
    }

    #[test]
    fn imports_twelve_output_run_without_references() {
        verify_isolated_intake("MP-ECOM-REFSWAP-001", "1.0.0", 0, 12);
    }

    fn verify_isolated_intake(
        prompt_id: &str,
        version: &str,
        reference_count: usize,
        output_count: usize,
    ) {
        let source_root = current_repository();
        let temporary = std::env::temp_dir().join(format!(
            "yuancipu-import-e2e-test-{}-{}-{}",
            std::process::id(),
            reference_count,
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(temporary.join("prompts")).expect("prompts");
        fs::create_dir_all(temporary.join("evaluations/runs")).expect("runs");
        fs::create_dir_all(temporary.join("evaluations/cases")).expect("cases");
        fs::create_dir_all(temporary.join("evaluations/comparisons")).expect("comparisons");
        fs::create_dir_all(temporary.join("scripts")).expect("scripts");
        fs::create_dir_all(temporary.join("config")).expect("config");
        fs::create_dir_all(temporary.join(".codex/skills/fr-meta-prompt-manager/scripts"))
            .expect("skill scripts");
        fs::copy(source_root.join("AGENTS.md"), temporary.join("AGENTS.md")).expect("agents");
        for script in [
            "Import-EvaluationRun.ps1",
            "Import-EvaluationCase.ps1",
            "Test-PromptRepository.ps1",
        ] {
            fs::copy(
                source_root.join("scripts").join(script),
                temporary.join("scripts").join(script),
            )
            .expect("script");
        }
        fs::copy(
            source_root.join("config/fr-meta-prompt-workflow.json"),
            temporary.join("config/fr-meta-prompt-workflow.json"),
        )
        .expect("config");
        if output_count == 12 {
            fs::create_dir_all(temporary.join(".fr-meta-prompt")).expect("state directory");
            write_json(
                &temporary.join(".fr-meta-prompt/state.json"),
                &serde_json::json!({
                    "schema_version": 1,
                    "active_prompt_reference": null,
                    "active_case_reference": "CASE-OLD-ACTIVE@1.0.0",
                    "active_language": "zh-CN",
                    "last_run_id": null,
                    "last_evaluated_run_id": null,
                    "pending_run_ids": [],
                    "pending_git_commit": false,
                    "updated_at": null
                }),
            )
            .expect("state");
        }
        fs::copy(
            source_root.join(".codex/skills/fr-meta-prompt-manager/scripts/Invoke-QuickIntake.ps1"),
            temporary.join(".codex/skills/fr-meta-prompt-manager/scripts/Invoke-QuickIntake.ps1"),
        )
        .expect("quick intake");
        copy_tree(
            &source_root.join("templates/evaluation"),
            &temporary.join("templates/evaluation"),
        );
        copy_tree(
            &source_root.join(format!("prompts/{prompt_id}")),
            &temporary.join(format!("prompts/{prompt_id}")),
        );
        let mut registry: Value =
            read_json_value(&source_root.join("registry.json")).expect("registry");
        let family = registry
            .get("prompt_families")
            .and_then(Value::as_array)
            .expect("families")
            .iter()
            .find(|item| item.get("prompt_id").and_then(Value::as_str) == Some(prompt_id))
            .expect("family")
            .clone();
        registry["prompt_families"] = Value::Array(vec![family]);
        registry["evaluation_cases"] = Value::Array(vec![]);
        registry["evaluation_runs"] = Value::Array(vec![]);
        registry["comparisons"] = Value::Array(vec![]);
        write_json(&temporary.join("registry.json"), &registry).expect("temp registry");

        let manifest_path = temporary.join(format!(
            "prompts/{prompt_id}/versions/{version}/manifest.json"
        ));
        if output_count == 1 {
            let mut manifest = read_json_value(&manifest_path).unwrap();
            if reference_count == 0 {
                manifest["input_contract"]
                    .as_object_mut()
                    .unwrap()
                    .remove("reference_count");
            } else {
                manifest["input_contract"]["reference_count"] = serde_json::json!(reference_count);
            }
            write_json(&manifest_path, &manifest).unwrap();
        }
        let sources = temporary.join("test-sources");
        fs::create_dir(&sources).unwrap();
        let references = (0..reference_count)
            .map(|index| {
                let path = sources.join(format!("reference-{index}.png"));
                image::RgbImage::from_pixel(64, 96, image::Rgb([30 + index as u8 * 40, 100, 160]))
                    .save(&path)
                    .unwrap();
                QuickIntakeReference {
                    source_path: path.to_string_lossy().into(),
                    role_id: format!("input-{}", index + 1),
                    display_name: format!("参考图 {}", index + 1),
                    sequence: 1,
                    save_as_default: false,
                }
            })
            .collect::<Vec<_>>();
        let source_before = references
            .iter()
            .map(|item| fs::read(&item.source_path).unwrap())
            .collect::<Vec<_>>();
        let generated =
            source_root.join("evaluations/runs/RUN-20260825-001/generated-images/01.png");
        let request = QuickIntakeRequest {
            prompt_reference: format!("{prompt_id}@{version}#zh-CN"),
            case_mode: if reference_count == 0 { "none" } else { "new" }.into(),
            case_reference: None,
            references,
            generated: vec![QuickIntakeGenerated {
                source_path: generated.to_string_lossy().into(),
                shot: "01".into(),
            }],
            prompts: vec![QuickIntakePrompt {
                name: "prompt-01.md".into(),
                content: "isolated prompt".into(),
                shot: if output_count == 1 {
                    None
                } else {
                    Some("01".into())
                },
            }],
            output_total: output_count,
            planned_shots: vec!["01".into()],
            run_name: "隔离收件测试".into(),
            reasoning_model: if output_count == 12 { "" } else { "gpt5.6" }.into(),
            image_platform: if output_count == 12 {
                ""
            } else {
                "runninghub.cn"
            }
            .into(),
            image_model: if output_count == 12 {
                ""
            } else {
                "gpt image 2"
            }
            .into(),
            generation_date: "2026-08-27".into(),
            batch_code: if output_count == 12 { "" } else { "VTEST" }.into(),
            retry_mode: if output_count == 12 { "" } else { "否" }.into(),
            notes: "只写临时仓库".into(),
            management_updated_at: None,
        };
        if output_count == 1 {
            let mut invalid = request.clone();
            invalid.planned_shots.push("02".into());
            assert!(
                prepare_context(&temporary, &invalid)
                    .err()
                    .unwrap()
                    .contains("超出本次 Run 的输出范围")
            );
            if reference_count > 0 {
                invalid = request.clone();
                invalid.references.push(request.references[0].clone());
                assert!(
                    prepare_context(&temporary, &invalid)
                        .err()
                        .unwrap()
                        .contains("顺序重复")
                );
            }
            invalid = request.clone();
            invalid.generated.push(request.generated[0].clone());
            assert!(
                prepare_context(&temporary, &invalid)
                    .err()
                    .unwrap()
                    .contains("重复")
            );
            invalid = request.clone();
            invalid.prompts.push(request.prompts[0].clone());
            assert!(
                prepare_context(&temporary, &invalid)
                    .err()
                    .unwrap()
                    .contains("一份")
            );
            assert_eq!(
                fs::read_dir(temporary.join("evaluations/runs"))
                    .unwrap()
                    .count(),
                0
            );
        }
        let result = execute_quick_intake_path(&temporary, &request).expect("isolated intake");
        assert_eq!(result.generated_count, 1);
        assert_eq!(result.planned_count, 1);
        assert_eq!(result.coverage, 1.0);
        assert_eq!(result.created_case, reference_count > 0);
        assert_eq!(result.case_reference.is_some(), reference_count > 0);
        assert!(
            temporary
                .join(format!("evaluations/runs/{}/run.json", result.run_id))
                .is_file()
        );
        assert_eq!(result.contract_total, output_count);
        assert_eq!(
            result.run_mode,
            if output_count == 1 { "full" } else { "partial" }
        );
        assert_eq!(
            result.prompt_artifacts,
            if output_count == 1 { "full" } else { "partial" }
        );
        let run_root = temporary.join(format!("evaluations/runs/{}", result.run_id));
        let run = read_json_value(&run_root.join("run.json")).unwrap();
        assert_eq!(run["shot_contract"]["total_shots"], output_count);
        assert_eq!(run["shot_results"].as_object().unwrap().len(), output_count);
        if output_count == 12 {
            assert_eq!(run["reasoning_model"]["model"], "");
            assert_eq!(run["image_generation"]["platform"], "");
            assert_eq!(run["image_generation"]["model"], "");
        }
        let board = image::image_dimensions(run_root.join("contact-sheet.jpg")).unwrap();
        assert_eq!(board.0, 400, "one generated image uses one column");
        if output_count == 1 {
            assert!(
                fs::read_to_string(
                    run_root.join("reasoning-output/individual-prompts/prompt-01.md")
                )
                .unwrap()
                .contains("isolated prompt")
            );
        }
        for (index, item) in request.references.iter().enumerate() {
            assert_eq!(fs::read(&item.source_path).unwrap(), source_before[index]);
        }
        assert!(generated.is_file());
        assert!(temporary.starts_with(std::env::temp_dir()));
        fs::remove_dir_all(&temporary).expect("cleanup isolated repository");
    }
}
