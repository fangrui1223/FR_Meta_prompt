use crate::{
    error::CommandError, indexer::resolve_registered_path, repository::validate_repository_path,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunInitialAssessmentResult {
    pub run_id: String,
    pub status: String,
    pub notes: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub source_fingerprint: String,
}

#[derive(Debug, Deserialize)]
struct RegistryDocument {
    #[serde(default)]
    evaluation_runs: Vec<RegistryRun>,
}

#[derive(Debug, Deserialize)]
struct RegistryRun {
    run_id: String,
    path: String,
}

struct AssessmentContext {
    root: PathBuf,
    document: Value,
    source_bytes: Vec<u8>,
}

#[tauri::command]
pub fn read_run_initial_assessment(
    repository_path: String,
    run_id: String,
) -> Result<RunInitialAssessmentResult, CommandError> {
    read_run_initial_assessment_path(Path::new(&repository_path), &run_id)
        .map_err(|message| CommandError::new("run_initial_assessment_read_failed", message, true))
}

#[tauri::command]
pub async fn save_run_initial_assessment(
    repository_path: String,
    run_id: String,
    expected_source_fingerprint: String,
    notes: String,
) -> Result<RunInitialAssessmentResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        save_run_initial_assessment_path(
            Path::new(&repository_path),
            &run_id,
            &expected_source_fingerprint,
            &notes,
        )
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "run_initial_assessment_save_failed",
            format!("整组初评保存任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| {
        let code = if message.contains("modified externally")
            || message.contains("文件已被外部修改")
        {
            "run_initial_assessment_conflict"
        } else {
            "run_initial_assessment_save_failed"
        };
        CommandError::new(code, message, true)
    })
}

pub(crate) fn read_run_initial_assessment_path(
    repository_path: &Path,
    run_id: &str,
) -> Result<RunInitialAssessmentResult, String> {
    let context = load_context(repository_path, run_id)?;
    Ok(result_from_context(run_id, &context))
}

fn save_run_initial_assessment_path(
    repository_path: &Path,
    run_id: &str,
    expected_source_fingerprint: &str,
    notes: &str,
) -> Result<RunInitialAssessmentResult, String> {
    validate_notes(notes)?;
    if expected_source_fingerprint.len() != 64
        || !expected_source_fingerprint
            .chars()
            .all(|value| value.is_ascii_hexdigit())
    {
        return Err("整组初评的并发指纹无效；请刷新后重试。".into());
    }
    let context = load_context(repository_path, run_id)?;
    let current_fingerprint = sha256_hex(&context.source_bytes);
    if !current_fingerprint.eq_ignore_ascii_case(expected_source_fingerprint) {
        return Err("整组初评文件已被外部修改；已暂停保存，请刷新后比较两份内容。".into());
    }

    let candidate = candidate_path(&context.root, run_id)?;
    write_json(
        &candidate,
        &json!({
            "schema_version": 1,
            "run_id": run_id,
            "notes": notes.trim(),
        }),
    )?;
    let operation =
        invoke_assessment_script(&context.root, &candidate, run_id, &current_fingerprint);
    let _ = fs::remove_file(&candidate);
    operation?;
    read_run_initial_assessment_path(repository_path, run_id)
}

fn load_context(repository_path: &Path, run_id: &str) -> Result<AssessmentContext, String> {
    validate_run_id(run_id)?;
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry: RegistryDocument = read_json(&root.join("registry.json"), "registry.json")?;
    let registered = registry
        .evaluation_runs
        .iter()
        .find(|item| item.run_id == run_id)
        .ok_or_else(|| format!("未登记 Run：{run_id}"))?;
    let run_root = resolve_registered_path(&root, &registered.path)?;
    let expected_root = root.join("evaluations/runs").join(run_id);
    if run_root != expected_root || !run_root.is_dir() {
        return Err(format!("Run 注册路径不是规范目录：{run_id}"));
    }
    let run: Value = read_json(&run_root.join("run.json"), "run.json")?;
    if run.get("run_id").and_then(Value::as_str) != Some(run_id) {
        return Err(format!("Run 文件身份与注册表不一致：{run_id}"));
    }
    let target = run_root.join("evaluation/human-score.json");
    let source_bytes =
        fs::read(&target).map_err(|error| format!("无法读取 human-score.json：{error}"))?;
    let document: Value = parse_json_bytes(&source_bytes, "human-score.json")?;
    if document.get("schema_version").and_then(Value::as_u64) != Some(1)
        || document.get("run_id").and_then(Value::as_str) != Some(run_id)
        || document.get("reviewer_type").and_then(Value::as_str) != Some("human")
    {
        return Err(format!("human-score.json 身份或 Schema 无效：{run_id}"));
    }
    Ok(AssessmentContext {
        root,
        document,
        source_bytes,
    })
}

fn result_from_context(run_id: &str, context: &AssessmentContext) -> RunInitialAssessmentResult {
    let assessment = context.document.get("initial_assessment");
    RunInitialAssessmentResult {
        run_id: run_id.into(),
        status: assessment
            .and_then(|value| value.get("status"))
            .and_then(Value::as_str)
            .unwrap_or("not_started")
            .into(),
        notes: assessment
            .and_then(|value| value.get("notes"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .into(),
        created_at: optional_text(assessment, "created_at"),
        updated_at: optional_text(assessment, "updated_at"),
        source_fingerprint: sha256_hex(&context.source_bytes),
    }
}

fn optional_text(value: Option<&Value>, key: &str) -> Option<String> {
    value
        .and_then(|item| item.get(key))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn validate_run_id(run_id: &str) -> Result<(), String> {
    let bytes = run_id.as_bytes();
    if bytes.len() != 16
        || !run_id.starts_with("RUN-")
        || bytes[4..12].iter().any(|value| !value.is_ascii_digit())
        || bytes[12] != b'-'
        || bytes[13..].iter().any(|value| !value.is_ascii_digit())
    {
        return Err("Run ID 必须是 RUN-YYYYMMDD-NNN。".into());
    }
    Ok(())
}

fn validate_notes(notes: &str) -> Result<(), String> {
    if notes.chars().count() > 10_000 {
        return Err("整组初评不能超过 10000 个字符。".into());
    }
    Ok(())
}

fn candidate_path(root: &Path, run_id: &str) -> Result<PathBuf, String> {
    let directory = root.join(".fr-meta-prompt/yuancipu/temp/run-initial-assessment");
    fs::create_dir_all(&directory).map_err(|error| format!("无法创建初评事务目录：{error}"))?;
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("系统时间无效：{error}"))?
        .as_nanos();
    Ok(directory.join(format!("{run_id}-{}-{unique}.json", std::process::id())))
}

fn invoke_assessment_script(
    root: &Path,
    candidate: &Path,
    run_id: &str,
    expected_sha256: &str,
) -> Result<(), String> {
    let script = root.join("scripts/Set-YuancipuRunInitialAssessment.ps1");
    if !script.is_file() {
        return Err("整组初评写入脚本不存在。".into());
    }
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(command_compatible_path(&script))
        .arg("-InputPath")
        .arg(command_compatible_path(candidate))
        .arg("-RunId")
        .arg(run_id)
        .arg("-ExpectedSha256")
        .arg(expected_sha256)
        .arg("-RepositoryRoot")
        .arg(command_compatible_path(root));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .map_err(|error| format!("无法启动整组初评校验脚本：{error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Err(format!(
        "整组初评未保存，校验已回滚：{}",
        if stderr.is_empty() { stdout } else { stderr }
    ))
}

fn command_compatible_path(path: &Path) -> PathBuf {
    let value = path.to_string_lossy();
    value
        .strip_prefix(r"\\?\")
        .map(PathBuf::from)
        .unwrap_or_else(|| path.to_path_buf())
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path, label: &str) -> Result<T, String> {
    let bytes = fs::read(path).map_err(|error| format!("无法读取 {label}：{error}"))?;
    parse_json_bytes(&bytes, label)
}

fn parse_json_bytes<T: for<'de> Deserialize<'de>>(bytes: &[u8], label: &str) -> Result<T, String> {
    let body =
        std::str::from_utf8(bytes).map_err(|error| format!("{label} 不是有效 UTF-8：{error}"))?;
    serde_json::from_str(body.strip_prefix('\u{feff}').unwrap_or(body))
        .map_err(|error| format!("{label} 无法解析：{error}"))
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let mut bytes = serde_json::to_vec_pretty(value)
        .map_err(|error| format!("无法生成整组初评候选：{error}"))?;
    bytes.push(b'\n');
    fs::write(path, bytes).map_err(|error| format!("无法写入整组初评候选：{error}"))
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn current_repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn reads_legacy_pending_assessment_without_writing() {
        let result = read_run_initial_assessment_path(&current_repository(), "RUN-20260825-001")
            .expect("existing Run assessment should load");
        assert_eq!(result.status, "not_started");
        assert_eq!(result.notes, "");
        assert_eq!(result.source_fingerprint.len(), 64);
    }

    #[test]
    fn rejects_invalid_run_ids_and_oversized_notes() {
        assert!(validate_run_id("RUN-1").is_err());
        assert!(validate_run_id("RUN-20260827-001").is_ok());
        assert!(validate_notes(&"初".repeat(10_001)).is_err());
    }

    #[test]
    fn stops_on_a_stale_fingerprint_before_writing() {
        let result = save_run_initial_assessment_path(
            &current_repository(),
            "RUN-20260825-001",
            &"0".repeat(64),
            "本地未保存初评",
        );
        assert!(
            result
                .expect_err("stale fingerprint must fail")
                .contains("外部修改")
        );
    }

    #[test]
    fn atomically_saves_only_the_initial_assessment_in_an_isolated_repository() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "yuancipu-assessment-e2e-test-{}-{unique}",
            std::process::id()
        ));
        let fixture = TempFixture(root.clone());
        fs::create_dir_all(root.join("prompts")).expect("prompts");
        fs::create_dir_all(root.join("evaluations/runs/RUN-20260827-001/evaluation"))
            .expect("run dirs");
        fs::create_dir_all(root.join("scripts")).expect("scripts");
        fs::write(root.join("AGENTS.md"), "# isolated test\n").expect("agents");
        write_json(
            &root.join("registry.json"),
            &json!({
                "schema_version": 1,
                "repository_id": "FR-META-PROMPT",
                "updated_at": null,
                "prompt_families": [],
                "evaluation_cases": [],
                "evaluation_runs": [{
                    "run_id": "RUN-20260827-001",
                    "path": "evaluations/runs/RUN-20260827-001"
                }],
                "comparisons": []
            }),
        )
        .expect("registry");
        write_json(
            &root.join("evaluations/runs/RUN-20260827-001/run.json"),
            &json!({
                "run_id": "RUN-20260827-001"
            }),
        )
        .expect("run");
        write_json(
            &root.join("evaluations/runs/RUN-20260827-001/evaluation/human-score.json"),
            &json!({
                "schema_version": 1,
                "run_id": "RUN-20260827-001",
                "authority": "final",
                "reviewer_type": "human",
                "reviewed_at": null,
                "totals": { "normalized_score_100": null },
                "final_decision": null,
                "summary": ""
            }),
        )
        .expect("human score");
        fs::copy(
            current_repository().join("scripts/Set-YuancipuRunInitialAssessment.ps1"),
            root.join("scripts/Set-YuancipuRunInitialAssessment.ps1"),
        )
        .expect("assessment script");
        fs::write(
            root.join("scripts/Test-PromptRepository.ps1"),
            "param([string]$RepositoryRoot)\nexit 0\n",
        )
        .expect("validator stub");

        let current =
            read_run_initial_assessment_path(&root, "RUN-20260827-001").expect("initial load");
        let saved = save_run_initial_assessment_path(
            &root,
            "RUN-20260827-001",
            &current.source_fingerprint,
            " 整组商品还原稳定；侧面身份仍需收紧。 ",
        )
        .expect("isolated save should pass");
        assert_eq!(saved.status, "draft");
        assert_eq!(saved.notes, "整组商品还原稳定；侧面身份仍需收紧。");
        let document: Value = read_json(
            &root.join("evaluations/runs/RUN-20260827-001/evaluation/human-score.json"),
            "saved human score",
        )
        .expect("saved document");
        assert_eq!(document.get("final_decision"), Some(&Value::Null));
        assert_eq!(
            document.pointer("/totals/normalized_score_100"),
            Some(&Value::Null)
        );
        assert_eq!(document.get("summary").and_then(Value::as_str), Some(""));
        drop(fixture);
    }

    struct TempFixture(PathBuf);

    impl Drop for TempFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}
