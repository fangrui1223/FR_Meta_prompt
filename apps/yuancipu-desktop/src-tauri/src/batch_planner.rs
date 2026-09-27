use crate::error::CommandError;
use crate::repository::validate_repository_path;
use serde_json::Value;
use std::{path::Path, process::Command};

fn validate_selection(prompt_id: &str, version: &str, selection: Option<(&str, &str, &str)>) -> Result<(), String> {
    if !prompt_id.starts_with("MP-") || !prompt_id.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'-') {
        return Err("Invalid Prompt ID".into());
    }
    let parts: Vec<_> = version.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|part| part.is_empty() || !part.bytes().all(|c| c.is_ascii_digit())) {
        return Err("Invalid version".into());
    }
    if let Some((fit, code, language)) = selection {
        if !fit.starts_with("FIT-") || !fit.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || b"-@.".contains(&c)) {
            return Err("Invalid fit-card reference".into());
        }
        if !(1..=28).any(|n| code == format!("V{n:02}")) || !["zh-CN", "en-US"].contains(&language) {
            return Err("Invalid variation code or language".into());
        }
    }
    Ok(())
}

fn run_batch_script(root: &Path, prompt_id: &str, version: &str, selection: Option<(&str, &str, &str)>) -> Result<Value, String> {
    validate_selection(prompt_id, version, selection)?;
    let repository = validate_repository_path(root).map_err(|error| error.to_string())?;
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    let filename = if selection.is_some() { "Export-BatchMetaPrompt.ps1" } else { "Get-BatchFitCatalog.ps1" };
    let script = root.join("scripts/modular-prompt").join(filename).canonicalize().map_err(|error| error.to_string())?;
    if !script.starts_with(&root) { return Err("Compiler path escaped repository".into()); }
    // PowerShell 5.1 cannot dot-source through a verbatim \\?\ path.
    let execution_root = Path::new(&repository.path);
    let execution_script = execution_root.join("scripts/modular-prompt").join(filename);
    let mut command = Command::new("powershell.exe");
    command.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(execution_script).arg("-RepositoryRoot").arg(execution_root).arg("-PromptId").arg(prompt_id).arg("-Version").arg(version).current_dir(execution_root);
    if let Some((fit, code, language)) = selection {
        command.arg("-FitReference").arg(fit).arg("-VariationCode").arg(code).arg("-Language").arg(language);
    }
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
    let output = command.output().map_err(|error| format!("Cannot start batch compiler: {error}"))?;
    if !output.status.success() {
        return Err(format!("批次检查未通过：{}", String::from_utf8_lossy(&output.stderr).trim()));
    }
    serde_json::from_slice(&output.stdout).map_err(|error| format!("Invalid compiler response: {error}"))
}

#[tauri::command]
pub async fn list_batch_fit_cards(repository_path: String, prompt_id: String, version: String) -> Result<Value, CommandError> {
    tauri::async_runtime::spawn_blocking(move || run_batch_script(Path::new(&repository_path), &prompt_id, &version, None))
        .await.map_err(|e| CommandError::new("BATCH_WORKER", e.to_string(), true))?
        .map_err(|e| CommandError::new("BATCH_CATALOG", e, true))
}

#[tauri::command]
pub async fn export_batch_meta_prompt(repository_path: String, prompt_id: String, version: String, fit_reference: String, variation_code: String, language: String) -> Result<Value, CommandError> {
    tauri::async_runtime::spawn_blocking(move || run_batch_script(Path::new(&repository_path), &prompt_id, &version, Some((&fit_reference, &variation_code, &language))))
        .await.map_err(|e| CommandError::new("BATCH_WORKER", e.to_string(), true))?
        .map_err(|e| CommandError::new("BATCH_EXPORT", e, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_untrusted_arguments_before_running_a_process() {
        for code in ["V00", "V29", "v01", "V01;echo"] { assert!(validate_selection("MP-ECOM-TOPS-001", "8.0.0", Some(("FIT-TOPS-BASE-001@1.0.0", code, "en-US"))).is_err()); }
        assert!(validate_selection("../MP", "8.0.0", None).is_err());
        assert!(validate_selection("MP-ECOM-TOPS-001", "../8", None).is_err());
        assert!(validate_selection("MP-ECOM-TOPS-001", "8.0.0", Some(("FIT-X;whoami", "V01", "en-US"))).is_err());
    }
    #[cfg(windows)]
    #[test]
    fn real_catalog_and_export_use_the_same_validated_compiler() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let catalog = run_batch_script(&root, "MP-ECOM-TOPS-001", "8.0.0", None).unwrap();
        assert!(catalog["cards"][0]["title"].as_str().unwrap_or_else(|| panic!("Unexpected catalog: {catalog}")).contains("非宽松"));
        assert_eq!(catalog["variationCodes"].as_array().unwrap().len(), 28);
        let batch = run_batch_script(&root, "MP-ECOM-TOPS-001", "8.0.0", Some(("FIT-TOPS-BASE-001@1.0.0", "V28", "zh-CN"))).unwrap();
        assert!(batch["text"].as_str().unwrap().contains("BATCH_VARIATION_CODE: V28"));
        assert!(Path::new(batch["path"].as_str().unwrap()).is_file());
    }
    #[test]
    fn canonical_source_is_readable_and_fulltext_edit_is_blocked() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let path = root.to_string_lossy().to_string();
        let summary = crate::modular::read_modular_package_summary(path.clone(), "MP-ECOM-TOPS-001".into(), "8.0.0".into()).unwrap();
        let summary = serde_json::to_value(summary).unwrap();
        assert_eq!(summary["modularState"], "canonical");
        assert_eq!(summary["modules"].as_array().unwrap().len(), 11);
        let error = crate::draft_editor::read_prompt_draft(path, "MP-ECOM-TOPS-001".into(), "8.0.0".into(), "zh-CN".into()).unwrap_err();
        assert!(error.message.contains("模块源码"));
    }
}
