use crate::error::CommandError;
use crate::repository::{validate_repository_path, RepositorySummary};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryIndex {
    pub status: &'static str,
    pub repository: RepositorySummary,
    pub families: Vec<FamilyIndex>,
    pub diagnostics: Vec<IndexDiagnostic>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyIndex {
    pub prompt_id: String,
    pub title_zh_cn: String,
    pub title_en_us: Option<String>,
    pub path: String,
    pub family_status: String,
    pub source_language: String,
    pub languages: Vec<String>,
    pub latest_release: Option<String>,
    pub recommended_version: Option<String>,
    pub latest_draft: Option<String>,
    pub evidence_status: String,
    pub target_models: Vec<String>,
    pub tags: Vec<String>,
    pub case_count: usize,
    pub run_count: usize,
    pub management_present: bool,
    pub management_updated_at: Option<String>,
    pub display_name: Option<String>,
    pub notes: Option<String>,
    pub cover_image: Option<String>,
    pub cover_run_id: Option<String>,
    pub cover_mode: Option<String>,
    pub versions: Vec<VersionIndex>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionIndex {
    pub prompt_id: String,
    pub version: String,
    pub experiment_id: Option<String>,
    pub status: String,
    pub created_at: String,
    pub parent_version: Option<String>,
    pub title_zh_cn: Option<String>,
    pub title_en_us: Option<String>,
    pub content_type: String,
    pub source_language: Option<String>,
    pub languages: Vec<String>,
    pub evidence_status: Option<String>,
    pub change_summary: Option<String>,
    pub manifest_path: String,
    pub content_complete: bool,
    pub output_count: Option<u64>,
    pub reference_count: Option<u64>,
    pub display_name: Option<String>,
    pub notes: Option<String>,
    pub satisfaction_grade: Option<String>,
    pub iteration_summary: Option<IterationSummary>,
    pub iteration_summary_source: Option<String>,
    pub usage_guide: Option<crate::usage_guide::UsageGuide>,
    pub usage_guide_source: Option<String>,
    pub representative_run: Option<String>,
    pub visibility: String,
    pub runs: Vec<RunIndex>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IterationSummary {
    pub reason: String,
    #[serde(alias = "solved_issues")]
    pub solved_issues: Vec<String>,
    #[serde(alias = "remaining_issues")]
    pub remaining_issues: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunIndex {
    #[serde(alias = "run_id")]
    pub run_id: String,
    #[serde(alias = "created_at")]
    pub created_at: String,
    pub status: String,
    #[serde(alias = "run_mode")]
    pub run_mode: String,
    #[serde(
        default,
        alias = "prompt_reference",
        deserialize_with = "nullable_string"
    )]
    pub prompt_reference: String,
    #[serde(default, alias = "primary_prompt_reference")]
    pub primary_prompt_reference: Option<String>,
    #[serde(default, alias = "execution_reference")]
    pub execution_reference: Option<String>,
    #[serde(default, alias = "execution_artifact")]
    pub execution_artifact: Option<Value>,
    #[serde(
        default,
        alias = "case_reference",
        deserialize_with = "nullable_string"
    )]
    pub case_reference: String,
    #[serde(default, alias = "generated_shots")]
    pub generated_shots: Vec<String>,
    #[serde(default)]
    pub coverage: f64,
    #[serde(alias = "contact_sheet")]
    pub contact_sheet: Option<String>,
    pub path: String,
}

fn nullable_string<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexDiagnostic {
    pub severity: &'static str,
    pub code: &'static str,
    pub object_reference: String,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct RegistryDocument {
    prompt_families: Vec<RegistryFamily>,
    #[serde(default)]
    evaluation_cases: Vec<RegistryCase>,
    #[serde(default)]
    evaluation_runs: Vec<RunIndex>,
}

#[derive(Debug, Deserialize)]
struct RegistryFamily {
    prompt_id: String,
    title: HashMap<String, String>,
    path: String,
    family_status: String,
    source_language: String,
    #[serde(default)]
    languages: Vec<String>,
    latest_release: Option<String>,
    recommended_version: Option<String>,
    latest_draft: Option<String>,
    current_evaluation_evidence_status: String,
    #[serde(default)]
    target_models: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    versions: Vec<RegistryVersion>,
}

#[derive(Debug, Deserialize)]
struct RegistryVersion {
    version: String,
    status: String,
    created_at: String,
    manifest: String,
}

#[derive(Debug, Deserialize)]
struct RegistryCase {
    prompt_family: String,
}

#[derive(Debug, Deserialize)]
struct ManagementDocument {
    prompt_id: String,
    updated_at: String,
    family: ManagementFamily,
    #[serde(default)]
    versions: HashMap<String, ManagementVersion>,
}

#[derive(Debug, Deserialize)]
struct ManagementFamily {
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    notes: String,
    recommended_version: Option<String>,
    cover: ManagementCover,
}

#[derive(Debug, Deserialize)]
struct ManagementCover {
    mode: String,
    run_id: Option<String>,
    image_path: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct ManagementVersion {
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    notes: String,
    satisfaction_grade: Option<String>,
    iteration_summary: Option<IterationSummary>,
    #[serde(default)]
    usage_guide: Option<crate::usage_guide::UsageGuide>,
    representative_run: Option<String>,
    #[serde(default = "visible_by_default")]
    visibility: String,
}

fn visible_by_default() -> String {
    "visible".into()
}

#[tauri::command]
pub fn build_repository_index(path: String) -> Result<RepositoryIndex, CommandError> {
    build_repository_index_path(Path::new(&path))
        .map_err(|message| CommandError::new("repository_index_failed", message, true))
}

fn build_repository_index_path(path: &Path) -> Result<RepositoryIndex, String> {
    let repository = validate_repository_path(path)?;
    let root = path
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry_contents = fs::read_to_string(root.join("registry.json"))
        .map_err(|error| format!("无法读取 registry.json：{error}"))?;
    let registry: RegistryDocument = serde_json::from_str(&registry_contents)
        .map_err(|error| format!("registry.json 无法建立索引：{error}"))?;

    let mut diagnostics = Vec::new();
    let mut runs_by_version: HashMap<(String, String), Vec<RunIndex>> = HashMap::new();
    for run in &registry.evaluation_runs {
        // Primary reference groups a retained round; it is never substituted for
        // the actual tested prompt reference exposed to callers.
        let association = if run.prompt_reference.is_empty() && run.execution_reference.is_some() {
            run.primary_prompt_reference.as_deref().unwrap_or("")
        } else {
            &run.prompt_reference
        };
        if let Some((prompt_id, version)) = parse_prompt_reference(association) {
            runs_by_version
                .entry((prompt_id.to_string(), version.to_string()))
                .or_default()
                .push(run.clone());
        } else {
            diagnostics.push(IndexDiagnostic {
                severity: "error",
                code: "invalid_prompt_reference",
                object_reference: run.run_id.clone(),
                path: run.path.clone(),
                message: format!("无法解析 Prompt 稳定引用 {}。", run.prompt_reference),
            });
        }
    }
    for runs in runs_by_version.values_mut() {
        runs.sort_by(|left, right| {
            left.created_at
                .cmp(&right.created_at)
                .then(left.run_id.cmp(&right.run_id))
        });
    }

    let mut families = Vec::with_capacity(registry.prompt_families.len());
    for family in registry.prompt_families {
        let management_path = root.join(&family.path).join("management.json");
        let management = if management_path.is_file() {
            match fs::read_to_string(&management_path)
                .map_err(|error| error.to_string())
                .and_then(|contents| {
                    serde_json::from_str::<ManagementDocument>(&contents)
                        .map_err(|error| error.to_string())
                }) {
                Ok(document) if document.prompt_id == family.prompt_id => Some(document),
                Ok(_) => {
                    diagnostics.push(IndexDiagnostic {
                        severity: "warning",
                        code: "management_identity_mismatch",
                        object_reference: family.prompt_id.clone(),
                        path: format!("{}/management.json", family.path),
                        message: "管理注释的 prompt_id 与家族不一致，已忽略该文件。".into(),
                    });
                    None
                }
                Err(error) => {
                    diagnostics.push(IndexDiagnostic {
                        severity: "warning",
                        code: "management_parse_failed",
                        object_reference: family.prompt_id.clone(),
                        path: format!("{}/management.json", family.path),
                        message: format!("管理注释无法读取，已回退到注册表与 Manifest：{error}"),
                    });
                    None
                }
            }
        } else {
            None
        };
        if let Some(document) = &management {
            if document.family.recommended_version != family.recommended_version {
                diagnostics.push(IndexDiagnostic {
                    severity: "warning",
                    code: "management_recommendation_mismatch",
                    object_reference: family.prompt_id.clone(),
                    path: format!("{}/management.json", family.path),
                    message:
                        "管理注释的推荐版本镜像与 registry.json 不一致；界面继续以注册表为准。"
                            .into(),
                });
            }
        }
        let case_count = registry
            .evaluation_cases
            .iter()
            .filter(|case| case.prompt_family == family.prompt_id)
            .count();
        let mut versions = Vec::with_capacity(family.versions.len());

        for registered in family.versions {
            let object_reference = format!("{}@{}", family.prompt_id, registered.version);
            let manifest_path = match resolve_registered_path(&root, &registered.manifest) {
                Ok(path) => path,
                Err(message) => {
                    diagnostics.push(IndexDiagnostic {
                        severity: "error",
                        code: "invalid_manifest_path",
                        object_reference: object_reference.clone(),
                        path: registered.manifest.clone(),
                        message,
                    });
                    versions.push(fallback_version(&family.prompt_id, registered, Vec::new()));
                    continue;
                }
            };

            let runs = runs_by_version
                .remove(&(family.prompt_id.clone(), registered.version.clone()))
                .unwrap_or_default();
            let annotation = management
                .as_ref()
                .and_then(|document| document.versions.get(&registered.version))
                .cloned();
            let manifest_contents = match fs::read_to_string(&manifest_path) {
                Ok(contents) => contents,
                Err(error) => {
                    diagnostics.push(IndexDiagnostic {
                        severity: "error",
                        code: "manifest_read_failed",
                        object_reference: object_reference.clone(),
                        path: registered.manifest.clone(),
                        message: format!("无法读取 Manifest：{error}"),
                    });
                    versions.push(fallback_version(&family.prompt_id, registered, runs));
                    continue;
                }
            };
            let manifest: Value = match serde_json::from_str(&manifest_contents) {
                Ok(manifest) => manifest,
                Err(error) => {
                    diagnostics.push(IndexDiagnostic {
                        severity: "error",
                        code: "manifest_parse_failed",
                        object_reference: object_reference.clone(),
                        path: registered.manifest.clone(),
                        message: format!("Manifest 无法解析：{error}"),
                    });
                    versions.push(fallback_version(&family.prompt_id, registered, runs));
                    continue;
                }
            };

            let manifest_prompt_id = string_at(&manifest, "prompt_id");
            let manifest_version = string_at(&manifest, "version");
            if manifest_prompt_id != Some(family.prompt_id.as_str())
                || manifest_version != Some(registered.version.as_str())
            {
                diagnostics.push(IndexDiagnostic {
                    severity: "error",
                    code: "manifest_identity_mismatch",
                    object_reference: object_reference.clone(),
                    path: registered.manifest.clone(),
                    message: "Manifest 的 prompt_id 或 version 与注册表不一致。".into(),
                });
            }

            let content_complete = inspect_content_files(
                &manifest,
                manifest_path.parent().unwrap_or(&root),
                &object_reference,
                &registered.manifest,
                &mut diagnostics,
            );
            let languages = manifest
                .get("synced_languages")
                .and_then(Value::as_array)
                .map(|values| {
                    values
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let manifest_summary = manifest_iteration_summary(&manifest);
            let management_summary = annotation
                .as_ref()
                .and_then(|item| item.iteration_summary.clone());
            let iteration_summary_source = if management_summary.is_some() {
                Some("management".into())
            } else if manifest_summary.is_some() {
                Some("manifest".into())
            } else {
                None
            };

            let (usage_guide, usage_guide_source) = crate::usage_guide::resolve(
                &manifest, annotation.as_ref().and_then(|item| item.usage_guide.as_ref()),
            );
            versions.push(VersionIndex {
                prompt_id: family.prompt_id.clone(),
                version: registered.version.clone(),
                experiment_id: optional_string_at(&manifest, "experiment_id"),
                status: string_at(&manifest, "status")
                    .unwrap_or(&registered.status)
                    .to_string(),
                created_at: string_at(&manifest, "created_at")
                    .unwrap_or(&registered.created_at)
                    .to_string(),
                parent_version: optional_string_at(&manifest, "parent_version"),
                title_zh_cn: localized_string(&manifest, "title", "zh-CN"),
                title_en_us: localized_string(&manifest, "title", "en-US"),
                content_type: string_at(&manifest, "content_type")
                    .unwrap_or("prompt")
                    .to_string(),
                source_language: optional_string_at(&manifest, "source_language"),
                languages,
                evidence_status: optional_string_at(
                    &manifest,
                    "initial_evaluation_evidence_status",
                ),
                change_summary: compact_value(manifest.get("change_summary")),
                manifest_path: registered.manifest,
                content_complete,
                output_count: manifest_output_count(&manifest),
                reference_count: manifest
                    .pointer("/input_contract/reference_count")
                    .and_then(Value::as_u64),
                display_name: annotation
                    .as_ref()
                    .map(|item| item.display_name.clone())
                    .filter(|value| !value.is_empty()),
                notes: annotation
                    .as_ref()
                    .map(|item| item.notes.clone())
                    .filter(|value| !value.is_empty()),
                satisfaction_grade: annotation
                    .as_ref()
                    .and_then(|item| item.satisfaction_grade.clone()),
                iteration_summary: management_summary.or(manifest_summary),
                iteration_summary_source,
                usage_guide,
                usage_guide_source,
                representative_run: annotation
                    .as_ref()
                    .and_then(|item| item.representative_run.clone()),
                visibility: annotation
                    .map(|item| item.visibility)
                    .unwrap_or_else(visible_by_default),
                runs,
            });
        }

        let run_count = versions.iter().map(|version| version.runs.len()).sum();
        families.push(FamilyIndex {
            prompt_id: family.prompt_id,
            title_zh_cn: family
                .title
                .get("zh-CN")
                .cloned()
                .unwrap_or_else(|| "未命名家族".into()),
            title_en_us: family.title.get("en-US").cloned(),
            path: family.path,
            family_status: family.family_status,
            source_language: family.source_language,
            languages: family.languages,
            latest_release: family.latest_release,
            recommended_version: family.recommended_version,
            latest_draft: family.latest_draft,
            evidence_status: family.current_evaluation_evidence_status,
            target_models: family.target_models,
            tags: family.tags,
            case_count,
            run_count,
            management_present: management.is_some(),
            management_updated_at: management
                .as_ref()
                .map(|document| document.updated_at.clone()),
            display_name: management
                .as_ref()
                .map(|document| document.family.display_name.clone())
                .filter(|value| !value.is_empty()),
            notes: management
                .as_ref()
                .map(|document| document.family.notes.clone())
                .filter(|value| !value.is_empty()),
            cover_image: management.as_ref().and_then(|document| {
                (document.family.cover.mode == "manual")
                    .then(|| document.family.cover.image_path.clone())
                    .flatten()
            }),
            cover_run_id: management
                .as_ref()
                .and_then(|document| document.family.cover.run_id.clone()),
            cover_mode: management
                .as_ref()
                .map(|document| document.family.cover.mode.clone()),
            versions,
        });
    }

    Ok(RepositoryIndex {
        status: if diagnostics.iter().any(|item| item.severity == "error") {
            "needs_attention"
        } else {
            "ready"
        },
        repository,
        families,
        diagnostics,
    })
}

fn fallback_version(
    prompt_id: &str,
    registered: RegistryVersion,
    runs: Vec<RunIndex>,
) -> VersionIndex {
    VersionIndex {
        prompt_id: prompt_id.into(),
        version: registered.version,
        experiment_id: None,
        status: registered.status,
        created_at: registered.created_at,
        parent_version: None,
        title_zh_cn: None,
        title_en_us: None,
        content_type: "unknown".into(),
        source_language: None,
        languages: Vec::new(),
        evidence_status: None,
        change_summary: None,
        manifest_path: registered.manifest,
        content_complete: false,
        output_count: None,
        reference_count: None,
        display_name: None,
        notes: None,
        satisfaction_grade: None,
        iteration_summary: None,
        iteration_summary_source: None,
        usage_guide: None,
        usage_guide_source: None,
        representative_run: None,
        visibility: visible_by_default(),
        runs,
    }
}

pub(crate) fn resolve_registered_path(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::Prefix(_)))
    {
        return Err("注册路径越出仓库边界。".into());
    }
    let candidate = root.join(relative_path);
    let canonical = candidate
        .canonicalize()
        .map_err(|_| "注册路径不存在或无法访问。".to_string())?;
    if !canonical.starts_with(root) {
        return Err("注册路径越出仓库边界。".into());
    }
    Ok(canonical)
}

fn inspect_content_files(
    manifest: &Value,
    version_root: &Path,
    object_reference: &str,
    manifest_path: &str,
    diagnostics: &mut Vec<IndexDiagnostic>,
) -> bool {
    let Some(files) = manifest.get("files").and_then(Value::as_object) else {
        diagnostics.push(IndexDiagnostic {
            severity: "error",
            code: "manifest_files_missing",
            object_reference: object_reference.into(),
            path: manifest_path.into(),
            message: "Manifest 缺少 files 对象。".into(),
        });
        return false;
    };

    let mut complete = !files.is_empty();
    for (role, value) in files {
        let Some(relative) = value.as_str() else {
            complete = false;
            diagnostics.push(IndexDiagnostic {
                severity: "error",
                code: "invalid_content_file",
                object_reference: object_reference.into(),
                path: manifest_path.into(),
                message: format!("files.{role} 不是字符串路径。"),
            });
            continue;
        };
        let content_path = Path::new(relative);
        let safe = !content_path.is_absolute()
            && !content_path
                .components()
                .any(|component| matches!(component, Component::ParentDir | Component::Prefix(_)));
        if !safe || !version_root.join(content_path).is_file() {
            complete = false;
            diagnostics.push(IndexDiagnostic {
                severity: "error",
                code: "content_file_missing",
                object_reference: object_reference.into(),
                path: format!("{manifest_path} -> {relative}"),
                message: format!("Manifest 登记的内容文件 {role} 不存在或越出版本目录。"),
            });
        }
    }
    complete
}

fn parse_prompt_reference(reference: &str) -> Option<(&str, &str)> {
    let (prompt_id, remainder) = reference.split_once('@')?;
    let version = remainder.split_once('#')?.0;
    if prompt_id.is_empty() || version.is_empty() {
        None
    } else {
        Some((prompt_id, version))
    }
}

pub(crate) fn manifest_output_count(manifest: &Value) -> Option<u64> {
    ["standalone_prompt_count", "default_deliverable_count"]
        .iter()
        .find_map(|key| {
            manifest
                .get("output_contract")?
                .get(*key)?
                .as_u64()
                .filter(|value| (1..=60).contains(value))
        })
}

fn string_at<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn optional_string_at(value: &Value, key: &str) -> Option<String> {
    string_at(value, key).map(str::to_string)
}

fn localized_string(value: &Value, key: &str, language: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_object)
        .and_then(|map| map.get(language))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn compact_value(value: Option<&Value>) -> Option<String> {
    let value = value?;
    if let Some(text) = value.as_str() {
        return Some(text.to_string());
    }
    serde_json::to_string(value).ok()
}

fn manifest_iteration_summary(manifest: &Value) -> Option<IterationSummary> {
    let record = manifest.get("iteration_record")?.as_object()?;
    let reason = record
        .get("reason")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    let solved_issues = string_list(record.get("solved_issues"));
    let remaining_issues = string_list(record.get("remaining_issues"));
    if reason.is_empty() && solved_issues.is_empty() && remaining_issues.is_empty() {
        return None;
    }
    Some(IterationSummary {
        reason,
        solved_issues,
        remaining_issues,
    })
}

fn string_list(value: Option<&Value>) -> Vec<String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_explicit_output_counts_for_standalone_and_campaign_contracts() {
        assert_eq!(
            manifest_output_count(&serde_json::json!({
                "output_contract": {"standalone_prompt_count": 1}
            })),
            Some(1)
        );
        assert_eq!(
            manifest_output_count(&serde_json::json!({
                "output_contract": {"default_deliverable_count": 8}
            })),
            Some(8)
        );
        assert_eq!(
            manifest_output_count(&serde_json::json!({
                "output_contract": {"standalone_prompt_count": 9, "default_deliverable_count": 8}
            })),
            Some(9)
        );
        assert_eq!(
            manifest_output_count(&serde_json::json!({
                "output_contract": {"standalone_prompt_count": 0, "default_deliverable_count": 60}
            })),
            Some(60)
        );
    }

    #[test]
    fn ignores_missing_or_invalid_output_counts_without_guessing() {
        for count in [
            serde_json::Value::Null,
            serde_json::json!(0),
            serde_json::json!(61),
            serde_json::json!(-1),
            serde_json::json!(8.5),
            serde_json::json!("8"),
        ] {
            for key in ["standalone_prompt_count", "default_deliverable_count"] {
                let mut manifest = serde_json::json!({"output_contract": {}});
                manifest["output_contract"][key] = count.clone();
                assert_eq!(manifest_output_count(&manifest), None, "{key}: {count}");
            }
        }
        assert_eq!(manifest_output_count(&serde_json::json!({})), None);
        assert_eq!(
            manifest_output_count(&serde_json::json!({
                "output_contract": {"default_candidates_per_shot": 8, "sample_stage_output_shots": ["01"]}
            })),
            None
        );
    }

    fn current_repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn indexes_registered_families_versions_and_runs_without_prompt_bodies() {
        let index = build_repository_index_path(&current_repository())
            .expect("current repository should be indexed");
        assert_eq!(index.status, "ready");
        assert_eq!(index.families.len(), index.repository.prompt_family_count);
        assert_eq!(
            index
                .families
                .iter()
                .map(|family| family.run_count)
                .sum::<usize>(),
            index.repository.run_count
        );
        assert!(index
            .families
            .iter()
            .all(|family| !family.versions.is_empty()));
        assert!(index
            .families
            .iter()
            .flat_map(|family| &family.versions)
            .all(|version| version.content_complete));
    }

    #[test]
    fn preserves_the_registered_branch_parent_relationship() {
        let index = build_repository_index_path(&current_repository())
            .expect("current repository should be indexed");
        let trousers = index
            .families
            .iter()
            .find(|family| family.prompt_id == "MP-ECOM-TROUSERS-001")
            .expect("trouser family should exist");
        let version = trousers
            .versions
            .iter()
            .find(|version| version.version == "4.0.0")
            .expect("4.0.0 should exist");
        assert_eq!(version.parent_version.as_deref(), Some("2.0.0"));
    }

    #[test]
    fn indexes_reviewed_guides_for_versions_with_different_attachment_protocols() {
        let index = build_repository_index_path(&current_repository()).unwrap();
        for (id, version, evidence) in [
            ("MP-ECOM-TOPFIT-001", "2.0.0", "原模特图"),
            ("MP-ECOM-MENSHOOT-001", "1.4.0", "图7＝面料"),
            ("MP-ECOM-TROUSERS-CAMPAIGN-001", "3.0.0", "仅推理端"),
            ("MP-ECOM-TOPS-001", "7.7.0", "图6及以后（可选）"),
            ("MP-ECOM-TROUSERS-STORYBOARD-001", "1.0.0", "分镜裁片"),
        ] {
            let item = index.families.iter().find(|family| family.prompt_id == id).unwrap()
                .versions.iter().find(|item| item.version == version).unwrap();
            assert_eq!(item.usage_guide_source.as_deref(), Some("management"));
            assert!(item.usage_guide.as_ref().unwrap().reference_order.contains(evidence), "{id}@{version}");
        }
    }

    #[test]
    fn rejects_registered_paths_that_escape_the_repository() {
        let root = current_repository()
            .canonicalize()
            .expect("current repository path should resolve");
        let result = resolve_registered_path(&root, "../registry.json");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("边界"));
    }

    #[test]
    fn reads_codex_iteration_summary_from_manifest() {
        let manifest = serde_json::json!({
            "iteration_record": {
                "reason": "根据本轮对话修正商品结构漂移。",
                "solved_issues": ["固定领口父子关系", "禁止配饰跨商品迁移"],
                "remaining_issues": ["等待新 Run 验证"]
            }
        });
        let summary = manifest_iteration_summary(&manifest).expect("summary should parse");
        assert_eq!(summary.reason, "根据本轮对话修正商品结构漂移。");
        assert_eq!(summary.solved_issues.len(), 2);
        assert_eq!(summary.remaining_issues, vec!["等待新 Run 验证"]);
    }
}
