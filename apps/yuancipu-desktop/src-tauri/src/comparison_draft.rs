use crate::{
    comparison_control::common_shots_for_runs, error::CommandError,
    repository::validate_repository_path,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonDraft {
    schema_version: u64,
    repository_id: String,
    run_a_id: String,
    run_b_id: String,
    common_shots: Vec<String>,
    risk_acknowledged: bool,
    updated_at: Option<String>,
    shot_judgments: BTreeMap<String, DraftShotJudgment>,
    #[serde(default)]
    overall_notes: String,
    #[serde(default)]
    improvement_requirements: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DraftShotJudgment {
    result: String,
    reason: String,
}

#[tauri::command]
pub fn load_comparison_draft(
    app: AppHandle,
    repository_path: String,
    run_a_id: String,
    run_b_id: String,
) -> Result<ComparisonDraft, CommandError> {
    let repository = validate_repository_path(Path::new(&repository_path))
        .map_err(|message| draft_error("repository_invalid", message))?;
    let common_shots = common_shots_for_runs(Path::new(&repository.path), &run_a_id, &run_b_id)
        .map_err(|message| draft_error("comparison_draft_invalid", message))?;
    let target = draft_path(&app, &repository.path, &run_a_id, &run_b_id)?;
    if !target.exists() {
        return Ok(empty_draft(
            &repository.repository_id,
            &run_a_id,
            &run_b_id,
            common_shots,
        ));
    }
    let body = fs::read_to_string(&target).map_err(|error| {
        draft_error(
            "comparison_draft_read_failed",
            format!("无法读取本机对比草稿：{error}"),
        )
    })?;
    let draft: ComparisonDraft = serde_json::from_str(&body).map_err(|error| {
        draft_error(
            "comparison_draft_read_failed",
            format!("本机对比草稿无法解析：{error}"),
        )
    })?;
    validate_draft(
        &draft,
        &repository.repository_id,
        &run_a_id,
        &run_b_id,
        &common_shots,
    )
    .map_err(|message| draft_error("comparison_draft_invalid", message))?;
    Ok(draft)
}

#[tauri::command]
pub fn save_comparison_draft(
    app: AppHandle,
    repository_path: String,
    run_a_id: String,
    run_b_id: String,
    risk_acknowledged: bool,
    mut shot_judgments: BTreeMap<String, DraftShotJudgment>,
    overall_notes: String,
    improvement_requirements: String,
) -> Result<ComparisonDraft, CommandError> {
    let repository = validate_repository_path(Path::new(&repository_path))
        .map_err(|message| draft_error("repository_invalid", message))?;
    let common_shots = common_shots_for_runs(Path::new(&repository.path), &run_a_id, &run_b_id)
        .map_err(|message| draft_error("comparison_draft_invalid", message))?;
    for judgment in shot_judgments.values_mut() {
        judgment.reason = judgment.reason.trim().to_string();
    }
    let mut draft = ComparisonDraft {
        schema_version: 1,
        repository_id: repository.repository_id,
        run_a_id: run_a_id.clone(),
        run_b_id: run_b_id.clone(),
        common_shots: common_shots.clone(),
        risk_acknowledged,
        updated_at: Some(
            OffsetDateTime::now_utc()
                .format(&Rfc3339)
                .map_err(|error| {
                    draft_error(
                        "comparison_draft_write_failed",
                        format!("无法生成草稿时间：{error}"),
                    )
                })?,
        ),
        shot_judgments,
        overall_notes: overall_notes.trim().to_string(),
        improvement_requirements: improvement_requirements.trim().to_string(),
    };
    validate_draft(
        &draft,
        &draft.repository_id,
        &run_a_id,
        &run_b_id,
        &common_shots,
    )
    .map_err(|message| draft_error("comparison_draft_invalid", message))?;
    let target = draft_path(&app, &repository.path, &run_a_id, &run_b_id)?;
    write_draft_to_path(&target, &draft)
        .map_err(|message| draft_error("comparison_draft_write_failed", message))?;
    // Ensure the returned value is the normalized, persisted draft.
    draft.common_shots = common_shots;
    Ok(draft)
}

fn empty_draft(
    repository_id: &str,
    run_a_id: &str,
    run_b_id: &str,
    common_shots: Vec<String>,
) -> ComparisonDraft {
    ComparisonDraft {
        schema_version: 1,
        repository_id: repository_id.into(),
        run_a_id: run_a_id.into(),
        run_b_id: run_b_id.into(),
        common_shots,
        risk_acknowledged: false,
        updated_at: None,
        shot_judgments: BTreeMap::new(),
        overall_notes: String::new(),
        improvement_requirements: String::new(),
    }
}

fn validate_draft(
    draft: &ComparisonDraft,
    repository_id: &str,
    run_a_id: &str,
    run_b_id: &str,
    common_shots: &[String],
) -> Result<(), String> {
    if draft.schema_version != 1 || draft.repository_id != repository_id {
        return Err("本机对比草稿不属于当前仓库或版本不受支持。".into());
    }
    if run_a_id == run_b_id || draft.run_a_id != run_a_id || draft.run_b_id != run_b_id {
        return Err("本机对比草稿的 A/B Run 身份不一致。".into());
    }
    if draft.common_shots != common_shots {
        return Err("两侧 Run 的共同机位已变化，请重新执行受控性检查。".into());
    }
    if draft
        .updated_at
        .as_deref()
        .is_some_and(|value| OffsetDateTime::parse(value, &Rfc3339).is_err())
    {
        return Err("本机对比草稿更新时间无效。".into());
    }
    let allowed = common_shots.iter().collect::<BTreeSet<_>>();
    for (shot, judgment) in &draft.shot_judgments {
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
    if draft.overall_notes.chars().count() > 10_000
        || draft.improvement_requirements.chars().count() > 10_000
    {
        return Err("整组总体备注和下一版改进要求分别不能超过 10000 个字符。".into());
    }
    Ok(())
}

fn draft_path(
    app: &AppHandle,
    repository_path: &str,
    run_a_id: &str,
    run_b_id: &str,
) -> Result<PathBuf, CommandError> {
    let repository_key = format!("{:x}", Sha256::digest(repository_path.as_bytes()));
    app.path()
        .app_config_dir()
        .map(|root| {
            root.join("comparison-drafts")
                .join(repository_key)
                .join(format!("{run_a_id}--{run_b_id}.json"))
        })
        .map_err(|error| {
            draft_error(
                "comparison_draft_path_failed",
                format!("无法定位本机对比草稿目录：{error}"),
            )
        })
}

fn write_draft_to_path(target: &Path, draft: &ComparisonDraft) -> Result<(), String> {
    let parent = target.parent().ok_or("本机对比草稿路径无效。")?;
    fs::create_dir_all(parent).map_err(|error| format!("无法创建本机对比草稿目录：{error}"))?;
    let temporary = target.with_extension(format!("json.{}.tmp", std::process::id()));
    let payload = serde_json::to_vec_pretty(draft)
        .map_err(|error| format!("无法生成本机对比草稿：{error}"))?;
    fs::write(&temporary, payload).map_err(|error| format!("无法写入本机对比草稿：{error}"))?;
    let backup = target.with_extension("json.bak");
    if target.exists() {
        if backup.exists() {
            fs::remove_file(&backup).map_err(|error| format!("无法清理旧草稿备份：{error}"))?;
        }
        fs::rename(target, &backup).map_err(|error| format!("无法备份本机对比草稿：{error}"))?;
    }
    if let Err(error) = fs::rename(&temporary, target) {
        if backup.exists() {
            let _ = fs::rename(&backup, target);
        }
        return Err(format!("无法替换本机对比草稿：{error}"));
    }
    if backup.exists() {
        fs::remove_file(&backup).map_err(|error| format!("草稿已保存，但无法清理备份：{error}"))?;
    }
    Ok(())
}

fn draft_error(code: &'static str, message: impl Into<String>) -> CommandError {
    CommandError::new(code, message, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample(common_shots: Vec<String>) -> ComparisonDraft {
        let mut draft = empty_draft(
            "FR-META-PROMPT",
            "RUN-20260818-001",
            "RUN-20260825-001",
            common_shots,
        );
        draft.updated_at = Some("2026-08-27T10:00:00Z".into());
        draft.shot_judgments.insert(
            "01".into(),
            DraftShotJudgment {
                result: "a_better".into(),
                reason: "A 的商品轮廓更准确。".into(),
            },
        );
        draft
    }

    #[test]
    fn atomically_round_trips_a_local_only_comparison_draft() {
        let common = vec!["01".into(), "02".into()];
        let draft = sample(common.clone());
        validate_draft(
            &draft,
            "FR-META-PROMPT",
            "RUN-20260818-001",
            "RUN-20260825-001",
            &common,
        )
        .expect("draft should validate");
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "yuancipu-comparison-draft-{}-{unique}",
            std::process::id()
        ));
        let target = root.join("draft.json");
        write_draft_to_path(&target, &draft).expect("draft should save");
        let restored: ComparisonDraft =
            serde_json::from_str(&fs::read_to_string(&target).unwrap()).unwrap();
        assert_eq!(restored.shot_judgments.len(), 1);
        assert!(!target.with_extension("json.bak").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_missing_reasons_and_non_common_shots() {
        let common = vec!["01".into()];
        let mut draft = sample(common.clone());
        draft.shot_judgments.get_mut("01").unwrap().reason.clear();
        assert!(
            validate_draft(
                &draft,
                "FR-META-PROMPT",
                "RUN-20260818-001",
                "RUN-20260825-001",
                &common
            )
            .is_err()
        );
        draft.shot_judgments.remove("01");
        draft.shot_judgments.insert(
            "09".into(),
            DraftShotJudgment {
                result: "equal".into(),
                reason: "接近。".into(),
            },
        );
        assert!(
            validate_draft(
                &draft,
                "FR-META-PROMPT",
                "RUN-20260818-001",
                "RUN-20260825-001",
                &common
            )
            .is_err()
        );
    }

    #[test]
    fn loads_older_local_drafts_without_group_summary_fields() {
        let common = vec!["01".into(), "02".into()];
        let draft = sample(common.clone());
        let mut value = serde_json::to_value(draft).unwrap();
        value.as_object_mut().unwrap().remove("overallNotes");
        value
            .as_object_mut()
            .unwrap()
            .remove("improvementRequirements");
        let restored: ComparisonDraft =
            serde_json::from_value(value).expect("older draft should remain readable");
        assert!(restored.overall_notes.is_empty());
        assert!(restored.improvement_requirements.is_empty());
        validate_draft(
            &restored,
            "FR-META-PROMPT",
            "RUN-20260818-001",
            "RUN-20260825-001",
            &common,
        )
        .expect("restored draft should validate");
    }
}
