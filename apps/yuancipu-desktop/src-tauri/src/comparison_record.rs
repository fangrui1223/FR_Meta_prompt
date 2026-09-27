use crate::{
    comparison_control::common_shots_for_runs, error::CommandError,
    indexer::resolve_registered_path, repository::validate_repository_path,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use time::OffsetDateTime;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FormalShotJudgment {
    result: String,
    reason: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormalComparisonSummary {
    comparison_id: String,
    status: String,
    created_at: String,
    run_ids: Vec<String>,
    preferred_run: Option<String>,
    risk_state: String,
    path: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormalComparisonDetail {
    path: String,
    document: Value,
}

#[tauri::command]
pub fn list_formal_comparisons(
    repository_path: String,
    run_a_id: String,
    run_b_id: String,
) -> Result<Vec<FormalComparisonSummary>, CommandError> {
    list_formal_comparisons_path(Path::new(&repository_path), &run_a_id, &run_b_id)
        .map_err(|message| comparison_error("comparison_list_failed", message))
}

#[tauri::command]
pub fn read_formal_comparison(
    repository_path: String,
    comparison_id: String,
) -> Result<FormalComparisonDetail, CommandError> {
    read_formal_comparison_path(Path::new(&repository_path), &comparison_id)
        .map_err(|message| comparison_error("comparison_read_failed", message))
}

#[tauri::command]
pub fn save_formal_comparison(
    repository_path: String,
    run_a_id: String,
    run_b_id: String,
    risk_acknowledged: bool,
    mut shot_judgments: BTreeMap<String, FormalShotJudgment>,
    overall_notes: String,
    improvement_requirements: String,
) -> Result<FormalComparisonDetail, CommandError> {
    let repository = validate_repository_path(Path::new(&repository_path))
        .map_err(|message| comparison_error("repository_invalid", message))?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| {
            comparison_error(
                "comparison_save_failed",
                format!("无法解析仓库路径：{error}"),
            )
        })?;
    let common_shots = common_shots_for_runs(&root, &run_a_id, &run_b_id)
        .map_err(|message| comparison_error("comparison_save_failed", message))?;
    for judgment in shot_judgments.values_mut() {
        judgment.reason = judgment.reason.trim().to_string();
    }
    validate_formal_input(
        &run_a_id,
        &run_b_id,
        &common_shots,
        &shot_judgments,
        &overall_notes,
        &improvement_requirements,
    )
    .map_err(|message| comparison_error("comparison_save_failed", message))?;

    let before = registered_comparison_ids(&root)
        .map_err(|message| comparison_error("comparison_save_failed", message))?;
    let script = root.join("scripts").join("Save-YuancipuComparison.ps1");
    if !script.is_file() {
        return Err(comparison_error(
            "comparison_save_failed",
            "仓库缺少固定保存器 scripts/Save-YuancipuComparison.ps1。",
        ));
    }
    let temporary = std::env::temp_dir().join(format!(
        "yuancipu-comparison-{}-{}.json",
        std::process::id(),
        OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    let payload = serde_json::to_vec_pretty(&shot_judgments).map_err(|error| {
        comparison_error(
            "comparison_save_failed",
            format!("无法生成逐机位判断临时文件：{error}"),
        )
    })?;
    fs::write(&temporary, payload).map_err(|error| {
        comparison_error(
            "comparison_save_failed",
            format!("无法写入逐机位判断临时文件：{error}"),
        )
    })?;

    let output = run_save_script(
        &script,
        &root,
        &temporary,
        &run_a_id,
        &run_b_id,
        risk_acknowledged,
        overall_notes.trim(),
        improvement_requirements.trim(),
    );
    let _ = fs::remove_file(&temporary);
    let output = output.map_err(|message| comparison_error("comparison_save_failed", message))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Err(comparison_error(
            "comparison_save_failed",
            if stderr.is_empty() { stdout } else { stderr },
        ));
    }

    let after = registered_comparison_ids(&root)
        .map_err(|message| comparison_error("comparison_save_failed", message))?;
    let created = after.difference(&before).cloned().collect::<Vec<_>>();
    if created.len() != 1 {
        return Err(comparison_error(
            "comparison_save_failed",
            format!(
                "保存器完成后无法唯一定位新 Comparison（新增 {} 个）。",
                created.len()
            ),
        ));
    }
    read_formal_comparison_path(&root, &created[0])
        .map_err(|message| comparison_error("comparison_read_failed", message))
}

fn list_formal_comparisons_path(
    repository_path: &Path,
    run_a_id: &str,
    run_b_id: &str,
) -> Result<Vec<FormalComparisonSummary>, String> {
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    common_shots_for_runs(&root, run_a_id, run_b_id)?;
    let registry = read_json(&root.join("registry.json"), "registry.json")?;
    let mut summaries = registry
        .get("comparisons")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|record| comparison_summary(record, run_a_id, run_b_id))
        .collect::<Vec<_>>();
    summaries.sort_by(|left, right| right.comparison_id.cmp(&left.comparison_id));
    Ok(summaries)
}

fn comparison_summary(
    record: &Value,
    run_a_id: &str,
    run_b_id: &str,
) -> Option<FormalComparisonSummary> {
    let run_ids = record
        .get("run_ids")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect::<Vec<_>>();
    if run_ids.len() != 2
        || !((run_ids[0] == run_a_id && run_ids[1] == run_b_id)
            || (run_ids[0] == run_b_id && run_ids[1] == run_a_id))
    {
        return None;
    }
    Some(FormalComparisonSummary {
        comparison_id: record.get("comparison_id")?.as_str()?.into(),
        status: record
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("draft")
            .into(),
        created_at: record
            .get("created_at")
            .and_then(Value::as_str)
            .unwrap_or("")
            .into(),
        run_ids,
        preferred_run: record
            .get("preferred_run")
            .and_then(Value::as_str)
            .map(str::to_string),
        risk_state: record
            .get("risk_state")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .into(),
        path: record.get("path")?.as_str()?.into(),
    })
}

fn read_formal_comparison_path(
    repository_path: &Path,
    comparison_id: &str,
) -> Result<FormalComparisonDetail, String> {
    validate_comparison_id(comparison_id)?;
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry = read_json(&root.join("registry.json"), "registry.json")?;
    let records = registry
        .get("comparisons")
        .and_then(Value::as_array)
        .ok_or("registry.json 缺少 comparisons。")?;
    let matches = records
        .iter()
        .filter(|record| record.get("comparison_id").and_then(Value::as_str) == Some(comparison_id))
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return Err(format!("Comparison 未唯一登记：{comparison_id}"));
    }
    let relative_root = matches[0]
        .get("path")
        .and_then(Value::as_str)
        .ok_or("Comparison 注册记录缺少路径。")?;
    let comparison_root = resolve_registered_path(&root, relative_root)?;
    let document = read_json(&comparison_root.join("comparison.json"), "comparison.json")?;
    if document.get("comparison_id").and_then(Value::as_str) != Some(comparison_id)
        || document.get("schema_version").and_then(Value::as_u64) != Some(2)
    {
        return Err("Comparison 文件身份或 Schema 版本与注册表不一致。".into());
    }
    Ok(FormalComparisonDetail {
        path: format!("{relative_root}/comparison.json").replace('\\', "/"),
        document,
    })
}

fn validate_formal_input(
    run_a_id: &str,
    run_b_id: &str,
    common_shots: &[String],
    judgments: &BTreeMap<String, FormalShotJudgment>,
    overall_notes: &str,
    improvement_requirements: &str,
) -> Result<(), String> {
    if run_a_id == run_b_id {
        return Err("正式 Comparison 必须关联两个不同的 Run。".into());
    }
    if common_shots.is_empty() {
        return Err("两侧 Run 没有共同已生成机位。".into());
    }
    if judgments.len() != common_shots.len() {
        return Err(format!(
            "正式 Comparison 必须完成全部 {} 个共同机位判断。",
            common_shots.len()
        ));
    }
    let allowed = common_shots.iter().collect::<BTreeSet<_>>();
    for (shot, judgment) in judgments {
        if !allowed.contains(shot) {
            return Err(format!("机位 {shot} 不属于当前共同机位。"));
        }
        if !matches!(judgment.result.as_str(), "a_better" | "b_better" | "equal") {
            return Err(format!("机位 {shot} 的判断无效。"));
        }
        let length = judgment.reason.chars().count();
        if judgment.reason.trim().is_empty() || length > 2000 {
            return Err(format!("机位 {shot} 的原因必须为 1—2000 个字符。"));
        }
    }
    if overall_notes.chars().count() > 10_000 || improvement_requirements.chars().count() > 10_000 {
        return Err("整组总体备注和下一版改进要求分别不能超过 10000 个字符。".into());
    }
    Ok(())
}

fn run_save_script(
    script: &Path,
    root: &Path,
    judgments: &Path,
    run_a_id: &str,
    run_b_id: &str,
    risk_acknowledged: bool,
    overall_notes: &str,
    improvement_requirements: &str,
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
    for candidate in candidates {
        let mut command = Command::new(&candidate);
        command
            .arg("-NoProfile")
            .arg("-NonInteractive")
            .arg("-ExecutionPolicy")
            .arg("Bypass")
            .arg("-File")
            .arg(script)
            .arg("-RunA")
            .arg(run_a_id)
            .arg("-RunB")
            .arg(run_b_id)
            .arg("-JudgmentsPath")
            .arg(judgments)
            .arg("-Status")
            .arg("completed")
            .arg("-OverallNotes")
            .arg(overall_notes)
            .arg("-ImprovementRequirements")
            .arg(improvement_requirements)
            .arg("-RepositoryRoot")
            .arg(root);
        if risk_acknowledged {
            command.arg("-AcknowledgeRisks");
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        match command.output() {
            Ok(output) => return Ok(output),
            Err(error) if error.kind() == ErrorKind::NotFound => missing.push(candidate),
            Err(error) => return Err(format!("无法启动 Comparison 保存器：{error}")),
        }
    }
    Err(format!(
        "未找到 PowerShell 7 或 Windows PowerShell：{missing:?}"
    ))
}

fn registered_comparison_ids(root: &Path) -> Result<BTreeSet<String>, String> {
    let registry = read_json(&root.join("registry.json"), "registry.json")?;
    Ok(registry
        .get("comparisons")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|record| record.get("comparison_id").and_then(Value::as_str))
        .map(str::to_string)
        .collect())
}

fn validate_comparison_id(value: &str) -> Result<(), String> {
    let bytes = value.as_bytes();
    if bytes.len() != 16
        || !value.starts_with("CMP-")
        || bytes[4..12].iter().any(|item| !item.is_ascii_digit())
        || bytes[12] != b'-'
        || bytes[13..].iter().any(|item| !item.is_ascii_digit())
    {
        return Err("Comparison ID 必须是 CMP-YYYYMMDD-NNN。".into());
    }
    Ok(())
}

fn read_json(path: &Path, label: &str) -> Result<Value, String> {
    let body = fs::read_to_string(path).map_err(|error| format!("无法读取 {label}：{error}"))?;
    serde_json::from_str(body.strip_prefix('\u{feff}').unwrap_or(&body))
        .map_err(|error| format!("{label} 无法解析：{error}"))
}

fn comparison_error(code: &'static str, message: impl Into<String>) -> CommandError {
    CommandError::new(code, message, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn current_repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn requires_complete_common_shot_evidence() {
        let common = vec!["01".into(), "02".into()];
        let mut judgments = BTreeMap::new();
        judgments.insert(
            "01".into(),
            FormalShotJudgment {
                result: "a_better".into(),
                reason: "轮廓更准确。".into(),
            },
        );
        assert!(
            validate_formal_input(
                "RUN-20260818-001",
                "RUN-20260825-001",
                &common,
                &judgments,
                "",
                ""
            )
            .is_err()
        );
        judgments.insert(
            "02".into(),
            FormalShotJudgment {
                result: "equal".into(),
                reason: "差异不明显。".into(),
            },
        );
        validate_formal_input(
            "RUN-20260818-001",
            "RUN-20260825-001",
            &common,
            &judgments,
            "",
            "",
        )
        .expect("complete judgments should validate");
    }

    #[test]
    fn lists_only_the_selected_registered_run_pair() {
        let items = list_formal_comparisons_path(
            &current_repository(),
            "RUN-20260818-001",
            "RUN-20260825-001",
        )
        .expect("comparison list");
        assert!(
            items
                .iter()
                .all(|item| item.run_ids.contains(&"RUN-20260818-001".into())
                    && item.run_ids.contains(&"RUN-20260825-001".into()))
        );
    }

    #[test]
    fn reopens_only_a_registered_v2_comparison() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "yuancipu-comparison-read-{}-{unique}",
            std::process::id()
        ));
        let comparison_root = root.join("evaluations/comparisons/CMP-20260828-001");
        fs::create_dir_all(root.join("prompts")).unwrap();
        fs::create_dir_all(root.join("scripts")).unwrap();
        fs::create_dir_all(&comparison_root).unwrap();
        fs::write(root.join("AGENTS.md"), "test").unwrap();
        fs::write(root.join("scripts/Test-PromptRepository.ps1"), "# test").unwrap();
        let registry = serde_json::json!({
            "schema_version": 1,
            "repository_id": "FR-META-PROMPT",
            "updated_at": "2026-08-28",
            "prompt_families": [],
            "evaluation_cases": [],
            "evaluation_runs": [],
            "comparisons": [{
                "comparison_id": "CMP-20260828-001",
                "status": "completed",
                "created_at": "2026-08-28",
                "run_ids": ["RUN-20260824-001", "RUN-20260825-001"],
                "preferred_run": null,
                "risk_state": "controlled",
                "path": "evaluations/comparisons/CMP-20260828-001"
            }]
        });
        fs::write(
            root.join("registry.json"),
            serde_json::to_vec_pretty(&registry).unwrap(),
        )
        .unwrap();
        fs::write(
            comparison_root.join("comparison.json"),
            br#"{"schema_version":2,"comparison_id":"CMP-20260828-001"}"#,
        )
        .unwrap();
        let detail = read_formal_comparison_path(&root, "CMP-20260828-001")
            .expect("registered comparison should reopen");
        assert_eq!(detail.document["comparison_id"], "CMP-20260828-001");
        assert_eq!(
            detail.path,
            "evaluations/comparisons/CMP-20260828-001/comparison.json"
        );
        fs::remove_dir_all(root).unwrap();
    }
}
