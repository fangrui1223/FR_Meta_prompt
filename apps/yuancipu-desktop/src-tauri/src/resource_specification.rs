//! A reviewed, independently versioned resource standard. Prompt versions are not inputs.
use crate::{error::CommandError, repository::validate_repository_path};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Component, Path},
};

const CONFIG: &str = "config/resource-card-standard.json";

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn read_bounded(root: &Path, relative: &str, limit: u64) -> Result<Vec<u8>, String> {
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("资源规范路径必须为仓库内相对路径。".into());
    }
    let path = root
        .join(relative_path)
        .canonicalize()
        .map_err(|e| format!("资源规范文件不可用：{relative}：{e}"))?;
    if !path.starts_with(root) {
        return Err("资源规范路径超出仓库。".into());
    }
    if fs::metadata(&path).map_err(|e| e.to_string())?.len() > limit {
        return Err("资源规范文件超过大小限制。".into());
    }
    fs::read(path).map_err(|e| e.to_string())
}

fn field<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value[key]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("资源规范缺少 {key}。"))
}

pub fn load(root: &Path) -> Result<Value, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let config_bytes = read_bounded(&root, CONFIG, 64 * 1024)?;
    let config: Value =
        serde_json::from_slice(&config_bytes).map_err(|e| format!("资源规范配置无效：{e}"))?;
    let allowed = [
        "$schema",
        "schema_version",
        "standard_id",
        "revision",
        "resource_format",
        "title",
        "specification_path",
        "specification_hash",
        "schema_path",
        "schema_hash",
        "change_policy",
    ];
    if config
        .as_object()
        .is_none_or(|v| v.keys().any(|key| !allowed.contains(&key.as_str())))
        || config["schema_version"] != 1
        || config["standard_id"] != "FR-RESOURCE-CARD"
        || config["revision"].as_u64().is_none_or(|n| n == 0)
        || !matches!(config["resource_format"].as_u64(), Some(2 | 3))
        || config["change_policy"] != "explicit_user_confirmation"
    {
        return Err("资源规范配置须包含独立规范 ID、正整数修订、支持的资源格式和明确确认策略。".into());
    }
    let title = field(&config, "title")?;
    let specification_bytes =
        read_bounded(&root, field(&config, "specification_path")?, 512 * 1024)?;
    let schema_bytes = read_bounded(&root, field(&config, "schema_path")?, 512 * 1024)?;
    for (key, bytes) in [
        ("specification_hash", &specification_bytes),
        ("schema_hash", &schema_bytes),
    ] {
        if field(&config, key)? != digest(bytes) {
            return Err(format!(
                "资源规范 {key} 与已确认修订不一致；不能沿用原修订悄悄改变规则。请核对变更并确认规范修订后再更新卡片。"
            ));
        }
    }
    let specification =
        String::from_utf8(specification_bytes).map_err(|_| "资源规范必须为 UTF-8 文本。")?;
    let schema: Value =
        serde_json::from_slice(&schema_bytes).map_err(|e| format!("资源格式 Schema 无效：{e}"))?;
    if schema["properties"]["schema_version"]["const"] != config["resource_format"]
        && !schema["properties"]["schema_version"]["enum"].as_array().is_some_and(|v| v.contains(&config["resource_format"])) {
        return Err("资源格式 Schema 与已确认格式不一致。".into());
    }
    let content_hash = digest(&serde_json::to_vec(&config).map_err(|e| e.to_string())?);
    Ok(json!({
        "standard_id": config["standard_id"], "revision": config["revision"],
        "resource_format": config["resource_format"], "title": title,
        "specification_hash": config["specification_hash"], "schema_hash": config["schema_hash"],
        "content_hash": content_hash, "specification": specification, "resource_schema": schema
    }))
}

pub fn summary(rules: &Value) -> Value {
    let mut result = rules.clone();
    if let Some(value) = result.as_object_mut() {
        value.remove("specification");
        value.remove("resource_schema");
    }
    result
}

/// Stable fingerprint metadata for UI display and composition checks.
pub fn metadata(root: &Path) -> Result<Value, String> {
    Ok(summary(&load(root)?))
}

pub fn maintenance_basis(rules: &Value) -> Value {
    let mut basis = summary(rules);
    basis.as_object_mut().unwrap().remove("title");
    basis
}

pub fn require_expected(rules: &Value, expected_hash: &str) -> Result<(), String> {
    if expected_hash.is_empty() || rules["content_hash"].as_str() != Some(expected_hash) {
        return Err("资源卡维护规范已变化或未加载，请刷新规范后重新发起更新。".into());
    }
    Ok(())
}

#[tauri::command]
pub fn get_resource_card_standard(repository_path: String) -> Result<Value, CommandError> {
    let result = (|| -> Result<Value, String> {
        let root = Path::new(&repository_path);
        validate_repository_path(root).map_err(|e| e.to_string())?;
        metadata(root)
    })();
    result.map_err(|message| CommandError::new("resource_standard_invalid", message, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    struct Fixture(std::path::PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "yuancipu-resource-standard-{}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, Ordering::SeqCst)
            ));
            fs::create_dir_all(root.join("config")).unwrap();
            fs::create_dir_all(root.join("docs")).unwrap();
            let spec = b"Universal resource facts only.";
            let schema = br#"{"properties":{"schema_version":{"const":2}}}"#;
            fs::write(root.join("docs/spec.md"), spec).unwrap();
            fs::write(root.join("docs/schema.json"), schema).unwrap();
            fs::write(root.join(CONFIG), json!({"schema_version":1,"standard_id":"FR-RESOURCE-CARD","revision":1,"resource_format":2,
                "title":"Independent standard","specification_path":"docs/spec.md","specification_hash":digest(spec),
                "schema_path":"docs/schema.json","schema_hash":digest(schema),"change_policy":"explicit_user_confirmation"}).to_string()).unwrap();
            Self(root)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn independent_standard_does_not_read_prompt_registry_or_old_document() {
        let fixture = Fixture::new();
        let original = load(&fixture.0).unwrap();
        fs::write(fixture.0.join("registry.json"), "changed prompt versions").unwrap();
        fs::write(
            fixture.0.join("docs/RESOURCE_CARD_SPECIFICATION.md"),
            "Unrelated historical notes",
        )
        .unwrap();
        assert_eq!(load(&fixture.0).unwrap(), original);
        assert!(summary(&original).get("resource_schema").is_none());
        assert!(maintenance_basis(&original).get("prompt_id").is_none());
        assert!(require_expected(&original, original["content_hash"].as_str().unwrap()).is_ok());
        assert!(require_expected(&original, "").is_err());
        assert!(require_expected(&original, "sha256:old").is_err());
    }
    #[test]
    fn silent_specification_or_schema_change_is_rejected() {
        let fixture = Fixture::new();
        fs::write(fixture.0.join("docs/spec.md"), "silently changed").unwrap();
        assert!(load(&fixture.0).unwrap_err().contains("specification_hash"));
        let other = Fixture::new();
        fs::write(other.0.join("docs/schema.json"), "{}").unwrap();
        assert!(load(&other.0).unwrap_err().contains("schema_hash"));
    }
    #[test]
    fn unsafe_standard_path_and_prompt_driven_configuration_are_rejected() {
        let fixture = Fixture::new();
        let config_path = fixture.0.join(CONFIG);
        let mut config: Value = serde_json::from_slice(&fs::read(&config_path).unwrap()).unwrap();
        config["specification_path"] = json!("../outside.md");
        fs::write(&config_path, config.to_string()).unwrap();
        assert!(load(&fixture.0).unwrap_err().contains("相对路径"));
        config["prompt_id"] = json!("MP-ECOM-TOPS-001");
        fs::write(&config_path, config.to_string()).unwrap();
        assert!(load(&fixture.0).unwrap_err().contains("独立规范"));
    }
}
