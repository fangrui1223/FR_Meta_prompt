use crate::{
    error::CommandError, indexer::resolve_registered_path, repository::validate_repository_path,
};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};
use time::{OffsetDateTime, format_description};

const MAX_JSON_BYTES: u64 = 2 * 1024 * 1024;
const MAX_MODULE_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModularPackageSummary {
    pub present: bool,
    pub stable_reference: String,
    pub modular_state: String,
    pub architecture: String,
    pub source_language: String,
    pub synced_languages: Vec<String>,
    pub modules: Vec<ModularModuleSummary>,
    pub resource_lock: ModularResourceLockSummary,
    pub build: Option<ModularBuildSummary>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModularModuleSummary {
    pub name: String,
    pub start_line: Option<u64>,
    pub end_line: Option<u64>,
    pub source_kind: String,
    pub editable: bool,
    pub languages: Vec<ModularModuleLanguageSummary>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModularModuleLanguageSummary {
    pub language: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModularResourceLockSummary {
    pub present: bool,
    pub state: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModularBuildSummary {
    pub build_id: String,
    pub generated_at: String,
    pub validation_state: String,
    pub baseline_state: String,
    pub direct_edit_detected: bool,
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModularModuleBody {
    pub stable_reference: String,
    pub language: String,
    pub name: String,
    pub relative_path: String,
    pub byte_length: u64,
    pub sha256: String,
    pub body: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingModularChangeSet {
    pub change_id: String,
    pub status: String,
    pub workspace: String,
    pub task: String,
}

#[tauri::command]
pub fn read_modular_package_summary(
    repository_path: String,
    prompt_id: String,
    version: String,
) -> Result<ModularPackageSummary, CommandError> {
    read_modular_package_summary_path(Path::new(&repository_path), &prompt_id, &version)
        .map_err(|message| CommandError::new("modular_package_read_failed", message, true))
}

#[tauri::command]
pub fn read_modular_module(
    repository_path: String,
    prompt_id: String,
    version: String,
    language: String,
    module_name: String,
) -> Result<ModularModuleBody, CommandError> {
    read_modular_module_path(
        Path::new(&repository_path),
        &prompt_id,
        &version,
        &language,
        &module_name,
    )
    .map_err(|message| CommandError::new("modular_module_read_failed", message, true))
}

#[tauri::command]
pub fn create_modular_change_set(
    repository_path: String,
    prompt_id: String,
    parent_version: String,
    proposed_version: String,
    language: String,
    module_name: String,
    summary: String,
    body: String,
) -> Result<PendingModularChangeSet, CommandError> {
    create_modular_change_set_path(
        Path::new(&repository_path),
        &prompt_id,
        &parent_version,
        &proposed_version,
        &language,
        &module_name,
        &summary,
        &body,
    )
    .map_err(|message| CommandError::new("modular_change_set_failed", message, true))
}

fn read_modular_package_summary_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
) -> Result<ModularPackageSummary, String> {
    let version_root = registered_version_root(repository_path, prompt_id, version)?;
    let stable_reference = format!("{prompt_id}@{version}#source");
    let assembly_path = version_root.join("source/assembly.json");
    if !assembly_path.is_file() {
        return Ok(ModularPackageSummary {
            present: false,
            stable_reference,
            modular_state: "legacy".into(),
            architecture: "legacy".into(),
            source_language: String::new(),
            synced_languages: Vec::new(),
            modules: Vec::new(),
            resource_lock: ModularResourceLockSummary {
                present: false,
                state: "not_applicable".into(),
            },
            build: None,
        });
    }

    let assembly = read_json_limited(&assembly_path, "assembly.json")?;
    validate_package_identity(&assembly, prompt_id, version)?;
    let source_language = required_text(&assembly, "source_language")?.to_string();
    let synced_languages = assembly
        .get("synced_languages")
        .and_then(Value::as_array)
        .ok_or("assembly.json 缺少 synced_languages。")?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or("synced_languages 必须是字符串数组。")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let module_map_path = version_root.join("source/module-map.json");
    let module_map = read_json_limited(&module_map_path, "module-map.json")?;
    validate_package_identity(&module_map, prompt_id, version)?;
    let modules = collect_module_summaries(&version_root, &assembly, &module_map)?;

    let resource_lock_path = version_root.join("source/resource-lock.json");
    let resource_lock = if resource_lock_path.is_file() {
        match read_json_limited(&resource_lock_path, "resource-lock.json") {
            Ok(value) if validate_package_identity(&value, prompt_id, version).is_ok() => {
                ModularResourceLockSummary {
                    present: true,
                    state: "ready".into(),
                }
            }
            _ => ModularResourceLockSummary {
                present: true,
                state: "invalid".into(),
            },
        }
    } else {
        ModularResourceLockSummary {
            present: false,
            state: "missing".into(),
        }
    };
    let build_path = version_root.join("source/generated-artifacts.json");
    let build = if build_path.is_file() {
        Some(parse_build_summary(
            &read_json_limited(&build_path, "generated-artifacts.json")?,
            prompt_id,
            version,
        )?)
    } else {
        None
    };
    Ok(ModularPackageSummary {
        present: true,
        stable_reference,
        modular_state: required_text(&assembly, "modular_state")?.to_string(),
        architecture: assembly.get("architecture").and_then(Value::as_str).unwrap_or("legacy").to_string(),
        source_language,
        synced_languages,
        modules,
        resource_lock,
        build,
    })
}

fn read_modular_module_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    language: &str,
    module_name: &str,
) -> Result<ModularModuleBody, String> {
    if !matches!(language, "zh-CN" | "en-US") {
        return Err("模块语言只允许 zh-CN 或 en-US。".into());
    }
    if module_name.is_empty()
        || module_name.len() > 120
        || !module_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    {
        return Err("模块名称格式不安全。".into());
    }
    let version_root = registered_version_root(repository_path, prompt_id, version)?;
    let assembly = read_json_limited(&version_root.join("source/assembly.json"), "assembly.json")?;
    validate_package_identity(&assembly, prompt_id, version)?;
    let ordered = assembly
        .pointer(&format!("/ordered_modules/{language}"))
        .and_then(Value::as_array)
        .ok_or_else(|| format!("assembly.json 未登记 {language} 模块。"))?;
    let relative = ordered
        .iter()
        .filter_map(Value::as_str)
        .find(|path| {
            Path::new(path).file_name().and_then(|name| name.to_str()) == Some(module_name)
        })
        .ok_or_else(|| format!("模块未在 assembly.json 中登记：{module_name}"))?;
    let module_path = resolve_version_file(&version_root, relative)?;
    let bytes = fs::read(&module_path).map_err(|error| format!("无法读取模块：{error}"))?;
    if bytes.len() as u64 > MAX_MODULE_BYTES {
        return Err("模块超过 2 MB 安全上限。".into());
    }
    let body = String::from_utf8(bytes.clone())
        .map_err(|error| format!("模块不是有效 UTF-8 文本：{error}"))?;
    Ok(ModularModuleBody {
        stable_reference: format!("{prompt_id}@{version}#source/{language}/{module_name}"),
        language: language.into(),
        name: module_name.into(),
        relative_path: relative.replace('\\', "/"),
        byte_length: bytes.len() as u64,
        sha256: format!("sha256:{:x}", Sha256::digest(&bytes)),
        body,
    })
}

fn collect_module_summaries(
    version_root: &Path,
    assembly: &Value,
    module_map: &Value,
) -> Result<Vec<ModularModuleSummary>, String> {
    let mapped = module_map
        .get("modules")
        .and_then(Value::as_array)
        .ok_or("module-map.json 缺少 modules。")?;
    let ordered = assembly
        .pointer("/ordered_modules/zh-CN")
        .and_then(Value::as_array)
        .ok_or("assembly.json 缺少中文模块顺序。")?;
    let mut result = Vec::with_capacity(ordered.len());
    for relative in ordered {
        let relative = relative.as_str().ok_or("中文模块路径必须是字符串。")?;
        let name = Path::new(relative)
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or("模块路径缺少文件名。")?;
        let map_entry = mapped
            .iter()
            .find(|item| item.get("name").and_then(Value::as_str) == Some(name))
            .ok_or_else(|| format!("module-map.json 缺少模块：{name}"))?;
        let mut languages = Vec::new();
        for language in ["zh-CN", "en-US"] {
            let expected_path = assembly
                .pointer(&format!("/ordered_modules/{language}"))
                .and_then(Value::as_array)
                .and_then(|items| {
                    items.iter().filter_map(Value::as_str).find(|path| {
                        Path::new(path).file_name().and_then(|value| value.to_str()) == Some(name)
                    })
                })
                .ok_or_else(|| format!("assembly.json 缺少 {language} 模块：{name}"))?;
            let bytes = fs::read(resolve_version_file(version_root, expected_path)?)
                .map_err(|error| format!("无法读取模块 {name}：{error}"))?;
            if bytes.len() as u64 > MAX_MODULE_BYTES {
                return Err(format!("模块 {name} 超过 2 MB 安全上限。"));
            }
            let actual_hash = format!("sha256:{:x}", Sha256::digest(&bytes));
            let expected_hash = map_entry
                .pointer(&format!("/{language}/sha256"))
                .and_then(Value::as_str)
                .ok_or("module-map.json 缺少模块哈希。")?;
            if actual_hash != expected_hash {
                return Err(format!(
                    "模块 {name} 的 {language} 哈希与 module-map.json 不一致。"
                ));
            }
            languages.push(ModularModuleLanguageSummary {
                language: language.into(),
                byte_length: bytes.len() as u64,
                sha256: actual_hash,
            });
        }
        result.push(ModularModuleSummary {
            name: name.into(),
            start_line: map_entry.get("start_line").and_then(Value::as_u64),
            end_line: map_entry.get("end_line").and_then(Value::as_u64),
            source_kind: assembly
                .pointer(&format!("/module_sources/{name}/kind"))
                .and_then(Value::as_str)
                .unwrap_or("legacy_shadow")
                .into(),
            editable: assembly
                .pointer(&format!("/module_sources/{name}/editable"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            languages,
        });
    }
    Ok(result)
}

#[allow(clippy::too_many_arguments)]
fn create_modular_change_set_path(
    repository_path: &Path,
    prompt_id: &str,
    parent_version: &str,
    proposed_version: &str,
    language: &str,
    module_name: &str,
    summary: &str,
    body: &str,
) -> Result<PendingModularChangeSet, String> {
    validate_identifier(prompt_id, parent_version)?;
    validate_identifier(prompt_id, proposed_version)?;
    if !matches!(language, "zh-CN" | "en-US") {
        return Err("模块语言只允许 zh-CN 或 en-US。".into());
    }
    if summary.trim().is_empty() || summary.chars().count() > 4000 {
        return Err("变更说明必须为 1—4000 个字符。".into());
    }
    if body.as_bytes().len() > MAX_MODULE_BYTES as usize {
        return Err("模块正文超过 2 MB 安全上限。".into());
    }
    if module_name.is_empty()
        || module_name.len() > 120
        || !module_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    {
        return Err("模块名称格式不安全。".into());
    }

    let repository = validate_repository_path(repository_path)?;
    let repository_root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let version_root = registered_version_root(repository_path, prompt_id, parent_version)?;
    let assembly = read_json_limited(&version_root.join("source/assembly.json"), "assembly.json")?;
    if !matches!(assembly.get("schema_version").and_then(Value::as_u64), Some(2 | 3)) {
        return Err("只有 v2/v3 模块包可以创建表单化 pending 变更集。".into());
    }
    let source = assembly
        .pointer(&format!("/module_sources/{module_name}"))
        .ok_or_else(|| format!("模块未登记：{module_name}"))?;
    if source.get("editable").and_then(Value::as_bool) != Some(true) {
        return Err("该模块由数据或资源渲染，不能直接编辑；请编辑对应表单数据。".into());
    }
    let relative = assembly
        .pointer(&format!("/ordered_modules/{language}"))
        .and_then(Value::as_array)
        .and_then(|items| {
            items.iter().filter_map(Value::as_str).find(|path| {
                Path::new(path).file_name().and_then(|value| value.to_str()) == Some(module_name)
            })
        })
        .ok_or_else(|| format!("assembly.json 未登记 {language} 模块：{module_name}"))?;
    resolve_version_file(&version_root, relative)?;
    let target_version = version_root
        .parent()
        .ok_or("版本目录结构无效。")?
        .join(proposed_version);
    if target_version.exists() {
        return Err(format!(
            "建议目标版本已经存在：{prompt_id}@{proposed_version}"
        ));
    }

    let now = OffsetDateTime::now_utc();
    let day = format!(
        "{:04}{:02}{:02}",
        now.year(),
        u8::from(now.month()),
        now.day()
    );
    let mut digest = Sha256::new();
    digest.update(prompt_id.as_bytes());
    digest.update(parent_version.as_bytes());
    digest.update(proposed_version.as_bytes());
    digest.update(module_name.as_bytes());
    digest.update(body.as_bytes());
    digest.update(now.unix_timestamp_nanos().to_le_bytes());
    let suffix = format!("{:x}", digest.finalize())[..6].to_ascii_uppercase();
    let change_id = format!("CHANGE-{day}-{suffix}");
    let workspace_relative = format!(".fr-meta-prompt/yuancipu/pending/{change_id}");
    let pending_root = repository_root.join(".fr-meta-prompt/yuancipu/pending");
    let final_workspace = pending_root.join(&change_id);
    let temporary_workspace = pending_root.join(format!(".{change_id}.tmp"));
    if final_workspace.exists() || temporary_workspace.exists() {
        return Err("变更集 ID 冲突，请重试。".into());
    }
    let body_relative = format!("modules/{language}/{module_name}");
    let timestamp = now
        .format(&format_description::well_known::Rfc3339)
        .map_err(|error| format!("无法生成时间戳：{error}"))?;
    let change_set = json!({
        "$schema": "../../../../schemas/yuancipu/modular-resources/pending-change-set.schema.json",
        "schema_version": 1,
        "resource_type": "pending_modular_change_set",
        "change_id": change_id,
        "prompt_id": prompt_id,
        "parent_version": parent_version,
        "proposed_version": proposed_version,
        "status": "pending",
        "summary": summary.trim(),
        "changes": [{"kind":"module","target":module_name,"language":language,"workspace_path":body_relative}],
        "created_at": timestamp,
        "updated_at": timestamp
    });
    let task = format!(
        "请在当前 FR_Meta_prompt 仓库中处理模块化 pending 变更集。\n\n- 变更集：{change_id}\n- 工作台：{workspace_relative}\n- 父版本：{prompt_id}@{parent_version}#{language}\n- 建议目标版本：{prompt_id}@{proposed_version}\n- 模块：{module_name}\n- 用户说明：{}\n\n执行要求：读取 AGENTS.md 和混合模块化计划书；先做影响分析，再以中文为母版完成英文语义同步；更新必要的数据、资源锁和 Manifest；资源型父版本必须通过 scripts/New-MetaPromptVersion.ps1 的统一资源编译路径创建新草稿，采用明确绑定的当前动作卡、当前动作集成员和当前版型卡；卡片待补充、待复核、删除或不兼容时停止，不回退、不漏卡。新资源草稿只修改 source/rules/ 中的双语规则来源，再运行 scripts/Complete-MetaPromptVersion.ps1；完成、更新活动 Prompt 或提交前运行 scripts/Test-MetaPromptResourceFreshness.ps1 检查该新版本。禁止通过父版旧资源锁或旧构建器绕过当前资源检查。普通无资源版本仍按其 assembly 构建器处理。不得直接覆盖父版本，不得发布、推荐、切换 canonical 或删除历史。\n",
        summary.trim()
    );

    fs::create_dir_all(temporary_workspace.join(format!("modules/{language}")))
        .map_err(|error| format!("无法创建 pending 工作台：{error}"))?;
    let write_result = (|| -> Result<(), String> {
        fs::write(temporary_workspace.join(&body_relative), body.as_bytes())
            .map_err(|error| format!("无法保存模块草稿：{error}"))?;
        fs::write(
            temporary_workspace.join("change-set.json"),
            serde_json::to_vec_pretty(&change_set)
                .map_err(|error| format!("无法序列化变更集：{error}"))?,
        )
        .map_err(|error| format!("无法保存变更集：{error}"))?;
        fs::write(temporary_workspace.join("codex-task.md"), task.as_bytes())
            .map_err(|error| format!("无法保存 Codex 任务：{error}"))?;
        fs::rename(&temporary_workspace, &final_workspace)
            .map_err(|error| format!("无法原子化提交 pending 工作台：{error}"))?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_dir_all(&temporary_workspace);
    }
    write_result?;

    Ok(PendingModularChangeSet {
        change_id,
        status: "pending".into(),
        workspace: workspace_relative,
        task,
    })
}

fn parse_build_summary(
    value: &Value,
    prompt_id: &str,
    version: &str,
) -> Result<ModularBuildSummary, String> {
    validate_package_identity(value, prompt_id, version)?;
    let strings = |key: &str| -> Result<Vec<String>, String> {
        value
            .get(key)
            .and_then(Value::as_array)
            .ok_or_else(|| format!("generated-artifacts.json 缺少 {key}。"))?
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("{key} 必须是字符串数组。"))
            })
            .collect()
    };
    Ok(ModularBuildSummary {
        build_id: required_text(value, "build_id")?.into(),
        generated_at: required_text(value, "generated_at")?.into(),
        validation_state: required_text(value, "validation_state")?.into(),
        baseline_state: value
            .pointer("/baseline_comparison/state")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .into(),
        direct_edit_detected: value
            .get("direct_edit_detected")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        blockers: strings("blockers")?,
        warnings: strings("warnings")?,
    })
}

fn registered_version_root(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
) -> Result<PathBuf, String> {
    validate_identifier(prompt_id, version)?;
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry = read_json_limited(&root.join("registry.json"), "registry.json")?;
    let registered = registry
        .get("prompt_families")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("prompt_id").and_then(Value::as_str) == Some(prompt_id))
        })
        .and_then(|family| family.get("versions").and_then(Value::as_array))
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("version").and_then(Value::as_str) == Some(version))
        })
        .ok_or_else(|| format!("未登记版本：{prompt_id}@{version}"))?;
    let manifest_path = resolve_registered_path(&root, required_text(registered, "manifest")?)?;
    let manifest = read_json_limited(&manifest_path, "manifest.json")?;
    validate_package_identity(&manifest, prompt_id, version)?;
    manifest_path
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "Manifest 缺少版本目录。".into())
}

fn resolve_version_file(version_root: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|part| matches!(part, Component::ParentDir | Component::Prefix(_)))
    {
        return Err("模块路径越出版本目录。".into());
    }
    let path = version_root
        .join(relative_path)
        .canonicalize()
        .map_err(|_| "模块文件不存在或无法访问。".to_string())?;
    if !path.starts_with(version_root) || !path.is_file() {
        return Err("模块路径越出版本目录或不是普通文件。".into());
    }
    Ok(path)
}

fn read_json_limited(path: &Path, label: &str) -> Result<Value, String> {
    let metadata = fs::metadata(path).map_err(|error| format!("无法读取 {label}：{error}"))?;
    if metadata.len() > MAX_JSON_BYTES {
        return Err(format!("{label} 超过 2 MB 安全上限。"));
    }
    serde_json::from_slice(&fs::read(path).map_err(|error| format!("无法读取 {label}：{error}"))?)
        .map_err(|error| format!("{label} 无法解析：{error}"))
}

fn validate_package_identity(value: &Value, prompt_id: &str, version: &str) -> Result<(), String> {
    if value.get("prompt_id").and_then(Value::as_str) != Some(prompt_id)
        || value.get("version").and_then(Value::as_str) != Some(version)
    {
        return Err("模块化文件身份与请求版本不一致。".into());
    }
    Ok(())
}

fn required_text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("缺少文本字段 {key}。"))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn current_repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn reads_shadow_package_with_a_passed_build() {
        let summary =
            read_modular_package_summary_path(&current_repository(), "MP-ECOM-TOPS-001", "6.0.0")
                .expect("shadow package should be readable");
        assert!(summary.present);
        assert_eq!(summary.modular_state, "shadow");
        assert_eq!(summary.modules.len(), 8);
        assert!(summary.resource_lock.present);
        assert_eq!(summary.resource_lock.state, "ready");
        let build = summary.build.expect("build report should exist");
        assert_eq!(build.validation_state, "passed");
        assert_eq!(build.baseline_state, "exact");
        assert!(build.blockers.is_empty());
    }

    #[test]
    fn reads_only_an_assembly_registered_module() {
        let module = read_modular_module_path(
            &current_repository(),
            "MP-ECOM-TOPS-001",
            "6.0.0",
            "zh-CN",
            "60-action-cards.md",
        )
        .expect("registered module should be readable");
        assert!(module.body.contains("P01"));
        assert!(module.body.contains("B08"));
        let error = read_modular_module_path(
            &current_repository(),
            "MP-ECOM-TOPS-001",
            "6.0.0",
            "zh-CN",
            "../prompt.zh-CN.md",
        )
        .expect_err("path-like module names must fail");
        assert!(error.contains("格式不安全"));
    }

    #[test]
    fn reads_v2_editability_and_rejects_generated_module_changes() {
        let summary =
            read_modular_package_summary_path(&current_repository(), "MP-ECOM-TOPS-001", "6.2.0")
                .expect("v2 package should be readable");
        assert_eq!(
            summary.modules.iter().filter(|item| item.editable).count(),
            6
        );
        assert_eq!(
            summary
                .modules
                .iter()
                .find(|item| item.name == "40-rotation-and-shot-duties.md")
                .expect("M40 should exist")
                .source_kind,
            "template_data"
        );
        assert!(
            !summary
                .modules
                .iter()
                .find(|item| item.name == "60-action-cards.md")
                .expect("M60 should exist")
                .editable
        );
        let error = create_modular_change_set_path(
            &current_repository(),
            "MP-ECOM-TOPS-001",
            "6.2.0",
            "99.99.99",
            "zh-CN",
            "60-action-cards.md",
            "must be rejected",
            "not written",
        )
        .expect_err("generated action-card module must not create a change set");
        assert!(error.contains("不能直接编辑"));
    }

    #[test]
    fn reports_legacy_versions_without_failing() {
        let summary =
            read_modular_package_summary_path(&current_repository(), "MP-ECOM-TOPS-001", "5.1.0")
                .expect("legacy version should remain viewable");
        assert!(!summary.present);
        assert_eq!(summary.modular_state, "legacy");
    }
}
