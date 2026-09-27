use crate::error::CommandError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

const EXPECTED_REPOSITORY_ID: &str = "FR-META-PROMPT";
const SELECTION_FILE: &str = "repository-selection.json";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositorySummary {
    pub path: String,
    pub name: String,
    pub repository_id: String,
    pub schema_version: u64,
    pub updated_at: Option<String>,
    pub prompt_family_count: usize,
    pub case_count: usize,
    pub run_count: usize,
    pub comparison_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositorySelectionState {
    pub status: &'static str,
    pub repository: Option<RepositorySummary>,
    pub path: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RegistryIndex {
    schema_version: u64,
    repository_id: String,
    updated_at: Option<String>,
    #[serde(default)]
    prompt_families: Vec<Value>,
    #[serde(default)]
    evaluation_cases: Vec<Value>,
    #[serde(default)]
    evaluation_runs: Vec<Value>,
    #[serde(default)]
    comparisons: Vec<Value>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct StoredRepositorySelection {
    schema_version: u64,
    repository_path: String,
    selected_at_epoch_ms: u128,
}

#[tauri::command]
pub fn validate_repository(path: String) -> Result<RepositorySummary, CommandError> {
    validate_repository_path(Path::new(&path))
        .map_err(|message| CommandError::new("repository_invalid", message, true))
}

#[tauri::command]
pub fn save_repository_selection(
    app: AppHandle,
    path: String,
) -> Result<RepositorySelectionState, CommandError> {
    let repository = validate_repository_path(Path::new(&path))
        .map_err(|message| CommandError::new("repository_invalid", message, true))?;
    let selection = StoredRepositorySelection {
        schema_version: 1,
        repository_path: repository.path.clone(),
        selected_at_epoch_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| {
                CommandError::new(
                    "local_state_write_failed",
                    format!("无法记录选择时间：{error}"),
                    true,
                )
            })?
            .as_millis(),
    };
    write_selection(&app, &selection)
        .map_err(|message| CommandError::new("local_state_write_failed", message, true))?;

    Ok(RepositorySelectionState {
        status: "ready",
        repository: Some(repository),
        path: None,
        error: None,
    })
}

#[tauri::command]
pub fn load_repository_selection(app: AppHandle) -> RepositorySelectionState {
    let selection_path = match selection_path(&app) {
        Ok(path) => path,
        Err(error) => return unavailable_state(None, error),
    };

    let stored = match read_selection(&selection_path) {
        Ok(Some(stored)) => stored,
        Ok(None) => {
            return RepositorySelectionState {
                status: "missing",
                repository: None,
                path: None,
                error: None,
            };
        }
        Err(error) => return unavailable_state(None, error),
    };

    if stored.schema_version != 1 {
        return unavailable_state(
            Some(stored.repository_path),
            "上次仓库记录版本不受支持，请重新选择仓库。".into(),
        );
    }

    match validate_repository_path(Path::new(&stored.repository_path)) {
        Ok(repository) => RepositorySelectionState {
            status: "ready",
            repository: Some(repository),
            path: None,
            error: None,
        },
        Err(error) => unavailable_state(Some(stored.repository_path), error),
    }
}

fn unavailable_state(path: Option<String>, error: String) -> RepositorySelectionState {
    RepositorySelectionState {
        status: "unavailable",
        repository: None,
        path,
        error: Some(error),
    }
}

pub(crate) fn validate_repository_path(path: &Path) -> Result<RepositorySummary, String> {
    let root = path
        .canonicalize()
        .map_err(|_| "所选路径不存在或当前用户无权访问。".to_string())?;

    if !root.is_dir() {
        return Err("请选择 FR_Meta_prompt 仓库文件夹，而不是单个文件。".into());
    }

    for required in [
        "registry.json",
        "AGENTS.md",
        "prompts",
        "evaluations",
        "scripts/Test-PromptRepository.ps1",
    ] {
        if !root.join(required).exists() {
            return Err(format!(
                "不是可识别的 FR_Meta_prompt 仓库：缺少 {required}。"
            ));
        }
    }

    let registry_path = root.join("registry.json");
    let registry_contents = fs::read_to_string(&registry_path)
        .map_err(|error| format!("无法读取 registry.json：{error}"))?;
    let registry: RegistryIndex = serde_json::from_str(&registry_contents)
        .map_err(|error| format!("registry.json 无法解析：{error}"))?;

    if registry.repository_id != EXPECTED_REPOSITORY_ID {
        return Err(format!(
            "仓库身份不匹配：需要 {EXPECTED_REPOSITORY_ID}，实际为 {}。",
            registry.repository_id
        ));
    }

    if registry.schema_version != 1 {
        return Err(format!(
            "当前应用暂不支持 registry.json schema_version {}。",
            registry.schema_version
        ));
    }

    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("FR_Meta_prompt")
        .to_string();

    Ok(RepositorySummary {
        path: display_path(&root),
        name,
        repository_id: registry.repository_id,
        schema_version: registry.schema_version,
        updated_at: registry.updated_at,
        prompt_family_count: registry.prompt_families.len(),
        case_count: registry.evaluation_cases.len(),
        run_count: registry.evaluation_runs.len(),
        comparison_count: registry.comparisons.len(),
    })
}

fn display_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
    }
}

fn selection_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|directory| directory.join(SELECTION_FILE))
        .map_err(|error| format!("无法定位应用配置目录：{error}"))
}

fn write_selection(app: &AppHandle, selection: &StoredRepositorySelection) -> Result<(), String> {
    let target = selection_path(app)?;
    write_selection_to_path(&target, selection)
}

fn read_selection(path: &Path) -> Result<Option<StoredRepositorySelection>, String> {
    if !path.exists() {
        return Ok(None);
    }

    let contents =
        fs::read_to_string(path).map_err(|error| format!("无法读取上次仓库记录：{error}"))?;
    serde_json::from_str::<StoredRepositorySelection>(&contents)
        .map(Some)
        .map_err(|error| format!("上次仓库记录已损坏：{error}"))
}

fn write_selection_to_path(
    target: &Path,
    selection: &StoredRepositorySelection,
) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "应用配置路径无效。".to_string())?;
    fs::create_dir_all(parent).map_err(|error| format!("无法创建应用配置目录：{error}"))?;

    let temporary = target.with_extension("json.tmp");
    let backup = target.with_extension("json.bak");
    let payload = serde_json::to_vec_pretty(selection)
        .map_err(|error| format!("无法生成仓库记录：{error}"))?;
    fs::write(&temporary, payload).map_err(|error| format!("无法写入仓库记录临时文件：{error}"))?;

    if target.exists() {
        if backup.exists() {
            fs::remove_file(&backup)
                .map_err(|error| format!("无法清理旧的仓库记录备份：{error}"))?;
        }
        fs::rename(&target, &backup).map_err(|error| format!("无法备份当前仓库记录：{error}"))?;
    }

    if let Err(error) = fs::rename(&temporary, &target) {
        if backup.exists() {
            let _ = fs::rename(&backup, &target);
        }
        return Err(format!("无法更新仓库记录：{error}"));
    }

    if backup.exists() {
        fs::remove_file(&backup)
            .map_err(|error| format!("仓库记录已更新，但无法清理备份：{error}"))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_the_current_fr_meta_prompt_repository() {
        let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let summary =
            validate_repository_path(&repository).expect("current repository should validate");
        assert_eq!(summary.repository_id, EXPECTED_REPOSITORY_ID);
        assert!(summary.prompt_family_count > 0);
    }

    #[test]
    fn rejects_a_directory_without_repository_contracts() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("yuancipu-invalid-{}-{unique}", std::process::id()));
        fs::create_dir_all(&directory).expect("test directory should be created");
        let result = validate_repository_path(&directory);
        fs::remove_dir(&directory).expect("test directory should be removed");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("registry.json"));
    }

    #[test]
    fn atomically_round_trips_the_last_repository_selection() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "yuancipu-selection-{}-{unique}",
            std::process::id()
        ));
        let target = directory.join(SELECTION_FILE);
        let selection = StoredRepositorySelection {
            schema_version: 1,
            repository_path: r"D:\FR_AI\FR_Meta_prompt".into(),
            selected_at_epoch_ms: 42,
        };

        write_selection_to_path(&target, &selection).expect("selection should be written");
        let restored = read_selection(&target)
            .expect("selection should be readable")
            .expect("selection should exist");

        assert_eq!(restored.schema_version, 1);
        assert_eq!(restored.repository_path, selection.repository_path);
        assert_eq!(restored.selected_at_epoch_ms, 42);
        assert!(!target.with_extension("json.tmp").exists());
        assert!(!target.with_extension("json.bak").exists());
        fs::remove_dir_all(&directory).expect("test directory should be removed");
    }
}
