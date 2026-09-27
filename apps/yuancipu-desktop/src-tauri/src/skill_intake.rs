use crate::{
    error::CommandError, indexer::resolve_registered_path, repository::validate_repository_path,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const MAXIMUM_FILES: usize = 500;
const MAXIMUM_BYTES: u64 = 100 * 1024 * 1024;
const MAXIMUM_DEPTH: usize = 12;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct SkillPackageInspection {
    pub schema_version: u32,
    pub checked_at: String,
    pub source_directory: String,
    pub state: String,
    pub safety_blockers: Vec<String>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub summary: SkillPackageSummary,
    pub scripts_detected_but_not_executed: Vec<String>,
    pub files: Vec<SkillPackageFile>,
    pub execution: SkillPackageExecution,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct SkillPackageSummary {
    pub file_count: usize,
    pub total_bytes: u64,
    pub script_count: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct SkillPackageFile {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
    pub classification: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct SkillPackageExecution {
    pub installed: bool,
    pub invoked: bool,
    pub scripts_executed: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSkillWorkspaceRequest {
    source_directory: String,
    prompt_id: String,
    version: String,
    parent_version: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSkillWorkspaceResult {
    workspace_id: String,
    workspace_relative_path: String,
    prompt_id: String,
    version: String,
    parent_version: String,
    static_validation_state: String,
    file_count: usize,
    script_count: usize,
    warnings: Vec<String>,
    registry_changed: bool,
    installed: bool,
    invoked: bool,
    scripts_executed: bool,
}

#[tauri::command]
pub async fn inspect_skill_package(
    repository_path: String,
    source_directory: String,
) -> Result<SkillPackageInspection, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        inspect_skill_package_path(Path::new(&repository_path), Path::new(&source_directory))
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "skill_inspection_failed",
            format!("Skill 静态检查异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| CommandError::new("skill_inspection_failed", message, true))
}

#[tauri::command]
pub async fn import_skill_workspace(
    repository_path: String,
    request: ImportSkillWorkspaceRequest,
) -> Result<ImportSkillWorkspaceResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        import_skill_workspace_path(Path::new(&repository_path), request)
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "skill_workspace_import_failed",
            format!("Skill 工作台导入异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| CommandError::new("skill_workspace_import_failed", message, true))
}

fn inspect_skill_package_path(
    repository_path: &Path,
    source_directory: &Path,
) -> Result<SkillPackageInspection, String> {
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let source = source_directory
        .canonicalize()
        .map_err(|error| format!("无法解析 Skill 来源文件夹：{error}"))?;
    if !source.is_dir() || source.parent().is_none() {
        return Err("请选择一个具体的 Skill 文件夹，不能选择磁盘根目录。".into());
    }
    preflight_source(&source)?;
    let script = root.join("scripts/Test-YuancipuSkillPackage.ps1");
    if !script.is_file() {
        return Err("仓库缺少固定 Skill 静态检查脚本。".into());
    }
    let output = run_fixed_powershell(
        &script,
        &root,
        &source,
        "[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); & $env:YUANCIPU_SKILL_SCRIPT -SourceDirectory $env:YUANCIPU_SKILL_SOURCE",
        &[],
    )?;
    let report: SkillPackageInspection =
        serde_json::from_str(output.trim_start_matches('\u{feff}'))
            .map_err(|error| format!("Skill 静态检查返回了无法解析的报告：{error}"))?;
    if report.schema_version != 1 {
        return Err(format!(
            "不支持的 Skill 静态检查报告版本：{}",
            report.schema_version
        ));
    }
    if report.execution.installed || report.execution.invoked || report.execution.scripts_executed {
        return Err("Skill 静态检查报告违反安全策略：发现安装、调用或脚本执行标记。".into());
    }
    if report.summary.file_count > MAXIMUM_FILES || report.summary.total_bytes > MAXIMUM_BYTES {
        return Err("Skill 文件包超过应用安全上限。".into());
    }
    Ok(report)
}

fn import_skill_workspace_path(
    repository_path: &Path,
    request: ImportSkillWorkspaceRequest,
) -> Result<ImportSkillWorkspaceResult, String> {
    validate_identifiers(
        &request.prompt_id,
        &request.version,
        &request.parent_version,
    )?;
    let inspection =
        inspect_skill_package_path(repository_path, Path::new(&request.source_directory))?;
    if !inspection.safety_blockers.is_empty() {
        return Err(format!(
            "Skill 文件包存在安全阻断项：{}",
            inspection.safety_blockers.join("；")
        ));
    }
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    validate_registered_parent(
        &root,
        &request.prompt_id,
        &request.parent_version,
        &request.version,
    )?;
    let source = Path::new(&request.source_directory)
        .canonicalize()
        .map_err(|error| format!("无法解析 Skill 来源文件夹：{error}"))?;
    let script = root.join("scripts/Import-YuancipuSkillWorkspace.ps1");
    if !script.is_file() {
        return Err("仓库缺少固定 Skill 工作台导入脚本。".into());
    }
    let arguments = [
        ("YUANCIPU_SKILL_PROMPT_ID", request.prompt_id.as_str()),
        ("YUANCIPU_SKILL_VERSION", request.version.as_str()),
        (
            "YUANCIPU_SKILL_PARENT_VERSION",
            request.parent_version.as_str(),
        ),
    ];
    let output = run_fixed_powershell(
        &script,
        &root,
        &source,
        "[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); & $env:YUANCIPU_SKILL_SCRIPT -SourceDirectory $env:YUANCIPU_SKILL_SOURCE -PromptId $env:YUANCIPU_SKILL_PROMPT_ID -Version $env:YUANCIPU_SKILL_VERSION -ParentVersion $env:YUANCIPU_SKILL_PARENT_VERSION -RepositoryRoot $env:YUANCIPU_REPOSITORY_ROOT",
        &arguments,
    )?;
    if !output.contains("registry.json was not changed")
        || !output.contains("no Skill script was executed")
    {
        return Err("Skill 工作台导入未返回完整安全确认；请运行仓库诊断。".into());
    }
    Ok(ImportSkillWorkspaceResult {
        workspace_id: format!("SKILL-IMPORT-{}@{}", request.prompt_id, request.version),
        workspace_relative_path: format!(
            ".fr-meta-prompt/yuancipu/workspaces/skill-imports/{}@{}",
            request.prompt_id, request.version
        ),
        prompt_id: request.prompt_id,
        version: request.version,
        parent_version: request.parent_version,
        static_validation_state: inspection.state,
        file_count: inspection.summary.file_count,
        script_count: inspection.summary.script_count,
        warnings: [inspection.errors, inspection.warnings].concat(),
        registry_changed: false,
        installed: false,
        invoked: false,
        scripts_executed: false,
    })
}

fn run_fixed_powershell(
    script: &Path,
    root: &Path,
    source: &Path,
    body: &str,
    environment: &[(&str, &str)],
) -> Result<String, String> {
    let mut command = Command::new("powershell.exe");
    command
        .env("YUANCIPU_SKILL_SCRIPT", command_compatible_path(script))
        .env("YUANCIPU_REPOSITORY_ROOT", command_compatible_path(root))
        .env("YUANCIPU_SKILL_SOURCE", command_compatible_path(source));
    for (key, value) in environment {
        command.env(key, value);
    }
    command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", body]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .map_err(|error| format!("无法启动固定 PowerShell 脚本：{error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if output.status.success() {
        Ok(stdout)
    } else {
        Err(if stderr.is_empty() {
            stdout
        } else {
            format!("{stdout}\n{stderr}").trim().to_string()
        })
    }
}

fn preflight_source(source: &Path) -> Result<(), String> {
    fn visit(path: &Path, depth: usize, count: &mut usize, bytes: &mut u64) -> Result<(), String> {
        if depth > MAXIMUM_DEPTH {
            return Err(format!("Skill 文件夹层级超过 {MAXIMUM_DEPTH} 层安全上限。"));
        }
        for entry in
            fs::read_dir(path).map_err(|error| format!("无法读取 Skill 文件夹：{error}"))?
        {
            let entry = entry.map_err(|error| format!("无法读取 Skill 文件项：{error}"))?;
            let file_type = entry
                .file_type()
                .map_err(|error| format!("无法识别 Skill 文件项：{error}"))?;
            if file_type.is_symlink() {
                return Err("Skill 文件夹包含符号链接或联接；出于安全原因已停止。".into());
            }
            if file_type.is_dir() {
                visit(&entry.path(), depth + 1, count, bytes)?;
            } else if file_type.is_file() {
                *count += 1;
                *bytes = bytes.saturating_add(
                    entry
                        .metadata()
                        .map_err(|error| format!("无法读取文件大小：{error}"))?
                        .len(),
                );
                if *count > MAXIMUM_FILES {
                    return Err(format!("Skill 文件数量超过 {MAXIMUM_FILES} 个安全上限。"));
                }
                if *bytes > MAXIMUM_BYTES {
                    return Err("Skill 文件包超过 100 MB 安全上限。".into());
                }
            }
        }
        Ok(())
    }
    let (mut count, mut bytes) = (0, 0);
    visit(source, 0, &mut count, &mut bytes)
}

fn validate_registered_parent(
    root: &Path,
    prompt_id: &str,
    parent_version: &str,
    target_version: &str,
) -> Result<(), String> {
    let registry: Value = read_json(&root.join("registry.json"))?;
    let family = registry
        .get("prompt_families")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("prompt_id").and_then(Value::as_str) == Some(prompt_id))
        })
        .ok_or_else(|| format!("未登记 Prompt 家族：{prompt_id}"))?;
    let versions = family
        .get("versions")
        .and_then(Value::as_array)
        .ok_or("家族版本表无效。")?;
    if versions
        .iter()
        .any(|item| item.get("version").and_then(Value::as_str) == Some(target_version))
    {
        return Err(format!(
            "目标版本已登记，不能覆盖：{prompt_id}@{target_version}"
        ));
    }
    let parent = versions
        .iter()
        .find(|item| item.get("version").and_then(Value::as_str) == Some(parent_version))
        .ok_or_else(|| format!("未登记父版本：{prompt_id}@{parent_version}"))?;
    let manifest_path = resolve_registered_path(
        root,
        parent
            .get("manifest")
            .and_then(Value::as_str)
            .ok_or("父版本缺少 Manifest 路径。")?,
    )?;
    let manifest: Value = read_json(&manifest_path)?;
    let content_type = manifest
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("prompt");
    if !matches!(content_type, "prompt" | "skill") {
        return Err("父版本内容类型不支持 Skill 演进。".into());
    }
    Ok(())
}

fn validate_identifiers(
    prompt_id: &str,
    version: &str,
    parent_version: &str,
) -> Result<(), String> {
    if !prompt_id.starts_with("MP-")
        || !prompt_id
            .chars()
            .all(|value| value.is_ascii_uppercase() || value.is_ascii_digit() || value == '-')
    {
        return Err("Prompt 家族 ID 格式无效。".into());
    }
    for value in [version, parent_version] {
        let parts = value.split('.').collect::<Vec<_>>();
        if parts.len() != 3
            || parts.iter().any(|part| {
                part.is_empty() || !part.chars().all(|character| character.is_ascii_digit())
            })
        {
            return Err("版本必须是三段语义版本，例如 11.0.0。".into());
        }
    }
    Ok(())
}

fn command_compatible_path(path: &Path) -> PathBuf {
    let value = path.to_string_lossy();
    value
        .strip_prefix(r"\\?\")
        .map(PathBuf::from)
        .unwrap_or_else(|| path.to_path_buf())
}

fn read_json(path: &Path) -> Result<Value, String> {
    let body = fs::read_to_string(path).map_err(|error| format!("无法读取 JSON：{error}"))?;
    serde_json::from_str(body.strip_prefix('\u{feff}').unwrap_or(&body))
        .map_err(|error| format!("JSON 无法解析：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn inspects_the_project_skill_without_executing_scripts() {
        let source = repository().join(".codex/skills/fr-meta-prompt-manager");
        let report = inspect_skill_package_path(&repository(), &source).expect("skill inspection");
        assert_eq!(report.state, "passed");
        assert_eq!(report.summary.script_count, 2);
        assert!(!report.execution.installed);
        assert!(!report.execution.invoked);
        assert!(!report.execution.scripts_executed);
        assert!(report.files.iter().any(|item| item.path == "SKILL.md"));
    }

    #[test]
    fn target_version_must_be_a_three_part_semantic_version() {
        assert!(validate_identifiers("MP-ECOM-TROUSERS-001", "11.0", "10.0.0").is_err());
        assert!(validate_identifiers("MP-ECOM-TROUSERS-001", "11.0.0", "10.0.0").is_ok());
    }

    #[test]
    fn imports_only_an_unregistered_non_executable_workspace_in_an_isolated_repository() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("yuancipu-skill-intake-{nonce}"));
        let prompt_root = root.join("prompts/MP-ECOM-TROUSERS-001/versions/10.0.0");
        fs::create_dir_all(&prompt_root).unwrap();
        fs::create_dir_all(root.join("evaluations")).unwrap();
        fs::create_dir_all(root.join("scripts")).unwrap();
        fs::write(root.join("AGENTS.md"), "# isolated test").unwrap();
        fs::write(
            root.join("scripts/Test-PromptRepository.ps1"),
            "Write-Output 'not invoked'",
        )
        .unwrap();
        fs::copy(
            repository().join("scripts/Test-YuancipuSkillPackage.ps1"),
            root.join("scripts/Test-YuancipuSkillPackage.ps1"),
        )
        .unwrap();
        fs::copy(
            repository().join("scripts/Import-YuancipuSkillWorkspace.ps1"),
            root.join("scripts/Import-YuancipuSkillWorkspace.ps1"),
        )
        .unwrap();
        fs::write(prompt_root.join("prompt.zh-CN.md"), "中文母版").unwrap();
        fs::write(
            prompt_root.join("prompt.en-US.md"),
            "English synchronized prompt",
        )
        .unwrap();
        fs::write(
            prompt_root.join("manifest.json"),
            r#"{
  "prompt_id":"MP-ECOM-TROUSERS-001",
  "version":"10.0.0",
  "content_type":"prompt",
  "files":{"zh-CN":"prompt.zh-CN.md","en-US":"prompt.en-US.md"}
}"#,
        )
        .unwrap();
        let registry = r#"{
  "schema_version":1,
  "repository_id":"FR-META-PROMPT",
  "updated_at":"2026-08-27",
  "prompt_families":[{
    "prompt_id":"MP-ECOM-TROUSERS-001",
    "versions":[{"version":"10.0.0","manifest":"prompts/MP-ECOM-TROUSERS-001/versions/10.0.0/manifest.json"}]
  }],
  "evaluation_cases":[],
  "evaluation_runs":[],
  "comparisons":[]
}"#;
        fs::write(root.join("registry.json"), registry).unwrap();

        let source = repository().join(".codex/skills/fr-meta-prompt-manager");
        let result = import_skill_workspace_path(
            &root,
            ImportSkillWorkspaceRequest {
                source_directory: source.to_string_lossy().into(),
                prompt_id: "MP-ECOM-TROUSERS-001".into(),
                version: "11.0.0".into(),
                parent_version: "10.0.0".into(),
            },
        )
        .expect("isolated Skill workspace import");

        assert!(!result.registry_changed);
        assert!(!result.installed && !result.invoked && !result.scripts_executed);
        assert_eq!(
            fs::read_to_string(root.join("registry.json")).unwrap(),
            registry
        );
        let workspace_root = root.join(result.workspace_relative_path.replace('/', "\\"));
        assert!(workspace_root.join("package/SKILL.md").is_file());
        assert!(
            workspace_root
                .join("package/scripts/Invoke-QuickIntake.ps1")
                .is_file()
        );
        let workspace: Value = read_json(&workspace_root.join("workspace.json")).unwrap();
        assert_eq!(
            workspace.get("registration_state").and_then(Value::as_str),
            Some("unregistered")
        );
        assert_eq!(
            workspace.get("parent_reference").and_then(Value::as_str),
            Some("MP-ECOM-TROUSERS-001@10.0.0#zh-CN")
        );
        assert_eq!(
            workspace
                .pointer("/safety/may_execute_scripts")
                .and_then(Value::as_bool),
            Some(false)
        );
        fs::remove_dir_all(root).unwrap();
    }
}
