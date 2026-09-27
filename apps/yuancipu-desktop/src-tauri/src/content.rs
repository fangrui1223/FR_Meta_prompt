use crate::{
    error::CommandError, indexer::resolve_registered_path, repository::validate_repository_path,
};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Component, Path},
};

const MAX_CONTENT_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionContent {
    pub stable_reference: String,
    pub content_type: String,
    pub selector: String,
    pub body: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillPackageIndex {
    pub stable_reference: String,
    pub files: Vec<SkillPackageFile>,
    pub execution_blocked: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillPackageFile {
    pub path: String,
    pub role: String,
    pub bytes: u64,
    pub sha256: String,
}

#[tauri::command]
pub fn read_version_content(
    repository_path: String,
    prompt_id: String,
    version: String,
    selector: String,
) -> Result<VersionContent, CommandError> {
    read_version_content_path(Path::new(&repository_path), &prompt_id, &version, &selector)
        .map_err(|message| CommandError::new("version_content_read_failed", message, true))
}

#[tauri::command]
pub fn read_skill_package_index(
    repository_path: String,
    prompt_id: String,
    version: String,
) -> Result<SkillPackageIndex, CommandError> {
    read_skill_package_index_path(Path::new(&repository_path), &prompt_id, &version)
        .map_err(|message| CommandError::new("skill_package_index_failed", message, true))
}

fn read_version_content_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
    selector: &str,
) -> Result<VersionContent, String> {
    validate_identifier(prompt_id, version)?;
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry: Value = serde_json::from_str(
        &fs::read_to_string(root.join("registry.json"))
            .map_err(|error| format!("无法读取 registry.json：{error}"))?,
    )
    .map_err(|error| format!("registry.json 无法解析：{error}"))?;
    let families = registry
        .get("prompt_families")
        .and_then(Value::as_array)
        .ok_or("registry.json 缺少 prompt_families。")?;
    let family = families
        .iter()
        .find(|item| item.get("prompt_id").and_then(Value::as_str) == Some(prompt_id))
        .ok_or_else(|| format!("未登记 Prompt 家族：{prompt_id}"))?;
    let registered = family
        .get("versions")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("version").and_then(Value::as_str) == Some(version))
        })
        .ok_or_else(|| format!("未登记版本：{prompt_id}@{version}"))?;
    let manifest_relative = registered
        .get("manifest")
        .and_then(Value::as_str)
        .ok_or("版本记录缺少 manifest。")?;
    let manifest_path = resolve_registered_path(&root, manifest_relative)?;
    let manifest: Value = serde_json::from_str(
        &fs::read_to_string(&manifest_path)
            .map_err(|error| format!("无法读取 Manifest：{error}"))?,
    )
    .map_err(|error| format!("Manifest 无法解析：{error}"))?;
    if manifest.get("prompt_id").and_then(Value::as_str) != Some(prompt_id)
        || manifest.get("version").and_then(Value::as_str) != Some(version)
    {
        return Err("Manifest 身份与请求版本不一致。".into());
    }

    let content_type = manifest
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("prompt");
    let (relative, reference_selector) = match (content_type, selector) {
        ("prompt", "zh-CN" | "en-US") => (
            manifest
                .get("files")
                .and_then(|files| files.get(selector))
                .and_then(Value::as_str),
            selector,
        ),
        ("skill", "skill") => (
            manifest
                .pointer("/authority/entrypoint")
                .or_else(|| manifest.pointer("/package/entrypoint"))
                .and_then(Value::as_str),
            "skill",
        ),
        ("skill", "skill-review-zh-CN") => (
            manifest
                .pointer("/authority/review_file")
                .or_else(|| manifest.pointer("/package/review_file"))
                .and_then(Value::as_str),
            "skill-review-zh-CN",
        ),
        ("skill", "zh-CN" | "en-US") => (
            manifest
                .pointer(&format!("/package/source_prompt_files/{selector}"))
                .and_then(Value::as_str),
            selector,
        ),
        _ => return Err(format!("内容类型 {content_type} 不支持选择器 {selector}。")),
    };
    let relative = relative.ok_or_else(|| format!("Manifest 未登记 {selector} 内容文件。"))?;
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|part| matches!(part, Component::ParentDir | Component::Prefix(_)))
    {
        return Err("内容路径越出版本目录。".into());
    }
    let version_root = manifest_path.parent().ok_or("Manifest 缺少版本目录。")?;
    let content_path = version_root
        .join(relative_path)
        .canonicalize()
        .map_err(|_| "内容文件不存在或无法访问。".to_string())?;
    if !content_path.starts_with(version_root) || !content_path.is_file() {
        return Err("内容文件越出版本目录或不是普通文件。".into());
    }
    let metadata =
        fs::metadata(&content_path).map_err(|error| format!("无法检查内容文件：{error}"))?;
    if metadata.len() > MAX_CONTENT_BYTES {
        return Err("内容文件超过 10 MB 安全上限。".into());
    }
    let body = fs::read_to_string(&content_path)
        .map_err(|error| format!("内容文件不是有效 UTF-8 文本：{error}"))?;
    Ok(VersionContent {
        stable_reference: format!("{prompt_id}@{version}#{reference_selector}"),
        content_type: content_type.into(),
        selector: selector.into(),
        body,
    })
}

fn read_skill_package_index_path(
    repository_path: &Path,
    prompt_id: &str,
    version: &str,
) -> Result<SkillPackageIndex, String> {
    validate_identifier(prompt_id, version)?;
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let registry: Value = serde_json::from_str(
        &fs::read_to_string(root.join("registry.json"))
            .map_err(|error| format!("无法读取 registry.json：{error}"))?,
    )
    .map_err(|error| format!("registry.json 无法解析：{error}"))?;
    let family = registry
        .get("prompt_families")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("prompt_id").and_then(Value::as_str) == Some(prompt_id))
        })
        .ok_or_else(|| format!("未登记 Prompt 家族：{prompt_id}"))?;
    let registered = family
        .get("versions")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("version").and_then(Value::as_str) == Some(version))
        })
        .ok_or_else(|| format!("未登记版本：{prompt_id}@{version}"))?;
    let manifest_path = resolve_registered_path(
        &root,
        registered
            .get("manifest")
            .and_then(Value::as_str)
            .ok_or("版本记录缺少 manifest。")?,
    )?;
    let manifest: Value = serde_json::from_str(
        &fs::read_to_string(&manifest_path)
            .map_err(|error| format!("无法读取 Manifest：{error}"))?,
    )
    .map_err(|error| format!("Manifest 无法解析：{error}"))?;
    if manifest.get("content_type").and_then(Value::as_str) != Some("skill") {
        return Err("该版本不是 Skill 文件包。".into());
    }
    if manifest.get("prompt_id").and_then(Value::as_str) != Some(prompt_id)
        || manifest.get("version").and_then(Value::as_str) != Some(version)
    {
        return Err("Manifest 身份与请求版本不一致。".into());
    }
    let version_root = manifest_path.parent().ok_or("Manifest 缺少版本目录。")?;
    let mut files = Vec::new();
    collect_skill_files(version_root, version_root, 0, &mut files)?;
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(SkillPackageIndex {
        stable_reference: format!("{prompt_id}@{version}#skill"),
        files,
        execution_blocked: true,
    })
}

fn collect_skill_files(
    root: &Path,
    directory: &Path,
    depth: usize,
    files: &mut Vec<SkillPackageFile>,
) -> Result<(), String> {
    if depth > 8 {
        return Err("Skill 文件包目录深度超过 8 层安全上限。".into());
    }
    if files.len() > 500 {
        return Err("Skill 文件包超过 500 个文件安全上限。".into());
    }
    let mut entries: Vec<_> = fs::read_dir(directory)
        .map_err(|error| format!("无法枚举 Skill 文件包：{error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("无法读取 Skill 文件项：{error}"))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let file_type = entry
            .file_type()
            .map_err(|error| format!("无法检查 Skill 文件类型：{error}"))?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            collect_skill_files(root, &entry.path(), depth + 1, files)?;
        } else if file_type.is_file() {
            if files.len() >= 500 {
                return Err("Skill 文件包超过 500 个文件安全上限。".into());
            }
            let relative = entry
                .path()
                .strip_prefix(root)
                .map_err(|_| "Skill 文件越出版本目录。")?
                .to_string_lossy()
                .replace('\\', "/");
            let role = if relative == "SKILL.md" {
                "entrypoint"
            } else if relative == "manifest.json" {
                "manifest"
            } else if relative.starts_with("scripts/") {
                "script-not-executed"
            } else if relative.starts_with("assets/") {
                "asset"
            } else if relative.starts_with("agents/") {
                "agent-manifest"
            } else if relative.starts_with("references/") {
                "reference"
            } else {
                "other"
            };
            let file_path = entry.path();
            files.push(SkillPackageFile {
                path: relative,
                role: role.into(),
                bytes: file_path
                    .metadata()
                    .map_err(|error| format!("无法读取 Skill 文件信息：{error}"))?
                    .len(),
                sha256: sha256_file(&file_path)?,
            });
        }
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file =
        fs::File::open(path).map_err(|error| format!("无法读取 Skill 文件以计算指纹：{error}"))?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("无法读取 Skill 文件以计算指纹：{error}"))?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

fn validate_identifier(prompt_id: &str, version: &str) -> Result<(), String> {
    let prompt_safe = prompt_id.starts_with("MP-")
        && prompt_id.len() <= 100
        && prompt_id
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-');
    let version_safe = !version.is_empty()
        && version.len() <= 80
        && version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'));
    if !prompt_safe || !version_safe {
        return Err("Prompt ID 或版本号格式不安全。".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn current_repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn reads_only_a_registered_prompt_body() {
        let content = read_version_content_path(
            &current_repository(),
            "MP-ECOM-TROUSERS-001",
            "10.0.0",
            "zh-CN",
        )
        .expect("registered Chinese prompt should be readable");
        assert_eq!(
            content.stable_reference,
            "MP-ECOM-TROUSERS-001@10.0.0#zh-CN"
        );
        assert!(!content.body.trim().is_empty());
    }

    #[test]
    fn rejects_path_like_version_identifiers() {
        let error = read_version_content_path(
            &current_repository(),
            "MP-ECOM-TROUSERS-001",
            "../10.0.0",
            "zh-CN",
        )
        .expect_err("path-like versions must be rejected");
        assert!(error.contains("格式不安全"));
    }

    #[test]
    fn skill_package_file_enumeration_labels_scripts_without_executing_them() {
        let unique = format!("yuancipu-skill-index-{}", std::process::id());
        let root = std::env::temp_dir().join(unique);
        fs::create_dir_all(root.join("scripts")).expect("test directories should be created");
        fs::write(root.join("SKILL.md"), "---\nname: test\n---")
            .expect("entrypoint should be written");
        fs::write(root.join("scripts/task.ps1"), "throw 'must not run'")
            .expect("script should be written");
        let mut files = Vec::new();
        collect_skill_files(&root, &root, 0, &mut files).expect("package should enumerate");
        assert!(
            files
                .iter()
                .any(|file| file.path == "SKILL.md" && file.role == "entrypoint")
        );
        assert!(
            files
                .iter()
                .any(|file| file.path == "scripts/task.ps1" && file.role == "script-not-executed")
        );
        fs::remove_dir_all(root).expect("test directory should be removed");
    }
}
