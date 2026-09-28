use crate::{error::CommandError, repository::validate_repository_path};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};
use tauri::{AppHandle, Manager};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const UI_STATE_SCHEMA: &str = "../../../schemas/yuancipu/local-ui-state.schema.json";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LocalUiState {
    #[serde(rename = "$schema")]
    pub schema: String,
    pub schema_version: u64,
    pub repository_id: String,
    pub updated_at: String,
    pub navigation: NavigationState,
    pub preferences: PreferenceState,
    pub tree_layouts: BTreeMap<String, TreeLayout>,
    pub intake_defaults: IntakeDefaults,
    pub draft_sessions: BTreeMap<String, DraftSession>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct NavigationState {
    pub last_family: Option<String>,
    pub last_version: Option<String>,
    pub last_view: String,
    pub last_run: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PreferenceState {
    pub theme: String,
    pub prompt_language: String,
    pub copy_action: String,
    pub tree_mode: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TreeLayout {
    pub scale: f64,
    pub offset: Point,
    pub node_positions: BTreeMap<String, Point>,
    pub collapsed_versions: Vec<String>,
    #[serde(default)]
    pub node_appearances: BTreeMap<String, NodeAppearance>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct NodeAppearance {
    pub color: String,
    pub shape: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct IntakeDefaults {
    pub reasoning_model: String,
    pub image_platform: String,
    pub image_model: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DraftSession {
    pub target_reference: String,
    pub content_type: String,
    pub last_saved_at: String,
    pub recovery_directory: String,
    pub external_conflict: bool,
}

#[tauri::command]
pub fn load_local_ui_state(
    app: AppHandle,
    repository_path: String,
) -> Result<LocalUiState, CommandError> {
    let repository = validate_repository_path(Path::new(&repository_path))
        .map_err(|message| CommandError::new("repository_invalid", message, true))?;
    let target = state_path(&app, &repository.path)?;
    if !target.exists() {
        return Ok(default_state(&repository.repository_id));
    }
    let contents = fs::read_to_string(&target)
        .map_err(|error| state_error(format!("无法读取本机界面状态：{error}")))?;
    let mut state: LocalUiState = serde_json::from_str(&contents)
        .map_err(|error| state_error(format!("本机界面状态无法解析：{error}")))?;
    normalize_loaded_state(&mut state);
    validate_state(&state, &repository.repository_id).map_err(state_error)?;
    Ok(state)
}

#[tauri::command]
pub fn save_local_ui_state(
    app: AppHandle,
    repository_path: String,
    mut state: LocalUiState,
) -> Result<LocalUiState, CommandError> {
    let repository = validate_repository_path(Path::new(&repository_path))
        .map_err(|message| CommandError::new("repository_invalid", message, true))?;
    prepare_state_for_save(&mut state, &repository.repository_id).map_err(state_error)?;
    let target = state_path(&app, &repository.path)?;
    write_state_to_path(&target, &state).map_err(state_error)?;
    Ok(state)
}

fn prepare_state_for_save(state: &mut LocalUiState, repository_id: &str) -> Result<(), String> {
    normalize_copy_action(&mut state.preferences);
    validate_state(state, repository_id)?;
    state.schema = UI_STATE_SCHEMA.into();
    state.updated_at = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|error| format!("无法生成状态更新时间：{error}"))?;
    Ok(())
}

fn default_state(repository_id: &str) -> LocalUiState {
    LocalUiState {
        schema: UI_STATE_SCHEMA.into(),
        schema_version: 1,
        repository_id: repository_id.into(),
        updated_at: OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .unwrap_or_else(|_| "1970-01-01T00:00:00Z".into()),
        navigation: NavigationState {
            last_family: None,
            last_version: None,
            last_view: "experiments".into(),
            last_run: None,
        },
        preferences: PreferenceState {
            theme: "system".into(),
            prompt_language: "zh-CN".into(),
            copy_action: "prompt-zh-CN".into(),
            tree_mode: "focus".into(),
        },
        tree_layouts: BTreeMap::new(),
        intake_defaults: IntakeDefaults {
            reasoning_model: "gpt5.6".into(),
            image_platform: "runninghub.cn".into(),
            image_model: "gpt image 2".into(),
        },
        draft_sessions: BTreeMap::new(),
    }
}

fn validate_state(state: &LocalUiState, expected_repository_id: &str) -> Result<(), String> {
    if state.schema_version != 1 {
        return Err("本机界面状态 schema_version 必须为 1。".into());
    }
    if state.repository_id != expected_repository_id {
        return Err("本机界面状态属于另一个仓库。".into());
    }
    OffsetDateTime::parse(&state.updated_at, &Rfc3339)
        .map_err(|_| "本机界面状态 updated_at 不是有效的 RFC 3339 时间。".to_string())?;
    if !matches!(
        state.navigation.last_view.as_str(),
        "experiments"
            | "families"
            | "tree"
            | "resources"
            | "compare"
            | "intake"
            | "drafts"
            | "diagnostics"
    ) {
        return Err("last_view 不受支持。".into());
    }
    if state
        .navigation
        .last_family
        .as_deref()
        .is_some_and(|value| !valid_prompt_id(value))
    {
        return Err("last_family 不是有效的 Prompt 家族 ID。".into());
    }
    if state
        .navigation
        .last_version
        .as_deref()
        .is_some_and(|value| !valid_semver(value))
    {
        return Err("last_version 不是有效的语义化版本。".into());
    }
    if state
        .navigation
        .last_run
        .as_deref()
        .is_some_and(|value| !valid_run_id(value))
    {
        return Err("last_run 不是有效的 Run ID。".into());
    }
    if !matches!(
        state.preferences.theme.as_str(),
        "system" | "light" | "dark"
    ) {
        return Err("theme 不受支持。".into());
    }
    if !matches!(
        state.preferences.prompt_language.as_str(),
        "zh-CN" | "en-US"
    ) {
        return Err("prompt_language 不受支持。".into());
    }
    if !matches!(
        state.preferences.copy_action.as_str(),
        "prompt-zh-CN" | "prompt-en-US" | "skill-master" | "exact-reference"
    ) {
        return Err("copy_action 不受支持。".into());
    }
    if !matches!(state.preferences.tree_mode.as_str(), "focus" | "full") {
        return Err("tree_mode 不受支持。".into());
    }
    for (family, layout) in &state.tree_layouts {
        if !valid_prompt_id(family) {
            return Err(format!("树布局家族 ID 无效：{family}。"));
        }
        if !layout.scale.is_finite() || !(0.1..=4.0).contains(&layout.scale) {
            return Err(format!("{family} 的树缩放必须在 0.1—4 之间。"));
        }
        if !finite_point(&layout.offset)
            || layout
                .node_positions
                .values()
                .any(|point| !finite_point(point))
        {
            return Err(format!("{family} 的树坐标必须是有限数字。"));
        }
        if layout
            .node_positions
            .keys()
            .any(|value| !valid_semver(value))
            || layout
                .collapsed_versions
                .iter()
                .any(|value| !valid_semver(value))
        {
            return Err(format!("{family} 的树布局包含无效版本号。"));
        }
        if layout
            .collapsed_versions
            .iter()
            .collect::<BTreeSet<_>>()
            .len()
            != layout.collapsed_versions.len()
        {
            return Err(format!("{family} 的折叠版本不能重复。"));
        }
        for (version, appearance) in &layout.node_appearances {
            if !valid_semver(version) {
                return Err(format!("{family} 的节点外观包含无效版本号：{version}。"));
            }
            if !valid_hex_color(&appearance.color) {
                return Err(format!("{family}@{version} 的节点颜色必须是 #RRGGBB。"));
            }
            if !matches!(
                appearance.shape.as_str(),
                "rounded" | "pill" | "square" | "leaf"
            ) {
                return Err(format!("{family}@{version} 的节点形状不受支持。"));
            }
        }
    }
    for (key, draft) in &state.draft_sessions {
        if key.is_empty()
            || key.len() > 100
            || !key
                .chars()
                .all(|value| value.is_ascii_alphanumeric() || ".-_".contains(value))
        {
            return Err("草稿恢复键只允许字母、数字、点、连字符和下划线。".into());
        }
        if !matches!(draft.content_type.as_str(), "prompt" | "skill") {
            return Err(format!("草稿 {key} 的 content_type 无效。"));
        }
        if draft.target_reference.is_empty() || draft.target_reference.chars().count() > 300 {
            return Err(format!("草稿 {key} 的 target_reference 长度无效。"));
        }
        if !safe_local_relative_path(&draft.recovery_directory) {
            return Err(format!("草稿 {key} 的恢复目录越界。"));
        }
        OffsetDateTime::parse(&draft.last_saved_at, &Rfc3339)
            .map_err(|_| format!("草稿 {key} 的 last_saved_at 无效。"))?;
    }
    for value in [
        &state.intake_defaults.reasoning_model,
        &state.intake_defaults.image_platform,
        &state.intake_defaults.image_model,
    ] {
        if value.chars().count() > 200 {
            return Err("收件默认值不能超过 200 个字符。".into());
        }
    }
    Ok(())
}

fn normalize_loaded_state(state: &mut LocalUiState) {
    normalize_copy_action(&mut state.preferences);
    state.navigation.last_view = match state.navigation.last_view.as_str() {
        "experiments" | "families" | "tree" | "resources" | "compare" | "intake" | "drafts"
        | "diagnostics" => state.navigation.last_view.clone(),
        "detail" => "tree".into(),
        _ => "families".into(),
    };
}

fn normalize_copy_action(preferences: &mut PreferenceState) {
    // Older language selectors sent dot-separated values. Migrate only these
    // known aliases; invalid values must still fail the normal state validator.
    let canonical = match preferences.copy_action.as_str() {
        "prompt.zh-CN" => Some("prompt-zh-CN"),
        "prompt.en-US" => Some("prompt-en-US"),
        _ => None,
    };
    if let Some(canonical) = canonical {
        preferences.copy_action = canonical.into();
    }
}

fn state_path(app: &AppHandle, repository_path: &str) -> Result<PathBuf, CommandError> {
    let key = format!("{:x}", Sha256::digest(repository_path.as_bytes()));
    app.path()
        .app_config_dir()
        .map(|directory| directory.join("ui-state").join(format!("{key}.json")))
        .map_err(|error| state_error(format!("无法定位本机界面状态目录：{error}")))
}

fn write_state_to_path(target: &Path, state: &LocalUiState) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "本机界面状态路径无效。".to_string())?;
    fs::create_dir_all(parent).map_err(|error| format!("无法创建本机界面状态目录：{error}"))?;
    let temporary = target.with_extension("json.tmp");
    let payload = serde_json::to_vec_pretty(state)
        .map_err(|error| format!("无法生成本机界面状态：{error}"))?;
    fs::write(&temporary, payload)
        .map_err(|error| format!("无法写入本机界面状态临时文件：{error}"))?;
    let backup = target.with_extension("json.bak");
    if target.exists() {
        if backup.exists() {
            fs::remove_file(&backup).map_err(|error| format!("无法清理旧状态备份：{error}"))?;
        }
        fs::rename(target, &backup).map_err(|error| format!("无法备份本机界面状态：{error}"))?;
    }
    if let Err(error) = fs::rename(&temporary, target) {
        if backup.exists() {
            let _ = fs::rename(&backup, target);
        }
        return Err(format!("无法保存本机界面状态：{error}"));
    }
    if backup.exists() {
        fs::remove_file(&backup).map_err(|error| format!("状态已保存，但无法清理备份：{error}"))?;
    }
    Ok(())
}

fn valid_prompt_id(value: &str) -> bool {
    let segments: Vec<_> = value.split('-').collect();
    segments.len() >= 4
        && segments.first() == Some(&"MP")
        && segments
            .last()
            .is_some_and(|part| part.len() == 3 && part.chars().all(|c| c.is_ascii_digit()))
        && segments[1..segments.len() - 1].iter().all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
}

fn finite_point(point: &Point) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

fn valid_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..]
            .chars()
            .all(|character| character.is_ascii_hexdigit())
}

fn valid_semver(value: &str) -> bool {
    let core = value.split_once('-').map_or(value, |(core, _)| core);
    let parts: Vec<_> = core.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.chars().all(|character| character.is_ascii_digit())
                && (part == &"0" || !part.starts_with('0'))
        })
}

fn valid_run_id(value: &str) -> bool {
    let parts: Vec<_> = value.split('-').collect();
    parts.len() == 3
        && parts[0] == "RUN"
        && parts[1].len() == 8
        && parts[1].chars().all(|character| character.is_ascii_digit())
        && parts[2].len() == 3
        && parts[2].chars().all(|character| character.is_ascii_digit())
}

fn safe_local_relative_path(value: &str) -> bool {
    let path = Path::new(value);
    !value.is_empty()
        && !path.is_absolute()
        && !path
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::Prefix(_)))
}

fn state_error(message: impl Into<String>) -> CommandError {
    CommandError::new("local_ui_state_failed", message, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn default_state_matches_the_v1_contract() {
        let state = default_state("FR-META-PROMPT");
        validate_state(&state, "FR-META-PROMPT").expect("default state should validate");
        assert_eq!(state.preferences.prompt_language, "zh-CN");
        assert_eq!(state.preferences.theme, "system");
        assert_eq!(state.intake_defaults.reasoning_model, "gpt5.6");
        assert_eq!(state.intake_defaults.image_platform, "runninghub.cn");
        assert_eq!(state.intake_defaults.image_model, "gpt image 2");
    }

    #[test]
    fn normalizes_legacy_and_unknown_views_without_breaking_repository_loading() {
        let mut legacy = default_state("FR-META-PROMPT");
        legacy.navigation.last_view = "detail".into();
        normalize_loaded_state(&mut legacy);
        assert_eq!(legacy.navigation.last_view, "tree");
        validate_state(&legacy, "FR-META-PROMPT").expect("legacy detail should migrate");

        let mut unknown = default_state("FR-META-PROMPT");
        unknown.navigation.last_view = "future-view".into();
        normalize_loaded_state(&mut unknown);
        assert_eq!(unknown.navigation.last_view, "families");
        validate_state(&unknown, "FR-META-PROMPT").expect("unknown view should fall back");

        let mut resources = default_state("FR-META-PROMPT");
        resources.navigation.last_view = "resources".into();
        normalize_loaded_state(&mut resources);
        validate_state(&resources, "FR-META-PROMPT").expect("resources should be supported");
    }

    #[test]
    fn loads_legacy_copy_actions_without_resetting_other_ui_state() {
        for (legacy, canonical) in [
            ("prompt.zh-CN", "prompt-zh-CN"),
            ("prompt.en-US", "prompt-en-US"),
        ] {
            let mut state: LocalUiState = serde_json::from_str(include_str!(
                "../../../../schemas/yuancipu/examples/local-ui-state.example.json"
            ))
            .expect("the saved-state example should parse");
            state.preferences.copy_action = legacy.into();
            let mut expected = serde_json::to_value(&state).unwrap();
            expected["preferences"]["copy_action"] = canonical.into();
            // Exercise the same typed decode and migration as loading a file.
            let serialized = serde_json::to_string(&state).unwrap();
            let mut loaded: LocalUiState = serde_json::from_str(&serialized).unwrap();
            normalize_loaded_state(&mut loaded);
            validate_state(&loaded, &state.repository_id).expect("legacy aliases should load");
            assert_eq!(serde_json::to_value(&loaded).unwrap(), expected);
        }
    }

    #[test]
    fn save_normalizes_known_copy_actions_but_still_rejects_unknown_values() {
        for (incoming, canonical) in [
            ("prompt.zh-CN", "prompt-zh-CN"),
            ("prompt.en-US", "prompt-en-US"),
            ("prompt-zh-CN", "prompt-zh-CN"),
            ("prompt-en-US", "prompt-en-US"),
            ("skill-master", "skill-master"),
            ("exact-reference", "exact-reference"),
        ] {
            let mut state = default_state("FR-META-PROMPT");
            state.preferences.copy_action = incoming.into();
            prepare_state_for_save(&mut state, "FR-META-PROMPT")
                .expect("supported values should save with the canonical spelling");
            assert_eq!(state.preferences.copy_action, canonical);
        }
        let mut invalid = default_state("FR-META-PROMPT");
        invalid.preferences.copy_action = "prompt.fr-FR".into();
        normalize_loaded_state(&mut invalid);
        assert!(
            validate_state(&invalid, "FR-META-PROMPT")
                .unwrap_err()
                .contains("copy_action")
        );
        assert!(
            prepare_state_for_save(&mut invalid, "FR-META-PROMPT")
                .unwrap_err()
                .contains("copy_action")
        );
    }

    #[test]
    fn rejects_non_finite_or_out_of_range_tree_layouts() {
        let mut state = default_state("FR-META-PROMPT");
        state.tree_layouts.insert(
            "MP-EXAMPLE-DEMO-001".into(),
            TreeLayout {
                scale: 8.0,
                offset: Point { x: 0.0, y: 0.0 },
                node_positions: BTreeMap::new(),
                collapsed_versions: Vec::new(),
                node_appearances: BTreeMap::new(),
            },
        );
        assert!(validate_state(&state, "FR-META-PROMPT").is_err());
    }

    #[test]
    fn accepts_and_validates_tree_node_appearances() {
        let mut state = default_state("FR-META-PROMPT");
        let mut appearances = BTreeMap::new();
        appearances.insert(
            "2.0.0".into(),
            NodeAppearance {
                color: "#159A80".into(),
                shape: "leaf".into(),
            },
        );
        state.tree_layouts.insert(
            "MP-EXAMPLE-DEMO-001".into(),
            TreeLayout {
                scale: 0.8,
                offset: Point { x: 0.0, y: 0.0 },
                node_positions: BTreeMap::new(),
                collapsed_versions: Vec::new(),
                node_appearances: appearances,
            },
        );
        validate_state(&state, "FR-META-PROMPT").expect("valid node appearance should pass");
        state
            .tree_layouts
            .get_mut("MP-EXAMPLE-DEMO-001")
            .unwrap()
            .node_appearances
            .get_mut("2.0.0")
            .unwrap()
            .color = "red".into();
        assert!(validate_state(&state, "FR-META-PROMPT").is_err());
    }

    #[test]
    fn atomically_round_trips_typed_ui_state() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("yuancipu-ui-state-{}-{unique}", std::process::id()));
        let target = directory.join("state.json");
        let mut state = default_state("FR-META-PROMPT");
        state.intake_defaults.reasoning_model = "gpt5.6-fashion-test".into();
        state.intake_defaults.image_platform = "local-platform".into();
        state.intake_defaults.image_model = "image-model-v2".into();
        state.preferences.prompt_language = "en-US".into();
        state.preferences.copy_action = "prompt.en-US".into();
        prepare_state_for_save(&mut state, "FR-META-PROMPT")
            .expect("an older frontend payload should be normalized before writing");
        write_state_to_path(&target, &state).expect("state should be written");
        let restored: LocalUiState =
            serde_json::from_str(&fs::read_to_string(&target).expect("state should be readable"))
                .expect("state should parse");
        validate_state(&restored, "FR-META-PROMPT").expect("restored state should validate");
        assert_eq!(
            restored.intake_defaults.reasoning_model,
            "gpt5.6-fashion-test"
        );
        assert_eq!(restored.intake_defaults.image_platform, "local-platform");
        assert_eq!(restored.intake_defaults.image_model, "image-model-v2");
        assert_eq!(restored.preferences.prompt_language, "en-US");
        assert_eq!(restored.preferences.copy_action, "prompt-en-US");
        assert!(!target.with_extension("json.tmp").exists());
        assert!(!target.with_extension("json.bak").exists());
        fs::remove_dir_all(&directory).expect("test directory should be removed");
    }
}
