use crate::{
    error::CommandError, indexer::resolve_registered_path, repository::validate_repository_path,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::Path};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonControlAssessment {
    state: String,
    runs: ComparisonRuns,
    common_shots: Vec<String>,
    non_comparable_shots: Vec<NonComparableShot>,
    risks: Vec<ComparisonRisk>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ComparisonRuns {
    a: ComparisonRunSnapshot,
    b: ComparisonRunSnapshot,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ComparisonRunSnapshot {
    run_id: String,
    prompt_reference: String,
    case_reference: String,
    reasoning_model: String,
    image_platform: String,
    image_model: String,
    coverage: f64,
    planned_shots: Vec<String>,
    generated_shots: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct NonComparableShot {
    shot: String,
    reason: String,
}

#[derive(Debug, Serialize)]
struct ComparisonRisk {
    code: String,
    message: String,
}

#[tauri::command]
pub fn assess_comparison_controls(
    repository_path: String,
    run_a_id: String,
    run_b_id: String,
) -> Result<ComparisonControlAssessment, CommandError> {
    assess_comparison_controls_path(Path::new(&repository_path), &run_a_id, &run_b_id)
        .map_err(|message| CommandError::new("comparison_control_failed", message, true))
}

fn assess_comparison_controls_path(
    repository_path: &Path,
    run_a_id: &str,
    run_b_id: &str,
) -> Result<ComparisonControlAssessment, String> {
    validate_run_id(run_a_id)?;
    validate_run_id(run_b_id)?;
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry: Value = read_json(&root.join("registry.json"), "registry.json")?;
    let a = read_run_snapshot(&root, &registry, run_a_id)?;
    let b = read_run_snapshot(&root, &registry, run_b_id)?;
    let a_shots = a.generated_shots.iter().cloned().collect::<BTreeSet<_>>();
    let b_shots = b.generated_shots.iter().cloned().collect::<BTreeSet<_>>();
    let common_shots = a_shots.intersection(&b_shots).cloned().collect::<Vec<_>>();
    let non_comparable_shots = a_shots
        .symmetric_difference(&b_shots)
        .map(|shot| NonComparableShot {
            shot: shot.clone(),
            reason: if a_shots.contains(shot) {
                format!("{shot} 仅 A 侧已生成，B 侧缺失")
            } else {
                format!("{shot} 仅 B 侧已生成，A 侧缺失")
            },
        })
        .collect::<Vec<_>>();
    let mut risks = Vec::new();
    let family_a = a.prompt_reference.split('@').next().unwrap_or("");
    let family_b = b.prompt_reference.split('@').next().unwrap_or("");
    push_difference(
        &mut risks,
        "different_prompt_family",
        family_a,
        family_b,
        "Prompt 家族不同",
    );
    push_difference(
        &mut risks,
        "different_case",
        &a.case_reference,
        &b.case_reference,
        "Case 不同",
    );
    push_difference(
        &mut risks,
        "different_reasoning_model",
        &a.reasoning_model,
        &b.reasoning_model,
        "思考模型不同",
    );
    push_difference(
        &mut risks,
        "different_image_platform",
        &a.image_platform,
        &b.image_platform,
        "生图平台不同",
    );
    push_difference(
        &mut risks,
        "different_image_model",
        &a.image_model,
        &b.image_model,
        "生图模型不同",
    );
    if (a.coverage - b.coverage).abs() > 0.000_001 {
        risks.push(ComparisonRisk {
            code: "different_coverage".into(),
            message: format!(
                "覆盖率不同：A {:.0}% / B {:.0}%",
                a.coverage * 100.0,
                b.coverage * 100.0
            ),
        });
    }
    if !non_comparable_shots.is_empty() {
        risks.push(ComparisonRisk {
            code: "partial_overlap".into(),
            message: format!(
                "机位仅部分重合：{} 个共同机位，{} 个单侧机位",
                common_shots.len(),
                non_comparable_shots.len()
            ),
        });
    }
    let state = if risks.is_empty() {
        "controlled"
    } else {
        "has_risks"
    };
    Ok(ComparisonControlAssessment {
        state: state.into(),
        runs: ComparisonRuns { a, b },
        common_shots,
        non_comparable_shots,
        risks,
    })
}

pub(crate) fn common_shots_for_runs(
    repository_path: &Path,
    run_a_id: &str,
    run_b_id: &str,
) -> Result<Vec<String>, String> {
    Ok(assess_comparison_controls_path(repository_path, run_a_id, run_b_id)?.common_shots)
}

fn read_run_snapshot(
    root: &Path,
    registry: &Value,
    run_id: &str,
) -> Result<ComparisonRunSnapshot, String> {
    let record = registry
        .get("evaluation_runs")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("run_id").and_then(Value::as_str) == Some(run_id))
        })
        .ok_or_else(|| format!("未登记 Run：{run_id}"))?;
    let run_root = resolve_registered_path(
        root,
        record
            .get("path")
            .and_then(Value::as_str)
            .ok_or("Run 注册记录缺少路径。")?,
    )?;
    let run: Value = read_json(&run_root.join("run.json"), "run.json")?;
    if run.get("run_id").and_then(Value::as_str) != Some(run_id) {
        return Err(format!("Run 文件身份与注册表不一致：{run_id}"));
    }
    let generated_shots = string_array(run.pointer("/shot_contract/generated_shots"));
    let planned_shots = string_array(run.pointer("/shot_contract/planned_shots"));
    let coverage = run
        .pointer("/shot_contract/coverage/ratio")
        .and_then(Value::as_f64)
        .or_else(|| record.get("coverage").and_then(Value::as_f64))
        .unwrap_or(0.0);
    Ok(ComparisonRunSnapshot {
        run_id: run_id.into(),
        prompt_reference: required_text(&run, "prompt_reference")?.into(),
        case_reference: required_text(&run, "case_reference")?.into(),
        reasoning_model: run
            .pointer("/reasoning_model/model")
            .and_then(Value::as_str)
            .unwrap_or("")
            .into(),
        image_platform: run
            .pointer("/image_generation/platform")
            .and_then(Value::as_str)
            .unwrap_or("")
            .into(),
        image_model: run
            .pointer("/image_generation/model")
            .and_then(Value::as_str)
            .unwrap_or("")
            .into(),
        coverage,
        planned_shots,
        generated_shots,
    })
}

fn push_difference(risks: &mut Vec<ComparisonRisk>, code: &str, a: &str, b: &str, label: &str) {
    if a != b {
        risks.push(ComparisonRisk {
            code: code.into(),
            message: format!("{label}：A {} / B {}", display(a), display(b)),
        });
    }
}

fn display(value: &str) -> &str {
    if value.is_empty() { "未填写" } else { value }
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

fn string_array(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

fn required_text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|item| !item.is_empty())
        .ok_or_else(|| format!("Run 缺少字段：{key}"))
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path, label: &str) -> Result<T, String> {
    let body = fs::read_to_string(path).map_err(|error| format!("无法读取 {label}：{error}"))?;
    serde_json::from_str(body.strip_prefix('\u{feff}').unwrap_or(&body))
        .map_err(|error| format!("{label} 无法解析：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn reports_real_control_risks_without_blocking_the_comparison() {
        let result =
            assess_comparison_controls_path(&repository(), "RUN-20260818-001", "RUN-20260825-001")
                .expect("control assessment");
        assert_eq!(result.state, "has_risks");
        assert!(!result.risks.is_empty());
        assert!(!result.common_shots.is_empty());
        assert!(
            result
                .risks
                .iter()
                .any(|item| item.code == "different_case")
        );
    }

    #[test]
    fn rejects_unregistered_or_malformed_run_ids() {
        assert!(
            assess_comparison_controls_path(&repository(), "RUN-invalid", "RUN-20260825-001")
                .is_err()
        );
        assert!(
            assess_comparison_controls_path(&repository(), "RUN-20260825-999", "RUN-20260825-001")
                .is_err()
        );
    }
}
