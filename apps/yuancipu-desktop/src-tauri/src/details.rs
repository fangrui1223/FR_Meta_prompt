use crate::{
    error::CommandError,
    indexer::resolve_registered_path,
    repository::validate_repository_path,
    run_initial_assessment::{RunInitialAssessmentResult, read_run_initial_assessment_path},
};
use serde::Serialize;
use serde_json::Value;
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionRunDetail {
    pub run_id: String,
    pub created_at: String,
    pub status: String,
    pub run_mode: String,
    pub prompt_reference: String,
    pub case_reference: String,
    pub reasoning_model: String,
    pub image_platform: String,
    pub image_model: String,
    pub coverage: CoverageDetail,
    pub contact_sheet: Option<String>,
    pub reference_board: Option<String>,
    pub reference_images: Vec<DetailImage>,
    pub shots: Vec<ShotDetail>,
    pub evaluation: EvaluationDetail,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageDetail {
    pub generated_count: u64,
    pub contract_total: u64,
    pub ratio: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetailImage {
    pub key: String,
    pub label: String,
    pub path: String,
    pub width: Option<u64>,
    pub height: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotDetail {
    pub shot: String,
    pub status: String,
    pub image: Option<String>,
    pub prompt_available: bool,
    pub width: Option<u64>,
    pub height: Option<u64>,
    pub notes: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationDetail {
    pub evidence_status: String,
    pub stability_status: String,
    pub ai_score: Option<f64>,
    pub human_score: Option<f64>,
    pub human_decision: Option<String>,
    pub initial_assessment: RunInitialAssessmentResult,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotPrompt {
    pub run_id: String,
    pub shot: String,
    pub body: String,
}

#[tauri::command]
pub fn read_version_run_detail(
    repository_path: String,
    prompt_id: String,
    version: String,
    run_id: String,
) -> Result<VersionRunDetail, CommandError> {
    read_version_run_detail_path(Path::new(&repository_path), &prompt_id, &version, &run_id)
        .map_err(|message| CommandError::new("version_run_detail_failed", message, true))
}

#[tauri::command]
pub fn read_run_shot_prompt(
    repository_path: String,
    run_id: String,
    shot: String,
) -> Result<ShotPrompt, CommandError> {
    read_run_shot_prompt_path(Path::new(&repository_path), &run_id, &shot)
        .map_err(|message| CommandError::new("shot_prompt_read_failed", message, true))
}

fn read_version_run_detail_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    run_id: &str,
) -> Result<VersionRunDetail, String> {
    validate_keys(prompt_id, version, run_id, None)?;
    let (root, registry) = load_registry(repository_path)?;
    let run_entry = find_run(&registry, run_id)?;
    let expected_prefix = format!("{prompt_id}@{version}#");
    let prompt_reference = text(run_entry, "prompt_reference");
    if !prompt_reference.starts_with(&expected_prefix) {
        return Err("Run 未关联到请求的 Prompt 版本。".into());
    }
    let run_relative = required_text(run_entry, "path")?;
    let run_root = resolve_registered_path(&root, run_relative)?;
    let run: Value = read_json(&run_root.join("run.json"), "Run")?;
    if text(&run, "run_id") != run_id || text(&run, "prompt_reference") != prompt_reference {
        return Err("Run 文件身份与注册表不一致。".into());
    }

    let case_reference = text(&run, "case_reference").to_string();
    let (case_id, case_version) = case_reference
        .split_once('@')
        .ok_or("Case 稳定引用无效。")?;
    let case_entry = registry
        .get("evaluation_cases")
        .and_then(Value::as_array)
        .and_then(|items| {
            items.iter().find(|item| {
                text(item, "case_id") == case_id && text(item, "version") == case_version
            })
        })
        .ok_or("Run 关联的 Case 未登记。")?;
    let case_relative = required_text(case_entry, "path")?;
    let case_root = resolve_registered_path(&root, case_relative)?;
    let case: Value = read_json(&case_root.join("case.json"), "Case")?;
    if text(&case, "case_id") != case_id || text(&case, "version") != case_version {
        return Err("Case 文件身份与注册表不一致。".into());
    }

    let mut reference_images = Vec::new();
    if let Some(roles) = case.get("reference_roles").and_then(Value::as_object) {
        let mut role_names: Vec<_> = roles.keys().collect();
        role_names.sort();
        for role in role_names {
            for (index, item) in roles
                .get(role)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                let relative = required_text(item, "path")?;
                safe_existing_file(&case_root, relative)?;
                reference_images.push(DetailImage {
                    key: format!("{role}-{}", index + 1),
                    label: role.to_string(),
                    path: repository_relative(case_relative, relative),
                    width: item.get("width").and_then(Value::as_u64),
                    height: item.get("height").and_then(Value::as_u64),
                });
            }
        }
    }

    let mut shots = Vec::new();
    if let Some(results) = run.get("shot_results").and_then(Value::as_object) {
        let mut shot_names: Vec<_> = results.keys().collect();
        shot_names.sort();
        for shot in shot_names {
            let item = &results[shot];
            let image = item
                .get("image")
                .and_then(Value::as_str)
                .map(|relative| {
                    safe_existing_file(&run_root, relative)?;
                    Ok::<String, String>(repository_relative(run_relative, relative))
                })
                .transpose()?;
            let prompt_available = item
                .get("prompt")
                .and_then(Value::as_str)
                .map(|relative| safe_existing_file(&run_root, relative).is_ok())
                .unwrap_or(false);
            shots.push(ShotDetail {
                shot: shot.to_string(),
                status: text(item, "status").to_string(),
                image,
                prompt_available,
                width: item.get("width").and_then(Value::as_u64),
                height: item.get("height").and_then(Value::as_u64),
                notes: text(item, "notes").to_string(),
            });
        }
    }

    let ai = read_optional_json(&run_root.join("evaluation/ai-score.json"));
    let human = read_optional_json(&run_root.join("evaluation/human-score.json"));
    let coverage = run.pointer("/shot_contract/coverage");
    let reference_board = case
        .get("reference_board")
        .and_then(Value::as_str)
        .map(|relative| repository_relative(case_relative, relative));
    if let Some(relative) = case.get("reference_board").and_then(Value::as_str) {
        safe_existing_file(&case_root, relative)?;
    }
    let contact_sheet = run
        .get("contact_sheet")
        .and_then(Value::as_str)
        .map(|relative| repository_relative(run_relative, relative));
    if let Some(relative) = run.get("contact_sheet").and_then(Value::as_str) {
        safe_existing_file(&run_root, relative)?;
    }

    let initial_assessment = read_run_initial_assessment_path(repository_path, run_id)?;
    Ok(VersionRunDetail {
        run_id: run_id.into(),
        created_at: text(&run, "created_at").into(),
        status: text(&run, "status").into(),
        run_mode: text(&run, "run_mode").into(),
        prompt_reference: prompt_reference.into(),
        case_reference,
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
        coverage: CoverageDetail {
            generated_count: coverage
                .and_then(|value| value.get("generated_count"))
                .and_then(Value::as_u64)
                .unwrap_or(shots.iter().filter(|shot| shot.image.is_some()).count() as u64),
            contract_total: coverage
                .and_then(|value| value.get("contract_total"))
                .and_then(Value::as_u64)
                .unwrap_or(shots.len() as u64),
            ratio: coverage
                .and_then(|value| value.get("ratio"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0),
        },
        contact_sheet,
        reference_board,
        reference_images,
        shots,
        evaluation: EvaluationDetail {
            evidence_status: run
                .pointer("/evaluation/evidence_status")
                .and_then(Value::as_str)
                .unwrap_or("untested")
                .into(),
            stability_status: run
                .pointer("/evaluation/stability_status")
                .and_then(Value::as_str)
                .unwrap_or("not_assessed")
                .into(),
            ai_score: ai
                .as_ref()
                .and_then(|value| value.pointer("/totals/normalized_score_100"))
                .and_then(Value::as_f64),
            human_score: human
                .as_ref()
                .and_then(|value| value.pointer("/totals/normalized_score_100"))
                .and_then(Value::as_f64),
            human_decision: human
                .as_ref()
                .and_then(|value| value.get("final_decision"))
                .and_then(Value::as_str)
                .map(str::to_string),
            initial_assessment,
        },
    })
}

fn read_run_shot_prompt_path(
    repository_path: &Path,
    run_id: &str,
    shot: &str,
) -> Result<ShotPrompt, String> {
    validate_keys("MP-SAFE-000", "0.0.0", run_id, Some(shot))?;
    let (root, registry) = load_registry(repository_path)?;
    let run_entry = find_run(&registry, run_id)?;
    let run_root = resolve_registered_path(&root, required_text(run_entry, "path")?)?;
    let run: Value = read_json(&run_root.join("run.json"), "Run")?;
    if text(&run, "run_id") != run_id {
        return Err("Run 文件身份与注册表不一致。".into());
    }
    let prompt_relative = run
        .pointer(&format!("/shot_results/{shot}/prompt"))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Run 没有登记机位 {shot} 的实际提示词。"))?;
    let prompt_path = safe_existing_file(&run_root, prompt_relative)?;
    let metadata =
        fs::metadata(&prompt_path).map_err(|error| format!("无法检查机位提示词：{error}"))?;
    if metadata.len() > 5 * 1024 * 1024 {
        return Err("机位提示词超过 5 MB 安全上限。".into());
    }
    let body = fs::read_to_string(prompt_path)
        .map_err(|error| format!("机位提示词不是有效 UTF-8：{error}"))?;
    Ok(ShotPrompt {
        run_id: run_id.into(),
        shot: shot.into(),
        body,
    })
}

fn load_registry(repository_path: &Path) -> Result<(PathBuf, Value), String> {
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry = read_json(&root.join("registry.json"), "registry.json")?;
    Ok((root, registry))
}

fn find_run<'a>(registry: &'a Value, run_id: &str) -> Result<&'a Value, String> {
    registry
        .get("evaluation_runs")
        .and_then(Value::as_array)
        .and_then(|items| items.iter().find(|item| text(item, "run_id") == run_id))
        .ok_or_else(|| format!("未登记 Run：{run_id}"))
}

fn read_json(path: &Path, label: &str) -> Result<Value, String> {
    let contents =
        fs::read_to_string(path).map_err(|error| format!("无法读取 {label}：{error}"))?;
    serde_json::from_str(&contents).map_err(|error| format!("{label} 无法解析：{error}"))
}

fn read_optional_json(path: &Path) -> Option<Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|contents| serde_json::from_str(&contents).ok())
}

fn safe_existing_file(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|part| matches!(part, Component::ParentDir | Component::Prefix(_)))
    {
        return Err("详情文件路径越出对象目录。".into());
    }
    let canonical = root
        .join(relative_path)
        .canonicalize()
        .map_err(|_| format!("详情文件不存在：{relative}"))?;
    if !canonical.starts_with(root) || !canonical.is_file() {
        return Err("详情文件越出对象目录或不是普通文件。".into());
    }
    Ok(canonical)
}

fn repository_relative(base: &str, relative: &str) -> String {
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        relative.replace('\\', "/")
    )
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn required_text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| format!("缺少字段 {key}。"))
}

fn validate_keys(
    prompt_id: &str,
    version: &str,
    run_id: &str,
    shot: Option<&str>,
) -> Result<(), String> {
    let prompt_safe = prompt_id.starts_with("MP-")
        && prompt_id
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-');
    let version_safe = !version.is_empty()
        && version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'));
    let run_safe = run_id.starts_with("RUN-")
        && run_id
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-');
    let shot_safe = shot
        .map(|value| value.len() == 2 && value.bytes().all(|byte| byte.is_ascii_digit()))
        .unwrap_or(true);
    if !prompt_safe || !version_safe || !run_safe || !shot_safe {
        return Err("详情请求包含不安全标识符。".into());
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
    fn maps_registered_reference_and_generated_images_together() {
        let detail = read_version_run_detail_path(
            &current_repository(),
            "MP-ECOM-TROUSERS-001",
            "10.0.0",
            "RUN-20260825-001",
        )
        .expect("detail should resolve");
        assert_eq!(detail.reference_images.len(), 4);
        assert_eq!(detail.shots.len(), 9);
        assert_eq!(detail.coverage.ratio, 1.0);
    }

    #[test]
    fn reads_one_registered_shot_prompt_and_rejects_path_like_shots() {
        let prompt = read_run_shot_prompt_path(&current_repository(), "RUN-20260825-001", "01")
            .expect("shot prompt should resolve");
        assert!(!prompt.body.trim().is_empty());
        assert!(
            read_run_shot_prompt_path(&current_repository(), "RUN-20260825-001", "../01").is_err()
        );
    }
}
