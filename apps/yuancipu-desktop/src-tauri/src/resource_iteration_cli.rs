//! Headless bridge: scripts and the desktop use the same compiler and freshness checks.
use crate::composition;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{ffi::OsString, fs, io::Write, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    protocol_version: u32,
    operation: String,
    repository_path: String,
    prompt_id: String,
    parent_version: Option<String>,
    target_version: Option<String>,
    version: Option<String>,
    expected_fingerprint: Option<String>,
    resource_id: Option<String>,
    candidate: Option<Value>,
    expected_revision: Option<u64>,
    expected_hash: Option<String>,
}

fn required(value: Option<String>, name: &str) -> Result<String, String> {
    value
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| format!("迭代请求缺少 {name}。"))
}

fn dispatch(request: Request) -> Result<Value, String> {
    if request.protocol_version != 1 {
        return Err("不支持的资源迭代协议版本。".into());
    }
    let root = request.repository_path;
    let id = request.prompt_id;
    match request.operation.as_str() {
        "render-resource" => {
            crate::repository::validate_repository_path(Path::new(&root))?;
            let candidate = match request.candidate {
                Some(card) => card,
                None => crate::resource_current::read(Path::new(&root), &required(request.resource_id, "resource_id")?)?,
            };
            Ok(json!({"id":candidate["id"],
                "text_zh":crate::resource_current::render_action(&candidate, "zh-CN")?,
                "text_en":crate::resource_current::render_action(&candidate, "en-US")?}))
        },
        "read-resource" => {
            crate::repository::validate_repository_path(Path::new(&root))?;
            let id = required(request.resource_id, "resource_id")?;
            crate::resource_current::read(Path::new(&root), &id)
        },
        "save-resource" => {
            crate::repository::validate_repository_path(Path::new(&root))?;
            let mut candidate = request.candidate.ok_or("资源保存缺少 candidate。")?;
            let revision = request.expected_revision.ok_or("资源保存缺少 expected_revision。")?;
            let hash = required(request.expected_hash, "expected_hash")?;
            let rules = crate::resource_specification::load(Path::new(&root))?;
            candidate["maintenance_basis"] = crate::resource_specification::maintenance_basis(&rules);
            crate::resource_current::save(Path::new(&root), candidate, revision, &hash)
        },
        "check-composition" | "build-composition" => {
            let candidate = request.candidate.ok_or("组合操作缺少 candidate。")?;
            if candidate.get("base_prompt_id").and_then(Value::as_str) != Some(id.as_str()) {
                return Err("组合 base_prompt_id 必须与请求 prompt_id 一致。".into());
            }
            if request.operation == "check-composition" {
                composition::check_composition(root, candidate)
            } else {
                composition::build_composition(root, candidate)
            }
        },
        "preflight" => composition::preflight_iteration(
            root,
            id,
            required(request.parent_version, "parent_version")?,
        )
        .map_err(|e| e.to_string()),
        "create" => composition::create_iteration(
            root,
            id,
            required(request.parent_version, "parent_version")?,
            required(request.target_version, "target_version")?,
            required(request.expected_fingerprint, "expected_fingerprint")?,
        )
        .map_err(|e| e.to_string()),
        "finalize" => composition::finalize_iteration(
            root,
            id,
            required(request.version, "version")?,
            required(request.expected_fingerprint, "expected_fingerprint")?,
        )
        .map_err(|e| e.to_string()),
        "verify" => composition::verify_iteration(root, id, required(request.version, "version")?)
            .map_err(|e| e.to_string()),
        _ => Err("未知资源迭代操作；允许 preflight、create、finalize、verify、render-resource、read-resource、save-resource、check-composition、build-composition。".into()),
    }
}

fn read_and_dispatch(path: &Path) -> Result<Value, String> {
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 128 * 1024 {
        return Err("资源迭代请求超过大小限制。".into());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let request = serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes))
        .map_err(|e| format!("资源迭代请求无效：{e}"))?;
    dispatch(request)
}

/// Returns None for the normal desktop launch. Existing response files are never overwritten.
pub fn run(args: &[OsString]) -> Option<i32> {
    if args.get(1).is_none_or(|v| v != "--resource-iteration") {
        return None;
    }
    if args.len() != 4 {
        return Some(2);
    }
    let request_path = Path::new(&args[2]);
    let response_path = Path::new(&args[3]);
    // Reserve the output before performing any mutation, so an unwritable output cannot
    // leave the caller unsure whether creation succeeded.
    let Ok(mut response_file) = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(response_path)
    else {
        return Some(2);
    };
    let (response, code) = match read_and_dispatch(request_path) {
        Ok(result) => (json!({"protocol_version":1,"ok":true,"result":result}), 0),
        Err(error) => (json!({"protocol_version":1,"ok":false,"error":error}), 1),
    };
    match serde_json::to_vec_pretty(&response)
        .map_err(|e| e.to_string())
        .and_then(|bytes| {
            response_file
                .write_all(&bytes)
                .and_then(|_| response_file.sync_all())
                .map_err(|e| e.to_string())
        }) {
        Ok(()) => Some(code),
        Err(_) => Some(2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_protocol_and_operations_before_repository_access() {
        for (protocol, operation, message) in [(2, "verify", "协议"), (1, "delete", "未知")] {
            let request: Request = serde_json::from_value(json!({"protocol_version":protocol,"operation":operation,"repository_path":"missing","prompt_id":"P"})).unwrap();
            assert!(dispatch(request).unwrap_err().contains(message));
        }
        assert!(serde_json::from_value::<Request>(json!({"protocol_version":1,"operation":"verify","repository_path":"missing","prompt_id":"P","shell":"anything"})).is_err());
    }
    #[test]
    fn composition_requires_candidate_and_matching_prompt() {
        for operation in ["check-composition", "build-composition"] {
            let base = json!({"protocol_version":1,"operation":operation,"repository_path":"missing","prompt_id":"MP-ECOM-TOPS-001"});
            let absent: Request = serde_json::from_value(base.clone()).unwrap();
            assert!(dispatch(absent).unwrap_err().contains("candidate"));
            let mut wrong = base;
            wrong["candidate"] = json!({"base_prompt_id":"MP-OTHER-001"});
            assert!(dispatch(serde_json::from_value(wrong).unwrap()).unwrap_err().contains("base_prompt_id"));
        }
    }
    #[test]
    fn structured_failure_and_existing_response_are_safe() {
        let root = std::env::temp_dir().join(format!("resource-cli-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let request = root.join("request.json");
        let response = root.join("response.json");
        fs::write(&request, "{invalid").unwrap();
        let args = vec![
            OsString::from("app"),
            OsString::from("--resource-iteration"),
            request.into_os_string(),
            response.clone().into_os_string(),
        ];
        assert_eq!(run(&args), Some(1));
        let original = fs::read(&response).unwrap();
        let result: Value = serde_json::from_slice(&original).unwrap();
        assert_eq!(result["protocol_version"], 1);
        assert_eq!(result["ok"], false);
        assert_eq!(run(&args), Some(2));
        assert_eq!(fs::read(&response).unwrap(), original);
        fs::remove_dir_all(root).unwrap();
    }
}
