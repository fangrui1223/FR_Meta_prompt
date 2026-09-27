//! Current-resource composition and bilingual fusion drafts.
//! Legacy versioned resources and the 8.0.0 builder remain read-only inputs.
use crate::{repository::validate_repository_path, resource_current, resource_specification};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

include!("composition_iteration.rs");
include!("composition_experiment.rs");

const BASE_ID: &str = "MP-ECOM-TOPS-001";
const BASE_VERSION: &str = "8.0.0";
const ARCHITECTURE: &str = "fusion_current_v1";
const LANGUAGES: [&str; 2] = ["zh-CN", "en-US"];
const MODULES: [&str; 11] = [
    "10-task-and-input.md",
    "20-decision-workflow.md",
    "30-product-structure.md",
    "35-batch-facts.md",
    "38-fit-resolution.md",
    "40-shot-and-rotation.md",
    "50-action-compatibility.md",
    "60-action-cards.md",
    "70-camera-and-realism.md",
    "80-output-contract.md",
    "90-self-check.md",
];
const FLAGS: [&str; 3] = ["hair_touch", "locomotion", "two_hand_waist_or_hip"];

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}
fn bytes_hash(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}
fn compiler_hash() -> String {
    let mut bytes = include_bytes!("composition.rs").to_vec();
    bytes.extend_from_slice(include_bytes!("composition_iteration.rs"));
    bytes.extend_from_slice(include_bytes!("composition_experiment.rs"));
    bytes_hash(&bytes)
}
fn json_bytes(value: &Value) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(value).map_err(|e| e.to_string())
}
fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = fs::read(path).map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("JSON 文件超过 16 MB。".into());
    }
    serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))
        .map_err(|e| format!("{} JSON 无效：{e}", path.display()))
}
fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut file = fs::File::create(path).map_err(|e| e.to_string())?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())
}
fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    write_bytes(path, &json_bytes(value)?)
}
fn timestamp() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_default()
}
// Wall-clock precision on Windows is coarser than concurrent calls; the process-local
// monotonic suffix prevents sibling transactions and fixtures sharing a directory.
static UNIQUE_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn unique(prefix: &str) -> String {
    format!(
        "{prefix}-{}-{}-{}",
        OffsetDateTime::now_utc().unix_timestamp_nanos(),
        std::process::id(),
        UNIQUE_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}
fn identifier(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 100
        || !id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(format!(
            "资源／组合 ID 格式无效：{id}；旧 ID@版本不能作为当前资源 ID。"
        ));
    }
    Ok(())
}
fn safe_join(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let part = Path::new(relative);
    if part.is_absolute()
        || part
            .components()
            .any(|p| !matches!(p, Component::Normal(_)))
    {
        return Err("路径必须是仓库内相对路径。".into());
    }
    let target = root.join(part);
    let mut existing = target.as_path();
    while !existing.exists() {
        existing = existing.parent().ok_or("无法定位路径父目录。")?;
    }
    let canonical = existing.canonicalize().map_err(|e| e.to_string())?;
    if !canonical.starts_with(root.canonicalize().map_err(|e| e.to_string())?) {
        return Err("路径通过链接越出仓库。".into());
    }
    Ok(target)
}
fn repo(path: &str) -> Result<PathBuf, String> {
    Ok(PathBuf::from(
        validate_repository_path(Path::new(path))?.path,
    ))
}
fn ids(recipe: &Value, field: &str) -> Result<Vec<String>, String> {
    let Some(values) = recipe.get(field) else {
        return Ok(vec![]);
    };
    let mut seen = BTreeSet::new();
    let mut result = vec![];
    for value in values
        .as_array()
        .ok_or_else(|| format!("{field} 必须是数组。"))?
    {
        let id = value.as_str().ok_or("资源 ID 必须是字符串。")?;
        identifier(id)?;
        if seen.insert(id.to_string()) {
            result.push(id.to_string());
        }
    }
    if result.len() > 512 {
        return Err("单组合最多选择 512 项资源。".into());
    }
    Ok(result)
}
fn normalize(recipe: &Value, allocate: bool) -> Result<Value, String> {
    if !recipe.is_object() {
        return Err("组合必须是对象。".into());
    }
    if !text(recipe, "output_target").is_empty()
        && text(recipe, "output_target") != "portable_prompt"
    {
        return Err("本阶段仅生成完整提示词，Skill包接口尚未启用。".into());
    }
    let mut id = text(recipe, "id").to_owned();
    if id.is_empty() && allocate {
        id = unique("CMP");
    }
    if !id.is_empty() {
        identifier(&id)?;
        if !id.starts_with("CMP-") {
            return Err("组合 ID 必须以 CMP- 开头。".into());
        }
    }
    let name = text(recipe, "name").trim();
    if name.is_empty() || name.len() > 400 {
        return Err("请输入 1—400 字节的组合名称。".into());
    }
    let code = if text(recipe, "variation_code").is_empty() {
        "V01"
    } else {
        text(recipe, "variation_code")
    };
    if code.len() != 3
        || !code.starts_with('V')
        || !(1..=28).contains(&code[1..].parse::<usize>().unwrap_or(0))
    {
        return Err("批次码必须为 V01—V28。".into());
    }
    if !ids(recipe, "styling_card_ids")?.is_empty() {
        return Err("搭配卡与图3的关系尚未确认，本阶段不能参与构建。".into());
    }
    let fit = text(recipe, "fit_card_id");
    if !fit.is_empty() {
        identifier(fit)?;
    }
    let notes = text(recipe, "notes");
    if notes.len() > 8000 {
        return Err("组合说明过长。".into());
    }
    Ok(
        json!({"schema_version":1,"resource_type":"resource_composition","id":id,"name":name,"base_prompt_id":text(recipe,"base_prompt_id"),"base_version":text(recipe,"base_version"),"action_card_ids":ids(recipe,"action_card_ids")?,"action_set_ids":ids(recipe,"action_set_ids")?,"fit_card_id":fit,"variation_code":code,"notes":notes,"selection_mode":"replace_candidate_pool","styling_card_ids":[],"output_target":"portable_prompt"}),
    )
}

fn semantic_version(version: &str) -> Result<(), String> {
    let parts: Vec<_> = version.split('.').collect();
    if parts.len() != 3
        || parts.iter().any(|p| {
            p.is_empty() || p.parse::<u64>().is_err() || (p.len() > 1 && p.starts_with('0'))
        })
    {
        return Err("版本号必须为 major.minor.patch 三段非负整数。".into());
    }
    Ok(())
}
fn registered_version(root: &Path, id: &str, version: &str) -> Result<(PathBuf, Value), String> {
    identifier(id)?;
    semantic_version(version)?;
    let registry = read_json(&root.join("registry.json"))?;
    let entry = registry["prompt_families"]
        .as_array()
        .and_then(|a| a.iter().find(|v| text(v, "prompt_id") == id))
        .and_then(|v| v["versions"].as_array())
        .and_then(|a| a.iter().find(|v| text(v, "version") == version))
        .ok_or("目标基础版本未登记。")?;
    let path = safe_join(root, text(entry, "path"))?;
    let manifest = read_json(&path.join("manifest.json"))?;
    if text(&manifest, "prompt_id") != id || text(&manifest, "version") != version {
        return Err("版本 Manifest 身份与注册表不一致。".into());
    }
    Ok((path, manifest))
}
fn interface_supported(manifest: &Value) -> bool {
    if text(manifest, "prompt_id") != BASE_ID {
        return false;
    }
    let contract = &manifest["source_architecture_contract"];
    match text(contract, "architecture") {
        "batch_compiled_modular_v3" => {
            text(manifest, "version") == BASE_VERSION
                && contract["modular_state"] == "canonical"
                && manifest["input_contract"]["reference_count"] == 4
        }
        ARCHITECTURE => {
            let interface = &contract["resource_interface_reference"];
            interface["prompt_id"] == BASE_ID
                && interface["version"] == BASE_VERSION
                && (interface["resource_schema_version"] == 2 || (interface["resource_schema_version"] == 3 && manifest["controlled_action_contract"]["complete_pose_policy"] == "fixed_at_card_creation_v1"))
                && contract["modular_state"] == "canonical"
        }
        _ => false,
    }
}
fn generated_resource_module(name: &str) -> bool {
    matches!(name, "40-shot-and-rotation.md" | "60-action-cards.md")
}
fn legacy_fit_rules(body: &str, lang: &str) -> Result<String, String> {
    let marker = if lang == "zh-CN" {
        "\n\n本次版型卡:"
    } else {
        "\n\nEmbedded fit card:"
    };
    let start = body
        .find(marker)
        .ok_or("旧融合版缺少明确版型边界，不能猜测并复制旧版型正文。")?;
    if body[start + marker.len()..].contains(marker) {
        return Err("旧融合版包含多个版型段，需先明确资源关联。".into());
    }
    Ok(body[..start].trim_end().to_string() + "\n")
}
fn load_base(
    root: &Path,
    id: &str,
    version: &str,
) -> Result<
    (
        Value,
        BTreeMap<String, String>,
        BTreeMap<String, String>,
        Value,
    ),
    String,
> {
    let (path, manifest) = registered_version(root, id, version)?;
    if !interface_supported(&manifest) {
        return Err("该版本未声明可用的结构化资源接口；须先适配接口与资源关联。".into());
    }
    let fusion = text(&manifest["source_architecture_contract"], "architecture") == ARCHITECTURE;
    let mut modules = BTreeMap::new();
    let mut hashes = BTreeMap::new();
    hashes.insert(
        "manifest.json".into(),
        bytes_hash(&fs::read(path.join("manifest.json")).map_err(|e| e.to_string())?),
    );
    for lang in LANGUAGES {
        for name in MODULES {
            let key = format!("source/modules/{lang}/{name}");
            let template = format!("source/rules/{lang}/{name}");
            let use_template =
                fusion && !generated_resource_module(name) && path.join(&template).exists();
            let source = if use_template { &template } else { &key };
            let raw = fs::read(safe_join(&path, source)?)
                .map_err(|e| format!("基础模块缺失 {source}: {e}"))?;
            if raw.len() > 2 * 1024 * 1024 {
                return Err("单模块超过 2 MB。".into());
            }
            hashes.insert(source.clone(), bytes_hash(&raw));
            let mut body = String::from_utf8(raw)
                .map_err(|e| e.to_string())?
                .replace("\r\n", "\n");
            if fusion && name == "38-fit-resolution.md" && !use_template {
                body = legacy_fit_rules(&body, lang)?;
            }
            modules.insert(key, body);
        }
    }
    let rules = if fusion {
        Value::Null
    } else {
        apply_rule_pack(root, &mut modules, &mut hashes)?
    };
    Ok((manifest, modules, hashes, rules))
}
fn update_fingerprint(resolved: &mut Resolved) {
    resolved.report["fingerprint"] = json!(resource_current::hash(&json!({
        "compiler":ARCHITECTURE,"compiler_hash":resolved.report["compiler_hash"],
        "recipe":resolved.recipe,"dependencies":resolved.report["dependencies"],
        "base_hashes":resolved.report["base_hashes"],"resource_standard":resolved.report["resource_standard"]
    })));
}
fn recipe_file(root: &Path, id: &str) -> Result<PathBuf, String> {
    identifier(id)?;
    safe_join(root, &format!("compositions/{id}.json"))
}
fn recipe_current(root: &Path, id: &str) -> Result<Option<Value>, String> {
    if id.is_empty() {
        return Ok(None);
    }
    let file = recipe_file(root, id)?;
    if file.exists() {
        Ok(Some(read_json(&file)?))
    } else {
        Ok(None)
    }
}
fn check_edit(expected: &Value, current: Option<&Value>) -> Result<(), String> {
    if let Some(current) = current {
        if expected.get("revision").and_then(Value::as_u64)
            != current.get("revision").and_then(Value::as_u64)
        {
            return Err("组合已被其他操作修改，请重新载入后再保存／构建。".into());
        }
    }
    Ok(())
}

#[tauri::command]
pub fn list_compositions(repository_path: String) -> Result<Value, String> {
    let root = repo(&repository_path)?;
    let _guard = resource_current::lock_repository(&root)?;
    recover_transactions(&root)?;
    let registry = read_json(&root.join("registry.json"))?;
    let mut bases = vec![];
    for family in registry["prompt_families"]
        .as_array()
        .ok_or("注册表缺少家族。")?
    {
        for version in family["versions"].as_array().ok_or("注册表缺少版本。")? {
            let checked = load_base(&root, text(family, "prompt_id"), text(version, "version"));
            let reason = checked.as_ref().err().cloned();
            bases.push(json!({"prompt_id":family["prompt_id"],"version":version["version"],"title":family["title"],"supported":checked.is_ok(),"unsupported_reason":reason}));
        }
    }
    let mut recipes = vec![];
    if let Some(entries) = registry["compositions"].as_array() {
        for entry in entries {
            let result = (|| {
                let mut recipe = read_json(&safe_join(&root, text(entry, "path"))?)?;
                let check = resolve(&root, &recipe)?;
                let old = text(&recipe["last_build"], "fingerprint").to_owned();
                recipe["stale"] =
                    json!(!old.is_empty() && old != text(&check.report, "fingerprint"));
                recipe["status"] = json!(if check.report["valid"] != true {
                    "invalid"
                } else if old.is_empty() {
                    "never_built"
                } else if old != text(&check.report, "fingerprint") {
                    "stale"
                } else {
                    "current"
                });
                recipe["changes"] = check.report["changes"].clone();
                recipe["errors"] = check.report["errors"].clone();
                Ok::<Value, String>(recipe)
            })();
            recipes.push(result.unwrap_or_else(|e| json!({"id":entry["id"],"name":entry["name"],"status":"invalid","errors":[e],"stale":true})));
        }
    }
    Ok(
        json!({"bases":bases,"recipes":recipes,"supported_resource_schema":2,"supported_output_targets":["portable_prompt"],"reserved_output_targets":["skill_package"]}),
    )
}

#[tauri::command]
pub fn check_composition(repository_path: String, recipe: Value) -> Result<Value, String> {
    let root = repo(&repository_path)?;
    Ok(resolve(&root, &recipe)?.report)
}

#[tauri::command]
pub fn save_composition(repository_path: String, recipe: Value) -> Result<Value, String> {
    let root = repo(&repository_path)?;
    let _guard = resource_current::lock_repository(&root)?;
    recover_transactions(&root)?;
    let mut saved = normalize(&recipe, true)?;
    let current = recipe_current(&root, text(&saved, "id"))?;
    check_edit(&recipe, current.as_ref())?;
    carry_history(&mut saved, current.as_ref());
    let registry_original = fs::read(root.join("registry.json")).map_err(|e| e.to_string())?;
    let mut registry = read_json(&root.join("registry.json"))?;
    register_recipe(&mut registry, &saved)?;
    let mut transaction = Transaction::new(&root)?;
    transaction.add_file(
        &format!("compositions/{}.json", text(&saved, "id")),
        &json_bytes(&saved)?,
    )?;
    transaction.add_file_expected(
        "registry.json",
        &json_bytes(&registry)?,
        Some(bytes_hash(&registry_original)),
    )?;
    transaction.commit()?;
    Ok(saved)
}

fn carry_history(saved: &mut Value, current: Option<&Value>) {
    saved["revision"] = json!(current.and_then(|v| v["revision"].as_u64()).unwrap_or(0) + 1);
    saved["created_at"] = current
        .map(|v| v["created_at"].clone())
        .filter(|v| !v.is_null())
        .unwrap_or_else(|| json!(timestamp()));
    saved["updated_at"] = json!(timestamp());
    if let Some(current) = current {
        if !current["last_build"].is_null() {
            saved["last_build"] = current["last_build"].clone();
        }
    }
}
fn register_recipe(registry: &mut Value, recipe: &Value) -> Result<(), String> {
    if registry["compositions"].is_null() {
        registry["compositions"] = json!([]);
    }
    let entries = registry["compositions"]
        .as_array_mut()
        .ok_or("注册表 compositions 必须为数组。")?;
    let entry = json!({"id":recipe["id"],"name":recipe["name"],"path":format!("compositions/{}.json",text(recipe,"id")),"updated_at":recipe["updated_at"]});
    if let Some(existing) = entries.iter_mut().find(|v| v["id"] == recipe["id"]) {
        *existing = entry;
    } else {
        entries.push(entry);
    }
    registry["updated_at"] = json!(&timestamp()[..10]);
    Ok(())
}

struct Resolved {
    recipe: Value,
    cards: Vec<Value>,
    fit: Value,
    base_manifest: Value,
    rule_pack: Value,
    base_modules: BTreeMap<String, String>,
    report: Value,
}
fn dependency(card: &Value) -> Value {
    json!({"id":card["id"],"resource_type":card["resource_type"],"schema_version":card["schema_version"],"revision":card["revision"],"content_hash":resource_current::hash(card),"origin_reference":card["origin_reference"]})
}
fn maintenance_blocks_build(card: &Value, errors: &mut Vec<String>) -> bool {
    let before = errors.len();
    let id = text(card, "id");
    if card["archived"] == true {
        errors.push(format!(
            "{id} 已删除（归档）；请先恢复该资源或修改组合选择，不能继续构建。"
        ));
    }
    if matches!(text(card, "resource_type"), "action_card" | "fit_card")
        && card["source_review_required"] == true
    {
        errors.push(format!(
            "{id} 参考图已变更，须先复核并整理卡片后再构建；就绪状态不能替代复核。"
        ));
    }
    errors.len() != before
}
// Optional explicit maintenance rules for this supported interface. Source modules remain immutable.
fn apply_rule_pack(
    root: &Path,
    modules: &mut BTreeMap<String, String>,
    hashes: &mut BTreeMap<String, String>,
) -> Result<Value, String> {
    let relative = "config/tops-fusion-rules.json";
    let file = root.join(relative);
    if !file.exists() {
        return Ok(Value::Null);
    }
    let raw = fs::read(&file).map_err(|e| e.to_string())?;
    let rules: Value =
        serde_json::from_slice(&raw).map_err(|e| format!("融合维护规则无效：{e}"))?;
    if rules["schema_version"] != 1
        || text(&rules, "base_prompt_id") != BASE_ID
        || text(&rules, "base_version") != BASE_VERSION
        || text(&rules, "rule_revision").is_empty()
    {
        return Err("融合维护规则必须明确匹配当前基础接口。".into());
    }
    hashes.insert(relative.into(), bytes_hash(&raw));
    let overrides = rules["module_overrides"]
        .as_object()
        .ok_or("维护规则缺少 module_overrides。")?;
    for (name, paths) in overrides {
        if !MODULES.contains(&name.as_str())
            || matches!(
                name.as_str(),
                "40-shot-and-rotation.md" | "50-action-compatibility.md" | "60-action-cards.md"
            )
        {
            return Err(format!("维护规则不能替换生成式动作模块：{name}"));
        }
        for lang in LANGUAGES {
            let relative = text(paths, lang);
            if !relative.starts_with("config/prompt-rules/") {
                return Err("规则模块必须位于 config/prompt-rules。".into());
            }
            let raw = fs::read(safe_join(root, relative)?)
                .map_err(|e| format!("规则模块缺失 {relative}: {e}"))?;
            let content = String::from_utf8(raw.clone()).map_err(|e| e.to_string())?;
            if content.trim().is_empty() {
                return Err(format!("规则模块为空：{relative}"));
            }
            hashes.insert(relative.into(), bytes_hash(&raw));
            modules.insert(
                format!("source/modules/{lang}/{name}"),
                content.replace("\r\n", "\n"),
            );
        }
    }
    Ok(rules)
}
fn resolve(root: &Path, input: &Value) -> Result<Resolved, String> {
    let recipe = normalize(input, false)?;
    let mut errors: Vec<String> = vec![];
    let mut warnings: Vec<String> = vec![
        "静态覆盖检查不等同于生图验证；口袋、支撑、移动空间、道具及商品遮挡仍须按本批参考图判断。"
            .into(),
    ];
    let mut cards = vec![];
    let mut dependencies = vec![];
    let mut expanded = ids(&recipe, "action_card_ids")?;
    let mut provenance: BTreeMap<String, Vec<String>> = expanded
        .iter()
        .map(|id| (id.clone(), vec!["direct_selection".into()]))
        .collect();
    for set_id in ids(&recipe, "action_set_ids")? {
        match resource_current::read(root, &set_id) {
            Err(error) => errors.push(error),
            Ok(set) => {
                dependencies.push(dependency(&set));
                if maintenance_blocks_build(&set, &mut errors) {
                    continue;
                }
                if text(&set, "resource_type") != "action_set" || text(&set, "readiness") != "ready"
                {
                    errors.push(format!("{set_id} 不是已就绪动作集。"));
                    continue;
                }
                if text(&set, "strategy") != "base_rotation" {
                    errors.push(format!("{set_id} 的选择策略尚不受8.0.0接口支持。"));
                    continue;
                }
                for member in set["members"]
                    .as_array()
                    .ok_or("动作集 members 必须是数组。")?
                {
                    let id = member.as_str().unwrap_or_else(|| text(member, "id"));
                    if let Err(error) = identifier(id) {
                        errors.push(error);
                        continue;
                    }
                    if !expanded.iter().any(|s| s == id) {
                        expanded.push(id.into());
                    }
                    provenance
                        .entry(id.into())
                        .or_default()
                        .push(set_id.clone());
                }
            }
        }
    }
    if expanded.len() > 512 {
        errors.push("展开后动作卡超过 512 张。".into());
    }
    for id in expanded.iter().take(512) {
        match resource_current::read(root, id) {
            Err(error) => errors.push(error),
            Ok(card) => {
                dependencies.push(dependency(&card));
                if text(&card, "resource_type") != "action_card" {
                    errors.push(format!("{id} 不是动作卡。"));
                    continue;
                }
                if maintenance_blocks_build(&card, &mut errors) {
                    continue;
                }
                if (card["schema_version"] != 2 && !resource_current::is_complete_action(&card)) || text(&card, "readiness") != "ready" {
                    errors.push(format!("{id} 尚未完成当前结构迁移／补充，不能构建。"));
                    continue;
                }
                for lang in LANGUAGES {
                    if let Err(error) = resource_current::render_action(&card, lang) {
                        errors.push(format!("{id} {lang}: {error}"));
                    }
                }
                for flag in FLAGS {
                    if !card["flags"][flag].is_boolean() {
                        errors.push(format!("{id} 的配额标记 {flag} 未知，须先补充。"));
                    }
                }
                for flag in ["requires_pockets", "requires_support", "requires_prop"] {
                    if card["flags"][flag].is_null() {
                        warnings.push(format!(
                            "{id} 的 {flag} 未确认，运行时须保守检查；不能默认为不需要。"
                        ));
                    }
                }
                cards.push(card);
            }
        }
    }
    let fit_id = text(&recipe, "fit_card_id");
    let fit = match resource_current::read(root, fit_id) {
        Ok(fit) => {
            dependencies.push(dependency(&fit));
            fit
        }
        Err(error) => {
            errors.push(if fit_id.is_empty() {
                "请选择一张版型卡。".into()
            } else {
                error
            });
            Value::Null
        }
    };
    if !fit.is_null() {
        maintenance_blocks_build(&fit, &mut errors);
        if text(&fit, "resource_type") != "fit_card" || text(&fit, "readiness") != "ready" {
            errors.push(format!("{fit_id} 不是已就绪版型卡。"));
        }
        if !fit["fit"]["applicable_categories"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v == "tops"))
        {
            errors.push(format!("{fit_id} 不支持上衣品类。"));
        }
        for lang in LANGUAGES {
            if text(&fit["fit"]["structural_constraints"], lang).is_empty() {
                errors.push(format!("版型卡缺少 {lang} 商品构造边界。"));
            }
            for field in [
                "hem_landmark",
                "shoulder_placement",
                "sleeve_volume",
                "sleeve_endpoint",
                "body_ease",
            ] {
                if text(&fit["fit"]["features"][field], lang).is_empty() {
                    errors.push(format!("版型卡缺少 {field} {lang}。"));
                }
            }
        }
        if text(&fit["fit"], "kind") == "reference_fit" {
            warnings.push("参考版型的适用范围及证据限制已纳入编译；实际商品是否满足这些条件仍须运行时核对图2，不能仅因同属tops而判定兼容。".into());
        }
        if text(&fit["fit"], "kind") == "neutral_baseline" {
            warnings.push("所选为商品原生基线（非宽松版型卡），不代表已制作具体宽松卡。".into());
        }
    }
    let (base_manifest, base_modules, base_hashes, rule_pack) = match load_base(
        root,
        text(&recipe, "base_prompt_id"),
        text(&recipe, "base_version"),
    ) {
        Ok(value) => value,
        Err(error) => {
            errors.push(error);
            (Value::Null, BTreeMap::new(), BTreeMap::new(), Value::Null)
        }
    };
    if cards.iter().any(resource_current::is_complete_action)
        && text(&base_manifest["source_architecture_contract"], "architecture") == ARCHITECTURE
        && base_manifest["controlled_action_contract"]["complete_pose_policy"] != "fixed_at_card_creation_v1" {
        errors.push("所选基础仍执行旧动作限制，不能将完整动作静默套入；请使用8.0.0接口创建独立试点，或选择已明确适配完整动作规则的基础版本。".into());
    }
    let resource_standard = resource_specification::metadata(root)?;
    let pools = Pools::from_cards(&cards);
    if pools.front.len() < 5 {
        errors.push(format!(
            "01—05 需要至少5张正向动作（完整姿态或旧半身／膝上卡），目前{}张。",
            pools.front.len()
        ));
    }
    if pools.back.len() < 2 {
        errors.push(format!(
            "06—07 需要至少2张不同背面动作，目前{}张。",
            pools.back.len()
        ));
    }
    if !pools
        .back
        .iter()
        .any(|i| framing(&cards[*i]) != "full_body")
    {
        errors.push("06—07 至少需要1张可裁切背面细节的完整姿态或旧半身／膝上卡。".into());
    }
    if pools.full.len() < 2 {
        errors.push(format!(
            "08—09 需要至少2张正向可读完整姿态或旧全身动作，目前{}张。",
            pools.full.len()
        ));
    }
    let reachable: BTreeSet<usize> = pools
        .front
        .iter()
        .chain(&pools.back)
        .chain(&pools.full)
        .copied()
        .collect();
    for (index, card) in cards.iter().enumerate() {
        if !reachable.contains(&index) {
            warnings.push(format!(
                "{} 动作朝向或旧卡景别无法用于当前九机位，保留在所选池但不会强制改造。",
                text(card, "id")
            ));
        }
    }
    let code = text(&recipe, "variation_code")[1..].parse().unwrap_or(1);
    let selection = if errors.is_empty() {
        match select(&cards, &pools, code) {
            Some(selected) => selected,
            None => {
                errors.push("所选池不能同时满足九张不同动作与配额（触发≤2、移动≤1、双手腰胯≤2）；请补选适用动作。".into());
                vec![]
            }
        }
    } else {
        vec![]
    };
    let fingerprint = resource_current::hash(
        &json!({"compiler":ARCHITECTURE,"compiler_hash":compiler_hash(),"recipe":recipe,"dependencies":dependencies,"base_hashes":base_hashes,"resource_standard":resource_standard}),
    );
    let previous =
        recipe_current(root, text(&recipe, "id"))?.and_then(|v| v.get("last_build").cloned());
    let changes = changes(previous.as_ref(), &dependencies, &expanded, &fingerprint);
    let report = json!({"resource_standard":resource_standard,"valid":errors.is_empty(),"rule_revision":rule_pack["rule_revision"],"compiler_hash":compiler_hash(),"errors":errors,"warnings":warnings,"fingerprint":fingerprint,"expanded_ids":expanded,"selection_sources":provenance,"dependencies":dependencies,"base_hashes":base_hashes,"changes":changes,"pools":pools.as_json(&cards),"preview_selection":selection.iter().enumerate().map(|(s,i)|json!({"shot":format!("{:02}",s+1),"id":cards[*i]["id"],"pose_format":cards[*i]["schema_version"],"framing_policy":framing(&cards[*i])})).collect::<Vec<_>>(),"runtime_compatibility":"requires_four_reference_images","visual_stability":"not_assessed"});
    Ok(Resolved {
        recipe,
        cards,
        fit,
        base_manifest,
        rule_pack,
        base_modules,
        report,
    })
}
fn changes(
    previous: Option<&Value>,
    deps: &[Value],
    expanded: &[String],
    fingerprint: &str,
) -> Vec<String> {
    let Some(previous) = previous else {
        return vec![];
    };
    let mut result = vec![];
    let old: BTreeMap<&str, &Value> = previous["dependencies"]
        .as_array()
        .map(|a| a.iter().map(|v| (text(v, "id"), v)).collect())
        .unwrap_or_default();
    for dep in deps {
        match old.get(text(dep, "id")) {
            None => result.push(format!("新增资源 {}", text(dep, "id"))),
            Some(before)
                if before["content_hash"] != dep["content_hash"]
                    || before["revision"] != dep["revision"] =>
            {
                result.push(format!("{} 内容／修订已更新", text(dep, "id")))
            }
            _ => {}
        }
    }
    for id in old.keys() {
        if !deps.iter().any(|d| text(d, "id") == *id) {
            result.push(format!("移除资源 {id}"));
        }
    }
    if previous["expanded_ids"] != json!(expanded) {
        result.push("动作成员或顺序变化，主动重建时应用当前成员。".into());
    }
    if text(previous, "fingerprint") != fingerprint && result.is_empty() {
        result.push("组合设置或基础规则内容已变化。".into());
    }
    result
}

fn framing(card: &Value) -> &str {
    if resource_current::is_complete_action(card) { "complete_pose" } else { text(&card["facts"], "native_framing") }
}
#[derive(Default)]
struct Pools {
    front: Vec<usize>,
    back: Vec<usize>,
    full: Vec<usize>,
}
impl Pools {
    fn from_cards(cards: &[Value]) -> Self {
        let mut result = Self::default();
        for (index, card) in cards.iter().enumerate() {
            let front = matches!(
                text(&card["facts"], "orientation"),
                "front" | "front_three_quarter"
            );
            let back = matches!(
                text(&card["facts"], "orientation"),
                "back" | "back_three_quarter"
            );
            let close = matches!(framing(card), "half_body" | "knee_up" | "complete_pose");
            if front && close {
                result.front.push(index)
            }
            if back && (close || framing(card) == "full_body") {
                result.back.push(index)
            }
            if front && matches!(framing(card), "full_body" | "complete_pose") {
                result.full.push(index)
            }
        }
        result
    }
    fn as_json(&self, cards: &[Value]) -> Value {
        json!({"front_native_close":self.front.iter().map(|i|cards[*i]["id"].clone()).collect::<Vec<_>>(),"back_native":self.back.iter().map(|i|cards[*i]["id"].clone()).collect::<Vec<_>>(),"front_full":self.full.iter().map(|i|cards[*i]["id"].clone()).collect::<Vec<_>>()})
    }
}
fn rotate(pool: &[usize], offset: usize) -> Vec<usize> {
    if pool.is_empty() {
        vec![]
    } else {
        (0..pool.len())
            .map(|i| pool[(i + offset) % pool.len()])
            .collect()
    }
}
fn candidates(pools: &Pools, shot: usize, code: usize, selected: &[usize]) -> Vec<usize> {
    match shot {
        0 => rotate(&pools.front, (code - 1) * 5),
        1..=4 => rotate(
            &pools.front,
            pools
                .front
                .iter()
                .position(|i| Some(i) == selected.last())
                .unwrap_or(0)
                + 1,
        ),
        5 => rotate(&pools.back, (code - 1) * 3),
        6 => rotate(
            &pools.back,
            pools
                .back
                .iter()
                .position(|i| Some(i) == selected.get(5))
                .unwrap_or(0)
                + 3,
        ),
        7 => rotate(&pools.full, (code - 1) * 3),
        _ => rotate(
            &pools.full,
            pools
                .full
                .iter()
                .position(|i| Some(i) == selected.get(7))
                .unwrap_or(0)
                + 2,
        ),
    }
}
fn select(cards: &[Value], pools: &Pools, code: usize) -> Option<Vec<usize>> {
    fn search(
        cards: &[Value],
        pools: &Pools,
        code: usize,
        selected: &mut Vec<usize>,
        counts: [usize; 3],
        failed: &mut BTreeSet<String>,
    ) -> bool {
        let shot = selected.len();
        if shot == 9 {
            return true;
        }
        // For static feasibility, cards with equal quota flags and native back-detail status
        // are interchangeable. Cache failed states by remaining capacities, not by card IDs;
        // a large candidate pool with an impossible final quota must not explore N choose 5.
        // Complete poses belong to both front/detail and full-body pools. Include all
        // remaining eligibility classes so consuming a shared card cannot poison memoization.
        let mut capacities = [0usize; 128];
        let remaining: BTreeSet<usize> = pools.front.iter().chain(&pools.back).chain(&pools.full).copied().collect();
        for index in remaining.iter().filter(|i| !selected.contains(i)) {
            let mut mask = 0usize;
            for (bit, flag) in FLAGS.iter().enumerate() {
                if cards[*index]["flags"][flag].as_bool().unwrap_or(true) {
                    mask |= 1 << bit;
                }
            }
            if framing(&cards[*index]) == "full_body" {
                mask |= 8;
            }
            if pools.front.contains(index) { mask |= 16; }
            if pools.back.contains(index) { mask |= 32; }
            if pools.full.contains(index) { mask |= 64; }
            capacities[mask] += 1;
        }
        let first_back_full = selected
            .get(5)
            .is_some_and(|i| framing(&cards[*i]) == "full_body");
        let key = format!("{shot}:{counts:?}:{capacities:?}:{first_back_full}");
        if failed.contains(&key) {
            return false;
        }
        for index in candidates(pools, shot, code, selected) {
            if selected.contains(&index) {
                continue;
            }
            if shot == 6
                && framing(&cards[index]) == "full_body"
                && framing(&cards[selected[5]]) == "full_body"
            {
                continue;
            }
            let mut next = counts;
            for (f, key) in FLAGS.iter().enumerate() {
                next[f] += usize::from(cards[index]["flags"][key].as_bool().unwrap_or(true));
            }
            if next[0] > 2 || next[1] > 1 || next[2] > 2 {
                continue;
            }
            selected.push(index);
            if search(cards, pools, code, selected, next, failed) {
                return true;
            }
            selected.pop();
        }
        failed.insert(key);
        false
    }
    let mut selected = vec![];
    search(
        cards,
        pools,
        code,
        &mut selected,
        [0; 3],
        &mut BTreeSet::new(),
    )
    .then_some(selected)
}

fn render_queues(resolved: &Resolved, lang: &str) -> String {
    let zh = lang == "zh-CN";
    let cards = &resolved.cards;
    let pools = Pools::from_cards(cards);
    let code = text(&resolved.recipe, "variation_code")[1..]
        .parse::<usize>()
        .unwrap_or(1);
    let mut out: String = if zh {
        "## 九机位与本批完整候选队列\n01—05：五张不同的正面／前三分之四动作；格式3执行已补全的固定完整姿态并裁成膝上或半身；旧格式2按其原生半身／膝上取景，不新增腿脚。完整头顶入框。45—70 mm，腰至胸部机位，适配图4透视。\n06—07：两张不同的背面／后三分之四动作，格式3可按机位裁切，旧格式2保持原生景别；至少一张为半身／膝上背面商品细节；细节50—85 mm、中背高度，全身35—50 mm、腰附近高度。\n08—09：两张不同的正面／前三分之四完整姿态或旧原生全身动作，完整头顶至鞋底及真实接地；28—50 mm，胯至大腿上段高度，克制仰拍，保持自然头部尺度。\n商品真实支持时，七张正向机位覆盖完全闭合、局部打开、敞开各至少一次，每段只有一个确定状态；不强造不支持的状态。\n全批上限：触碰头发动作2张，明确移动1张，双手腰胯2张。旧格式2背面头相对胸腔转角最多45°；格式3保持本卡自然头颈肩胸关系，背面职责不变。\n以下顺序已按本次所选池长度和V码预计算。只在这里列出的资源中选择；未列入的原动作池全部退出。候补是完整循环列表，遇到不适用项继续，不能更换本批参考图事实。\n".into()
    } else {
        "## Nine shots and complete candidate queues for this batch\n01–05: five distinct front/front-three-quarter actions with the complete crown visible. Crop fixed format-3 complete poses to half-body or knee-up. Format-2 cards retain native half-body/knee-up framing without adding unseen legs or feet. Use 45–70 mm and waist-to-chest camera height consistent with Image 4.\n06–07: two distinct back/back-three-quarter actions with format-3 poses cropped for the shot and format-2 cards retaining native framing; include at least one half-body/knee-up back product detail. Detail: 50–85 mm at mid-back height; full body: 35–50 mm near waist height.\n08–09: two distinct front/front-three-quarter complete poses or legacy native full-body actions, crown through soles with real contact. Use 28–50 mm near hip/upper-thigh height, restrained upward view and natural head scale.\nWhen the real product supports them, cover fully closed, partly open and open at least once across the seven front-readable shots; resolve exactly one state per paragraph and never manufacture an unsupported state.\nBatch maxima: hair-touch 2, explicit locomotion 1, two-hand waist/hip 2. Format-2 back head yaw is capped at 45 degrees relative to the thorax. Format 3 preserves its natural connected head/neck/shoulder relation and back-view duty.\nThe following complete circular queues are precomputed for the selected pool lengths and V code. Select only embedded resources; the base version's former pool is replaced in full. Continue through alternatives when a candidate fails without changing the reference-image facts.\n".into()
    };
    let list = |indices: Vec<usize>| {
        indices
            .iter()
            .map(|i| text(&cards[*i], "id"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    out.push_str(&format!(
        "\n01: {}\n",
        list(rotate(&pools.front, (code - 1) * 5))
    ));
    for (p, index) in pools.front.iter().enumerate() {
        out.push_str(&format!(
            "02–05 after {}: {}\n",
            text(&cards[*index], "id"),
            list(rotate(&pools.front, p + 1))
        ));
    }
    out.push_str(&format!(
        "\n06: {}\n",
        list(rotate(&pools.back, (code - 1) * 3))
    ));
    for (p, index) in pools.back.iter().enumerate() {
        out.push_str(&format!(
            "07 after {}: {}\n",
            text(&cards[*index], "id"),
            list(rotate(&pools.back, p + 3))
        ));
    }
    out.push_str(&format!(
        "\n08: {}\n",
        list(rotate(&pools.full, (code - 1) * 3))
    ));
    for (p, index) in pools.full.iter().enumerate() {
        out.push_str(&format!(
            "09 after {}: {}\n",
            text(&cards[*index], "id"),
            list(rotate(&pools.full, p + 2))
        ));
    }
    out
}
fn compatibility(lang: &str) -> String {
    if lang == "zh-CN" {
        r#"## 兼容、完整动作与有限回溯
按01至09有序深度优先选卡：01、06、08从各自起始队列开始，02—05、07、09按上一实际选中卡的后继继续。每个分支逐一检查不重复、朝向、景别可用性、必要条件及全批配额；后续无解时回退并撤销分支计数。取首个完整有效九张方案。穷尽后只输出一句具体兼容错误，不少出机位、不调用未选卡、不伪随机。
身体、重心、四肢、头部、视线、表情与发丝属于一套动作；不拼贴、不镜像。格式3执行已经确定的完整姿态：先保持重心、肩胸骨盆错位和松紧，再落实局部；按机位裁切，不重新猜腿脚，不扶正或均分承重。格式2保留已知动作及原生景别，未知肢体不补造。
格式3的姿态表现优先于服装平整和完全无遮挡；商品设计与基础版型准确，允许自然褶皱、局部压缩、下摆倾斜和适量遮挡，不为露出全部细节改变核心姿态。格式2仍可采用不破坏核心动作的最小手位或发丝调整，无法兼容则跳卡。
插袋仍须图3下装有真实可用口袋，短裙口袋默认未确认；不添加口袋或改插上衣口袋。持物使用图3同一只包及真实肩带/持握关系，不引入动作来源的道具款式；缺少必要物件且动作无法成立时跳卡。
格式3需要支撑时，优先使用图4中可达的支撑；没有时可增加最少、协调的墙面、桌沿或椅子，明确接触高度、承重、透视和接触阴影，并冻结全批布局。格式2仍要求原场景已有支撑。白背景本身不是实体墙。移动须有实际可用空间。
图4继续决定环境、光线和色彩；新增支撑仅限格式3动作成立所需，不复制动作来源场景。静态发型来自人物外观，卡片只控制发丝动态与接触。维持必要支撑、持握及接地。
背面格式3保留本卡自然头颈肩胸关系与固定下半身，不为了露出脸额外拧腰，背面朝向职责仍成立；格式2继续遵守相对胸腔45度的头转上限。上限不是目标。不叠加极端侧屈、后仰和扭转。
"#.into()
    } else {
        r#"## Compatibility, intact actions and bounded backtracking
Use ordered depth-first selection from 01 to 09. Shots 01, 06 and 08 start their respective queues; 02–05, 07 and 09 follow the actually selected predecessor. Check distinct IDs, orientation, crop eligibility, physical conditions and batch quotas. Backtrack and undo branch counters when needed. Take the first complete valid nine-card solution; exhaustion yields one specific compatibility error, never fewer shots, unselected cards or pseudo-random fallback.
Body, balance, limbs, head, gaze, expression and hair form one action. Do not splice or mirror. Format 3 executes a fixed completed pose: preserve weight, shoulder-ribcage-pelvis offsets and tension before local details. Crop for the shot without re-inventing legs, straightening or equalizing weight. Format 2 retains evidenced pose and native crop without new unseen anatomy.
For format 3, pose performance takes priority over flat, completely unobstructed clothing. Preserve real garment design and base fit while allowing natural folds, local compression, tilted hems and moderate occlusion; do not change the core pose merely to reveal every detail. Format 2 may use minimal hand or strand adjustments preserving its core action, otherwise skip it.
Pocket insertion still requires real usable Image-3 bottom pockets; skirt pockets start unconfirmed. Never add pockets or substitute top pockets. Carrying uses Image 3's same bag with real strap/grip relationships, not the action reference's prop styling. Skip a pose that cannot work without a missing essential prop.
For format 3, reuse a reachable Image-4 support or add only the necessary scene-compatible wall, table edge or chair. Specify contact height, loading, perspective and contact shadows, then freeze the layout across the batch. Format 2 still requires an existing scene support. A white backdrop is not itself a solid wall. Locomotion needs actual available space.
Image 4 continues to define environment, light and color; support additions are limited to format-3 physical needs and do not import the action-source setting. Static hairstyle comes from appearance references; cards govern strand motion and contacts. Keep required support, grip and grounding.
For back-facing format-3 cards, preserve the natural head-neck-shoulder-ribcage relationship and fixed lower body while retaining the back-view duty; do not add a waist twist to show the face. Format 2 retains the 45-degree head-yaw cap relative to the thorax; the limit is not a target. Avoid combined extreme side bending, extension and twisting.
"#.into()
    }
}
fn render_modules(resolved: &Resolved, lang: &str) -> Result<Vec<(String, String)>, String> {
    let mut result = vec![];
    let complete = resolved.cards.iter().any(resource_current::is_complete_action);
    let inherited = text(
        &resolved.base_manifest["source_architecture_contract"],
        "architecture",
    ) == ARCHITECTURE;
    for name in MODULES {
        let key = format!("source/modules/{lang}/{name}");
        let mut body = resolved
            .base_modules
            .get(&key)
            .cloned()
            .ok_or("缺少基础模块。")?;
        if name == "40-shot-and-rotation.md" {
            body = render_queues(resolved, lang);
        }
        if name == "50-action-compatibility.md" && !inherited {
            body = compatibility(lang);
        }
        if name == "60-action-cards.md" {
            body = if lang == "zh-CN" {
                "## 本次所选结构化动作池\n以下事实仅由当前卡片结构化字段生成；每卡保持完整动作组合。\n".into()
            } else {
                "## Selected structured action pool\nThese facts are rendered only from current structured fields; preserve each intact action combination.\n".into()
            };
            for card in &resolved.cards {
                body.push_str(&format!(
                    "\n### {} — {}\n",
                    text(card, "id"),
                    text(&card["title"], lang)
                ));
                body.push_str(&resource_current::render_action(card, lang)?);
                body.push_str(&format!("\nQuota/condition flags: {}\n", card["flags"]));
            }
        }
        if complete && name == "50-action-compatibility.md" && !body.contains("格式3完整动作执行优先规则") && !body.contains("Format-3 complete-pose execution priority") {
            body.push_str(if lang == "zh-CN" {
                "\n### 格式3完整动作执行优先规则\n格式3卡执行制卡时已确定的完整姿态，先保持承重、肩胸骨盆错位和松紧，再处理局部；按机位裁切，不重新猜腿脚、不扶正或均分承重。姿态与表现力优先于衣服的平整和无遮挡；商品设计及基础版型保持准确，允许自然褶皱、局部压缩、下摆倾斜和适量遮挡。必要时增加与图4协调的最少支撑，明确接触点、高度、透视与接触阴影，并冻结全批支撑布局。不得只因需要支撑或自然遮挡而换卡；真实口袋和持物条件仍须成立。这些权限仅作用于格式3卡，格式2保留原证据边界。\n"
            } else {
                "\n### Format-3 complete-pose execution priority\nExecute the one fixed completed pose. Preserve weight transfer, shoulder-ribcage-pelvis offsets and tension before local detail; crop for the shot without re-inventing legs, straightening or equalizing weight. Pose performance takes priority over perfectly flat, unobstructed clothing; preserve actual garment design and base fit while allowing natural folds, local compression, tilted hems and moderate occlusion. Add only the necessary Image-4-compatible support, specifying contact points, height, perspective and contact shadows, then freeze its layout across the batch. Support needs or natural occlusion alone do not justify skipping this card; real pockets and prop contacts still must exist. These permissions apply only to format 3; format 2 retains its evidence boundaries.\n"
            });
        }
        if name == "38-fit-resolution.md" {
            body.push_str(&format!(
                "\n\n{}: {} / revision {}\n{}\n",
                if lang == "zh-CN" {
                    "本次版型卡"
                } else {
                    "Embedded fit card"
                },
                text(&resolved.fit["title"], lang),
                resolved.fit["revision"],
                text(&resolved.fit["fit"]["structural_constraints"], lang)
            ));
            for field in [
                "hem_landmark",
                "shoulder_placement",
                "sleeve_volume",
                "sleeve_endpoint",
                "body_ease",
            ] {
                body.push_str(&format!(
                    "- {field}: {}\n",
                    text(&resolved.fit["fit"]["features"][field], lang)
                ));
            }
            // Structured scope/evidence accompanies the top geometry; optional trousers render below.
            // The creation request is migration input, never another source of prompt prose.
            let mut has_context = false;
            for (field, label_zh, label_en) in [
                ("applicability", "适用范围", "Applicability"),
                (
                    "evidence_scope",
                    "可见证据与限制",
                    "Visible evidence and limitations",
                ),
            ] {
                let value = text(&resolved.fit["fit"][field], lang).trim();
                if !value.is_empty() {
                    has_context = true;
                    body.push_str(&format!(
                        "\n{}: {value}\n",
                        if lang == "zh-CN" { label_zh } else { label_en }
                    ));
                }
            }
            if has_context {
                body.push_str(if lang == "zh-CN" {
                    "\n先按本卡适用范围核对图2商品的真实品类与构造。当前商品不满足适用范围、无法确认关键适用条件，或目标版型与图2领口、开合、口袋、肩袖等真实结构不兼容时，只输出一句具体错误并要求换用兼容版型卡，然后停止；不得为套用本卡改款或强加结构。五个 features 字段是唯一版型几何目标，适用范围和证据限制只约束这些目标的使用，不另造一份版型。参考动作的具体鼓包和褶皱随动作变化，但五字段确定的整体宽大、宽松或贴身程度必须保持；未知背部设计与精确尺寸不编造，同一衣服的整体松紧量级沿真实结构连续保持。图2构造不授权把版型目标统一改成合身。\n"
                } else {
                    "\nFirst compare Image 2's actual garment category and construction against this card's applicability. If the product is outside that scope, a necessary applicability condition cannot be established, or the fit target conflicts with Image 2's real collar, closure, pockets, shoulder/sleeve construction or other structure, output one specific error asking for a compatible fit card and stop. Never redesign the product or impose new construction to force this card to fit. The five features fields are the sole geometric fit targets; applicability and evidence limitations constrain their use rather than defining another fit. Specific pose-induced bulges and folds may change, but preserve the overall oversized, relaxed or close-fitting intensity established by the five fields. Do not invent unseen back designs or precise measurements; continue the same garment's overall fit intensity through its real construction. Image 2 construction does not authorize normalizing every fit target to regular fit.\n"
                });
            }
        }
        if name == "38-fit-resolution.md" && resolved.fit["fit"].get("companion_trousers").is_some() {
            body = body.replace("五个 features 字段是唯一版型几何目标", "五个 features 字段是上衣的唯一版型几何目标")
                .replace("The five features fields are the sole geometric fit targets", "The five features fields are the sole geometric fit targets for the top");
            body.push_str(&resource_current::render_companion_trousers(&resolved.fit, lang)?);
        }
        if !inherited && !complete && (name == "70-camera-and-realism.md" || name == "80-output-contract.md") {
            body = body
                .replace("knee-up/full-body", "half-body/knee-up/full-body")
                .replace("knee-up views", "half-body/knee-up views")
                .replace(
                    "turning knee-up into full body",
                    "expanding native half-body to knee-up or full body",
                )
                .replace("膝上/全身", "半身/膝上/全身")
                .replace("膝上变全身", "原生半身被扩成膝上或全身")
                .replace(
                    "不能裁头、漏脚或把膝上改全身",
                    "不能裁头、漏掉原生全身机位必需的脚，不能把原生半身扩成膝上或全身",
                )
                .replace("膝上只检查可见人体比例", "半身／膝上只检查可见人体比例");
            if lang == "zh-CN" {
                body.push_str("\n01—05 的最终景别严格随卡片原生半身／膝上，不能为统一裁切补全不可见肢体。半身仅描述已知可见部位，膝上不显示膝下或脚；全身只来自原生全身卡。\n");
            } else {
                body.push_str("\nFor 01–05, final framing follows the card's native half-body/knee-up extent exactly. Never complete unseen anatomy to unify cropping. Describe only evidenced visible regions for half-body; knee-up excludes lower legs/feet; full-body shots require native full-body cards.\n");
            }
        }
        if name == "90-self-check.md" && !inherited && !complete {
            body = body
                .replace("五张不同H/T", "五张不同的正向原生半身／膝上卡")
                .replace("不同B", "不同背面卡")
                .replace("清晰F", "可读原生全身卡")
                .replace(
                    "five distinct H/T cards",
                    "five distinct front native half-body/knee-up cards",
                )
                .replace("distinct B cards", "distinct back cards")
                .replace(
                    "distinct front-readable F cards",
                    "distinct front-readable native full-body cards",
                );
            body.push_str(if lang=="zh-CN"{"\n检查全部动作来自本次所选池；无旧长描述、泛化场景偏好、静态发型或参考道具款式夹带；未知肢体未被补造；半身未被扩为膝上，卡片组合未被拆散。\n"}else{"\nVerify that every action belongs to this selected pool, with no legacy long description, generic setting preference, static hairstyle or reference-prop styling imported. Unknown limbs stay unknown; half-body is never expanded to knee-up, and each card remains an intact combination.\n"});
        }
        if name == "90-self-check.md" && !inherited {
            body.push_str(&output_format(lang));
        }
        result.push((name.into(), format!("{}\n", body.trim())));
    }
    Ok(result)
}
fn render_package(
    stage: &Path,
    resolved: &Resolved,
    version: &str,
    previous: Option<&Value>,
    preserve_rule_inputs: bool,
) -> Result<Value, String> {
    let recipe = &resolved.recipe;
    let recipe_id = text(recipe, "id");
    let now = timestamp();
    let parent_version = if stage.join("manifest.json").exists()
        && previous.is_some_and(|p| text(p, "version") == version)
    {
        text(&read_json(&stage.join("manifest.json"))?, "parent_version").to_owned()
    } else {
        text(recipe, "base_version").to_owned()
    };
    let selected_base = text(recipe, "base_version");
    let mut assembly = json!({"schema_version":4,"resource_type":"prompt_source_package","architecture":ARCHITECTURE,"prompt_id":BASE_ID,"version":version,"parent_version":BASE_VERSION,"modular_state":"canonical","source_language":"zh-CN","synced_languages":["en-US"],"canonical_authorization":{"state":"approved","scope":"User-authorized current-resource fusion draft"},"ordered_modules":{},"module_sources":{},"composition_id":recipe_id,"builder":"yuancipu::composition::build_composition","output_policy":{"emit_aspect_ratio":false,"emit_pixel_dimensions":false,"emit_resolution":false,"emit_fixed_orientation":false},"header":{}});
    assembly["parent_version"] = json!(&parent_version);
    assembly["rule_revision"] = resolved.rule_pack["rule_revision"].clone();
    let mut module_map =
        json!({"schema_version":4,"prompt_id":BASE_ID,"version":version,"modules":[]});
    let mut artifacts = json!({});
    let mut texts = BTreeMap::new();
    let mut diff_modules = vec![];
    for lang in LANGUAGES {
        let modules = render_modules(resolved, lang)?;
        let header = format!(
            "# {BASE_ID}@{version}#{lang}\n\nLifecycle: draft\nBATCH_VARIATION_CODE: {}\nFIT_REFERENCE: {}#revision-{}\nCOMPOSITION: {recipe_id}\n\n",
            text(recipe, "variation_code"),
            text(&resolved.fit, "id"),
            resolved.fit["revision"]
        );
        assembly["header"][lang] = json!(header);
        let mut body = header;
        let mut ordered = vec![];
        for (name, content) in modules {
            let relative = format!("source/modules/{lang}/{name}");
            ordered.push(relative.clone());
            write_bytes(&stage.join(&relative), content.as_bytes())?;
            // Finalization consumes the user's rule files as immutable inputs.
            // Only generated module/prompt files are normalized; changing source line endings here
            // would invalidate the just-recorded input fingerprint.
            if !preserve_rule_inputs && !generated_resource_module(&name) {
                let rules = if name == "38-fit-resolution.md" {
                    legacy_fit_rules(&content, lang)?
                } else {
                    content.clone()
                };
                write_bytes(
                    &stage.join(format!("source/rules/{lang}/{name}")),
                    rules.as_bytes(),
                )?;
            }
            body.push_str(&content);
            body.push('\n');
            assembly["module_sources"][&name] = if generated_resource_module(&name) {
                json!({"kind":"current_resource_generated","editable":false})
            } else {
                json!({"kind":"rule_template","editable":false,"editable_source":format!("source/rules/{{language}}/{name}")})
            };
            let entries = module_map["modules"].as_array_mut().unwrap();
            let index = if let Some(index) = entries.iter().position(|v| text(v, "name") == name) {
                index
            } else {
                entries.push(json!({"name":name}));
                entries.len() - 1
            };
            entries[index][lang] =
                json!({"byte_length":content.len(),"sha256":bytes_hash(content.as_bytes())});
            let base = resolved
                .base_modules
                .get(&relative)
                .map(String::as_str)
                .unwrap_or("");
            diff_modules.push(json!({"language":lang,"module":name,"change":if content.trim()==base.trim(){"preserved"}else{"replaced_or_adapted"},"base_hash":bytes_hash(base.as_bytes()),"result_hash":bytes_hash(content.as_bytes())}));
        }
        assembly["ordered_modules"][lang] = json!(ordered);
        let file = format!("prompt.{lang}.md");
        write_bytes(&stage.join(&file), body.as_bytes())?;
        artifacts[lang] =
            json!({"path":file,"sha256":bytes_hash(body.as_bytes()),"byte_length":body.len()});
        texts.insert(lang.to_string(), body);
    }
    let mut manifest = resolved.base_manifest.clone();
    manifest["version"] = json!(version);
    manifest["parent_version"] = json!(&parent_version);
    manifest["status"] = json!("draft");
    manifest["created_at"] = json!(&now[..10]);
    manifest["title"] = json!({"zh-CN":format!("{} · 融合草稿",text(recipe,"name")),"en-US":format!("{} · Fusion draft",text(recipe,"name"))});
    manifest["output_contract"]["shot_map"]["01-05"] =
        json!("native half-body or knee-up per selected card; never complete unseen anatomy");
    let current_contract = json!({"resource_schema_version":2,"action_card_ids":resolved.report["expanded_ids"],"action_set_ids":recipe["action_set_ids"],"selection_mode":"replace_candidate_pool","pose_expression_gaze_and_hair_state_bound_per_card":true,"H_limited_completion_to_knee_up_allowed":false,"unseen_limb_completion_allowed":false});
    for (key, value) in current_contract.as_object().unwrap() {
        manifest["controlled_action_contract"][key] = value.clone();
    }
    if resolved.cards.iter().any(resource_current::is_complete_action) {
        manifest["controlled_action_contract"]["resource_schema_version"] = json!(3);
        manifest["controlled_action_contract"]["complete_pose_policy"] = json!("fixed_at_card_creation_v1");
        manifest["controlled_action_contract"]["completed_action_card_ids"] = json!(resolved.cards.iter().filter(|c| resource_current::is_complete_action(c)).map(|c| c["id"].clone()).collect::<Vec<_>>());
        manifest["controlled_action_contract"]["card_creation_inference_allowed"] = json!(true);
        manifest["controlled_action_contract"]["runtime_new_pose_inference_allowed"] = json!(false);
        manifest["controlled_action_contract"]["pose_performance_priority"] = json!("format3_only_preserve_product_design_and_base_fit");
        manifest["controlled_action_contract"]["scene_compatible_required_support_allowed"] = json!(true);
        manifest["output_contract"]["shot_map"]["01-05"] = json!("crop fixed format-3 complete poses at half-body/knee-up; preserve format-2 native crop");
    }
    manifest["variation_rotation_contract"] = json!({"allowed_codes":"V01-V28","deterministic_and_reproducible":"candidate_order_only","selection_basis":"complete_selected_pool_queues_and_actual_selected_card_successors","pool_lengths":"resolved_at_build","visual_judgment_stability":"not_assessed","pseudo_random_fallback_allowed":false});
    manifest["fit_card_contract"]["kind"] = json!("current_stable_id_revision");
    manifest["fit_card_contract"]["selected_fit_id"] = resolved.fit["id"].clone();
    manifest["fit_card_contract"]["selected_fit_kind"] = resolved.fit["fit"]["kind"].clone();
    let companion_enabled = resolved.fit["fit"].get("companion_trousers").is_some();
    manifest["fit_card_contract"]["companion_trousers_enabled"] = json!(companion_enabled);
    manifest["fit_card_contract"]["companion_trousers_scope"] = if companion_enabled {
        json!(["leg_volume", "hem_landmark"])
    } else { json!([]) };
    manifest["fit_card_contract"]["reference_based_card_status"] =
        json!(if text(&resolved.fit["fit"], "kind") == "reference_fit" {
            "selected_current_reference_fit"
        } else {
            "reference_fit_not_selected"
        });
    manifest["source_architecture_contract"] = json!({"architecture":ARCHITECTURE,"modular_state":"canonical","complete_prompt_authority":"structured_current_resources_and_selected_base_rules","direct_user_edits_enter_pending_change_set":false,"builder":"yuancipu::composition::build_composition","resource_lock":"source/resource-lock.json","composition_id":recipe_id,"resource_interface_reference":{"prompt_id":BASE_ID,"version":BASE_VERSION,"resource_schema_version":manifest["controlled_action_contract"]["resource_schema_version"]},"iteration_protocol":"current_resources_v1"});
    manifest["content_hashes"] = json!({"prompt.zh-CN.md":artifacts["zh-CN"]["sha256"],"prompt.en-US.md":artifacts["en-US"]["sha256"]});
    manifest["change_summary"] = json!(
        "Replace the action pool with selected structured resources; preserve native half-body/knee-up evidence and four-image product rules."
    );
    manifest["initial_evaluation_evidence_status"] = json!("untested");
    manifest["resource_selection"] = recipe.clone();
    manifest["resource_standard"] = resolved.report["resource_standard"].clone();
    manifest["fusion"] = json!({"composition_id":recipe_id,"base_prompt_reference":format!("{BASE_ID}@{selected_base}#zh-CN"),"base_prompt_references":[format!("{BASE_ID}@{selected_base}#zh-CN"),format!("{BASE_ID}@{selected_base}#en-US")],"dependency_fingerprint":resolved.report["fingerprint"],"previous_artifact_reference":previous.map(|p|format!("{}@{}#zh-CN",text(p,"prompt_id"),text(p,"version"))),"previous_artifact_references":previous.map(|p|LANGUAGES.iter().map(|lang|format!("{}@{}#{lang}",text(p,"prompt_id"),text(p,"version"))).collect::<Vec<_>>()).unwrap_or_default()});
    manifest["iteration_record"] = json!({"reason":format!("依据组合方案「{}」中用户已确认的资源选择与统一资源规范，生成双语融合草稿。",text(recipe,"name")),"solved_issues":["所选结构化资源替换原动作池，动作段落不再编译旧长描述。","01—05 按动作卡原生半身／膝上取景，不补造不可见肢体。","记录本次资源修订、内容摘要、来源与构建结果，资源更新后仅主动重建。"],"remaining_issues":["尚未运行本融合版本的实际生图与重复稳定性评估。","商品、口袋、支撑、移动空间、道具和遮挡仍需运行时按四图判断。","搭配卡与图3的输入关系仍暂缓，不能由编译器自行猜测。"],"compatibility":"以8.0.0四图九机位为基础；所选动作池完全替换原池，原生半身不再扩展到膝上。","decision_record":"docs/RESOURCE_COMPOSITION_IMPLEMENTATION_PLAN.md"});
    if resolved.cards.iter().any(resource_current::is_complete_action) {
        manifest["change_summary"] = json!("Format-3 cards execute a pose completed once at card creation; legacy format-2 cards retain evidence boundaries. Historical prompts are unchanged.");
        let contract = manifest["controlled_action_contract"].as_object_mut().ok_or("动作合同不是对象。")?;
        for key in ["action_set_reference", "b07_action_card_reference", "inherited_main_action_cards", "dedicated_back_action_cards", "new_back_cards_from_user_references", "retained_distinct_5_1_back_cards", "only_b07_semantics_changed_from_parent"] { contract.remove(key); }
        contract.insert("back_head_yaw_limit_scope".into(), json!("format2_only"));
        contract.insert("native_framing_limits_scope".into(), json!("format2_only"));
        manifest["controlled_action_contract"]["legacy_limits_scope"] = json!("format2_only; unseen_limb_completion_allowed=false refers to runtime invention, not the fixed format3 pose");
        manifest["iteration_record"] = json!({"reason":"落实用户确认的完整动作卡试点：删除新卡原生景别与可见范围，以整体姿态和表现状态补齐并固定一套动作。","solved_issues":["新格式卡不再受原图裁切字段限制，整体姿态、下半身和身体松紧参与双语编译。","补全在制卡时完成并记录依据，运行时执行固定姿态；旧格式卡保持原证据边界。","新增格式3动作表现优先及协调支撑规则，并记录当前资源依赖。"],"remaining_issues":["完整四图流程的生图效果与重复稳定性尚未评估。","保留商品结构和基础版型；口袋、持物和实际空间仍须依据输入验证。","四卡试点确认前不批量迁移其余动作卡。"],"compatibility":"新格式3与旧格式2按各自语义共存；历史Prompt正文保持原样。","decision_record":"docs/ACTION_CARD_COMPLETE_POSE_PILOT.md"});
    }
    if text(&resolved.fit["fit"], "kind") == "reference_fit" {
        manifest["iteration_record"]["solved_issues"]
            .as_array_mut()
            .expect("iteration solved_issues is an array")
            .push(json!(format!(
                "所选参考版型「{}」（{}）的五项版型字段与适用范围、可见证据及限制由同一卡片生成双语版型模块；图2兼容性仍需运行时判断，尚未经过实际生图验证。",
                text(&resolved.fit["title"], "zh-CN"),
                text(&resolved.fit, "id")
            )));
        manifest["iteration_record"]["supplemental_decision_records"] =
            json!(["docs/RESOURCE_CREATION_AND_FIT_V1_IMPLEMENTATION.md"]);
    }
    if !resolved.rule_pack.is_null() {
        manifest["consistency_contract"]["head_to_body_ratio"] =
            json!("natural adult proportions; no mandatory head count");
        manifest["consistency_contract"]["crown_to_crotch_vs_crotch_to_soles_ratio"] =
            json!("natural adult torso and limb proportions; no fixed 4:6");
        manifest["consistency_contract"]
            ["slender_waist_long_legs_and_natural_head_scale_required"] = json!(false);
        manifest["consistency_contract"]["natural_adult_shoulders_ribcage_torso_required"] =
            json!(true);
        manifest["fit_card_contract"]["reference_fit_intensity_preserved"] = json!(true);
        manifest["fit_card_contract"]["pose_changes_local_folds_not_fit_intensity"] = json!(true);
        manifest["product_and_look_contract"]
            ["separating_two_way_zipper_sliders_same_retained_half"] = json!(true);
        manifest["output_contract"]["required_execution_anchors"] = json!([
            "visible_fit_intensity_and_geometry",
            "natural_adult_shoulders_ribcage_torso",
            "visible_resolved_closure_and_slider_attachment"
        ]);
        manifest["source_architecture_contract"]["maintenance_rule_config"] =
            json!("config/tops-fusion-rules.json");
        manifest["source_architecture_contract"]["rule_revision"] =
            resolved.rule_pack["rule_revision"].clone();
        if !resolved.cards.iter().any(resource_current::is_complete_action) {
        manifest["change_summary"] = json!("Preserve reference fit intensity, resolve separating two-way zipper attachment, and transmit natural adult physique in each output.");
        manifest["iteration_record"]["reason"] = resolved.rule_pack["reason"].clone();
        manifest["iteration_record"]["solved_issues"] = resolved.rule_pack["solved_issues"].clone();
        manifest["iteration_record"]["remaining_issues"] =
            resolved.rule_pack["remaining_issues"].clone();
        manifest["iteration_record"]["decision_record"] =
            json!("docs/TOPS_8_1_2_IMPLEMENTATION_RECORD.md");
        }
        manifest["iteration_record"]["selected_fit_revision"] = resolved.fit["revision"].clone();
    }
    let build_id = unique("BUILD");
    let report = json!({"schema_version":4,"resource_type":"generated_artifacts","architecture":ARCHITECTURE,"prompt_id":BASE_ID,"version":version,"build_id":build_id,"generated_at":now,"builder_version":"1.1.0","rule_revision":resolved.rule_pack["rule_revision"],"compiler_hash":resolved.report["compiler_hash"],"validation_state":"passed","direct_edit_detected":false,"blockers":[],"warnings":resolved.report["warnings"],"fingerprint":resolved.report["fingerprint"],"artifacts":artifacts,"baseline_comparison":{"mode":"structured_fusion_assembly","state":"exact"},"base_hashes":resolved.report["base_hashes"],"checks":{"structured_fields_only":true,"per_card_pose_policy":true,"static_nine_shot_solution":true,"bilingual_fields_present":true,"visual_validation":"not_assessed"}});
    write_json(&stage.join("manifest.json"), &manifest)?;
    write_json(&stage.join("source/assembly.json"), &assembly)?;
    write_json(&stage.join("source/module-map.json"), &module_map)?;
    write_json(&stage.join("source/generated-artifacts.json"), &report)?;
    write_json(&stage.join("source/build-report.json"), &resolved.report)?;
    write_json(
        &stage.join("source/resource-lock.json"),
        &json!({"schema_version":4,"prompt_id":BASE_ID,"version":version,"architecture":ARCHITECTURE,"resource_type":"current_resource_dependency_lock","fingerprint":resolved.report["fingerprint"],"dependencies":resolved.report["dependencies"],"expanded_ids":resolved.report["expanded_ids"],"resource_standard":resolved.report["resource_standard"],"history_policy":"record_at_build_without_requiring_old_resource_snapshots"}),
    )?;
    write_json(&stage.join("source/composition.json"), recipe)?;
    write_json(
        &stage.join("source/sources.json"),
        &json!({"prompt_id":BASE_ID,"version":version,"base_reference":format!("{BASE_ID}@{selected_base}#zh-CN"),"base_references":[format!("{BASE_ID}@{selected_base}#zh-CN"),format!("{BASE_ID}@{selected_base}#en-US")],"base_hashes":resolved.report["base_hashes"],"selection_sources":resolved.report["selection_sources"],"dependencies":resolved.report["dependencies"],"fit_source":{"id":resolved.fit["id"],"revision":resolved.fit["revision"],"content_hash":resource_current::hash(&resolved.fit),"origin_reference":resolved.fit["origin_reference"],"source_asset_references":resolved.fit["source_asset_references"]},"resources":resolved.cards.iter().map(|c|json!({"id":c["id"],"revision":c["revision"],"content_hash":resource_current::hash(c),"origin_reference":c["origin_reference"],"source_asset_references":c["source_asset_references"]})).collect::<Vec<_>>()}),
    )?;
    write_json(
        &stage.join("source/diff.json"),
        &json!({"prompt_id":BASE_ID,"version":version,"base_reference":format!("{BASE_ID}@{selected_base}#zh-CN"),"base_references":[format!("{BASE_ID}@{selected_base}#zh-CN"),format!("{BASE_ID}@{selected_base}#en-US")],"modules":diff_modules,"resource_changes":resolved.report["changes"],"behavior_changes":manifest["iteration_record"]["solved_issues"]}),
    )?;
    write_json(
        &stage.join("source/bilingual-review.json"),
        &json!({"prompt_id":BASE_ID,"version":version,"languages":LANGUAGES,"state":"structured_field_pairing_checked","semantic_review":"resource_maintenance_responsibility","visual_evidence":"not_assessed"}),
    )?;
    write_bytes(&stage.join("source/README.md"),b"# Current-resource fusion source\n\nRebuild through the composition workbench. Resource locks record the build inputs; old artifacts remain readable without historical resource snapshots. Edit bilingual source/rules only, then run finalize_iteration. Generated source/modules and complete prompts are read-only. Every new version resolves current resource content.\n")?;
    // Verify the exact staged bytes and ordered reconstruction before transaction registration.
    for lang in LANGUAGES {
        let mut rebuilt = text(&assembly["header"], lang).to_owned();
        for relative in assembly["ordered_modules"][lang].as_array().unwrap() {
            rebuilt.push_str(
                &fs::read_to_string(stage.join(relative.as_str().unwrap()))
                    .map_err(|e| e.to_string())?,
            );
            rebuilt.push('\n');
        }
        let body = texts.get(lang).unwrap();
        if &rebuilt != body || bytes_hash(body.as_bytes()) != text(&artifacts[lang], "sha256") {
            return Err("融合模块重组与完整双语文件不一致。".into());
        }
    }
    Ok(
        json!({"parent_version":parent_version,"report":report,"text_zh":texts["zh-CN"],"text_en":texts["en-US"]}),
    )
}

#[tauri::command]
pub fn build_composition(repository_path: String, recipe: Value) -> Result<Value, String> {
    let root = repo(&repository_path)?;
    // First pass may be slow; do not hold the shared write lock while reading/rendering candidates.
    let mut input = recipe.clone();
    if text(&input, "id").is_empty() {
        input["id"] = json!(unique("CMP"));
    }
    let resolved = resolve(&root, &input)?;
    if resolved.report["valid"] != true {
        return Err(format!("组合不能构建：{}", resolved.report["errors"]));
    }
    let _guard = resource_current::lock_repository(&root)?;
    recover_transactions(&root)?;
    let current = recipe_current(&root, text(&resolved.recipe, "id"))?;
    check_edit(&recipe, current.as_ref())?;
    let checked = resolve(&root, &input)?;
    if checked.report["fingerprint"] != resolved.report["fingerprint"] {
        return Err("检查期间资源、动作集或基础规则已变化，请重新检查和构建。".into());
    }
    let registry_path = root.join("registry.json");
    let registry_original = fs::read(&registry_path).map_err(|e| e.to_string())?;
    let mut registry = read_json(&registry_path)?;
    let previous = current.as_ref().and_then(|r| r.get("last_build")).cloned();
    let version = choose_version(
        &root,
        &registry,
        previous.as_ref(),
        text(&resolved.recipe, "id"),
        text(&resolved.recipe, "base_version"),
    )?;
    let version_relative = format!("prompts/{BASE_ID}/versions/{version}");
    let mut saved = resolved.recipe.clone();
    carry_history(&mut saved, current.as_ref());
    let mut transaction = Transaction::new(&root)?;
    let staged_version = transaction.stage.join("version");
    let old_version = safe_join(&root, &version_relative)?;
    let old_version_hash = tree_hash(&old_version)?;
    if old_version.exists() {
        copy_tree(&old_version, &staged_version)?;
    } else {
        fs::create_dir_all(&staged_version).map_err(|e| e.to_string())?;
    }
    let package = render_package(
        &staged_version,
        &resolved,
        &version,
        previous.as_ref(),
        false,
    )?;
    saved["last_build"] = json!({"prompt_id":BASE_ID,"version":version,"path":version_relative,"fingerprint":resolved.report["fingerprint"],"dependencies":resolved.report["dependencies"],"expanded_ids":resolved.report["expanded_ids"],"built_at":timestamp(),"artifact_hashes":package["report"]["artifacts"]});
    let family = registry["prompt_families"]
        .as_array_mut()
        .and_then(|a| a.iter_mut().find(|f| text(f, "prompt_id") == BASE_ID))
        .ok_or("未登记基础家族。")?;
    let versions = family["versions"]
        .as_array_mut()
        .ok_or("家族版本列表无效。")?;
    let entry = json!({"version":version,"status":"draft","created_at":&timestamp()[..10],"path":version_relative,"manifest":format!("{version_relative}/manifest.json"),"composition_id":saved["id"]});
    if let Some(old) = versions.iter_mut().find(|v| text(v, "version") == version) {
        *old = entry;
    } else {
        versions.push(entry);
    }
    family["latest_draft"] = json!(version);
    register_recipe(&mut registry, &saved)?;
    let changelog_relative = format!("prompts/{BASE_ID}/CHANGELOG.md");
    let changelog_path = safe_join(&root, &changelog_relative)?;
    let changelog_original = fs::read(&changelog_path).map_err(|e| e.to_string())?;
    let changelog = String::from_utf8(changelog_original.clone()).map_err(|e| e.to_string())?;
    let marker = format!("<!-- composition:{}@{} -->", text(&saved, "id"), version);
    let end_marker = format!("<!-- /composition:{}@{} -->", text(&saved, "id"), version);
    let parent_version = text(&package, "parent_version");
    let entry = format!(
        "{marker}\n## [{version}] — {}\n\n- Lifecycle: draft; Parent version: {parent_version}; Evidence: untested.\n- 组合 {}：{}。所选结构化资源替换原动作池；01—05保持原生半身／膝上，不补造不可见肢体。\n- 保留四图职责、商品构造优先级、九段独立输出及不输出画幅／尺寸／分辨率规则。\n- Compatibility: selected candidate pool replaces the base pool; native half-body evidence is no longer extended to knee-up. Physical compatibility still requires runtime four-image inspection.\n- 维护规则：{}；构建只验证结构与双语传递，视觉改善仍待实测。\n- 本次依赖摘要：{}。仅未发布且未关联Run的当前融合草稿允许原地重建。\n{end_marker}\n",
        &timestamp()[..10],
        text(&saved, "id"),
        text(&saved, "name"),
        text(&resolved.rule_pack, "rule_revision"),
        text(&resolved.report, "fingerprint")
    );
    let entry = if resolved.cards.iter().any(resource_current::is_complete_action) {
        entry.replace("01—05保持原生半身／膝上，不补造不可见肢体。", "格式3按制卡时固定完整姿态执行并裁切，格式2保持原生证据边界。")
            .replace("native half-body evidence is no longer extended to knee-up.", "format-3 completed poses can be cropped for the shot; format-2 cards retain their native evidence boundaries.")
    } else { entry };
    let new_changelog =
        if let (Some(start), Some(end)) = (changelog.find(&marker), changelog.find(&end_marker)) {
            format!(
                "{}{}{}",
                &changelog[..start],
                entry,
                &changelog[end + end_marker.len()..]
            )
        } else {
            format!("{entry}\n{changelog}")
        };
    transaction.add_staged_expected(&version_relative, &staged_version, old_version_hash)?;
    transaction.add_file_expected(
        &changelog_relative,
        new_changelog.as_bytes(),
        Some(bytes_hash(&changelog_original)),
    )?;
    transaction.add_file(
        &format!("compositions/{}.json", text(&saved, "id")),
        &json_bytes(&saved)?,
    )?;
    transaction.add_file_expected(
        "registry.json",
        &json_bytes(&registry)?,
        Some(bytes_hash(&registry_original)),
    )?;
    // Resources are still locked; reject non-cooperating edits to base files before committing.
    if resolve(&root, &input)?.report["fingerprint"] != resolved.report["fingerprint"] {
        return Err("构建期间输入已改变，未登记候选版本。".into());
    }
    let current_registry = read_json(&registry_path)?;
    if choose_version(
        &root,
        &current_registry,
        previous.as_ref(),
        text(&saved, "id"),
        text(&resolved.recipe, "base_version"),
    )? != version
    {
        return Err(
            "构建期间目标已发布、关联Run或版本号被占用；本次未覆盖，请重新构建以分配新草稿。"
                .into(),
        );
    }
    transaction.commit()?;
    Ok(
        json!({"recipe_id":saved["id"],"prompt_id":BASE_ID,"version":version,"prompt_references":[format!("{BASE_ID}@{version}#zh-CN"),format!("{BASE_ID}@{version}#en-US")],"text_zh":package["text_zh"],"text_en":package["text_en"],"path":root.join(&version_relative).to_string_lossy(),"report":package["report"],"recipe":saved}),
    )
}
fn choose_version(
    root: &Path,
    registry: &Value,
    previous: Option<&Value>,
    recipe_id: &str,
    base_version: &str,
) -> Result<String, String> {
    semantic_version(base_version)?;
    if let Some(previous) = previous {
        let version = text(previous, "version");
        if !version.is_empty() && text(previous, "prompt_id") == BASE_ID {
            let path = safe_join(
                root,
                &format!("prompts/{BASE_ID}/versions/{version}/manifest.json"),
            )?;
            let manifest = read_json(&path)?;
            let prefix = format!("{BASE_ID}@{version}#");
            let registry_link = registry["evaluation_runs"].as_array().is_some_and(|a| {
                a.iter()
                    .any(|r| text(r, "prompt_reference").starts_with(&prefix))
            });
            // Include unregistered run directories: an imported Run must also freeze its artifact.
            let mut run_link = registry_link;
            let runs = root.join("evaluations/runs");
            if runs.is_dir() {
                for entry in fs::read_dir(&runs).map_err(|e| e.to_string())? {
                    let entry = entry.map_err(|e| e.to_string())?;
                    if !entry.file_type().map_err(|e| e.to_string())?.is_dir() {
                        continue;
                    }
                    for file in ["run.json", "manifest.json"] {
                        let path = entry.path().join(file);
                        if path.exists() {
                            let run = read_json(&path)?;
                            if text(&run, "prompt_reference").starts_with(&prefix) {
                                run_link = true;
                            }
                        }
                    }
                }
            }
            if registry["prompt_families"]
                .as_array()
                .and_then(|a| a.iter().find(|f| text(f, "prompt_id") == BASE_ID))
                .and_then(|f| f["versions"].as_array())
                .is_some_and(|a| {
                    a.iter()
                        .any(|v| text(v, "version") == version && text(v, "status") == "draft")
                })
                && text(&manifest, "status") == "draft"
                && text(&manifest["fusion"], "composition_id") == recipe_id
                && text(&manifest["source_architecture_contract"], "architecture") == ARCHITECTURE
                && !run_link
                && version != base_version
                && text(&manifest, "parent_version") == base_version
            {
                return Ok(version.into());
            }
        }
    }
    let family = registry["prompt_families"]
        .as_array()
        .and_then(|a| a.iter().find(|f| text(f, "prompt_id") == BASE_ID))
        .ok_or("未登记基础家族。")?;
    let parts: Vec<u64> = base_version
        .split('.')
        .map(|v| v.parse().unwrap())
        .collect();
    let (major, minor, mut patch) = if base_version == BASE_VERSION {
        (8, 1, 0)
    } else {
        (
            parts[0],
            parts[1],
            parts[2].checked_add(1).ok_or("无法增加版本号。")?,
        )
    };
    let mut attempts = 0;
    loop {
        let candidate = format!("{major}.{minor}.{patch}");
        let registered = family["versions"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| text(v, "version") == candidate));
        if !registered
            && !root
                .join(format!("prompts/{BASE_ID}/versions/{candidate}"))
                .exists()
        {
            return Ok(candidate);
        }
        patch = patch.checked_add(1).ok_or("无法增加版本号。")?;
        attempts += 1;
        if attempts > 100000 {
            return Err("无法分配融合版本号。".into());
        }
    }
}
#[tauri::command]
pub fn read_composition_artifact(
    repository_path: String,
    recipe_id: String,
    language: String,
) -> Result<Value, String> {
    if !LANGUAGES.contains(&language.as_str()) {
        return Err("语言只支持zh-CN/en-US。".into());
    }
    let root = repo(&repository_path)?;
    let _guard = resource_current::lock_repository(&root)?;
    recover_transactions(&root)?;
    let recipe = recipe_current(&root, &recipe_id)?.ok_or("组合不存在。")?;
    let last = &recipe["last_build"];
    if last.is_null() {
        return Err("该组合尚未生成融合草稿。".into());
    }
    let version_root = safe_join(&root, text(last, "path"))?;
    let manifest = read_json(&version_root.join("manifest.json"))?;
    let file = text(&manifest["files"], &language);
    let path = safe_join(&version_root, file)?;
    let body = fs::read_to_string(&path).map_err(|e| format!("读取已生成文本失败：{e}"))?;
    Ok(
        json!({"recipe_id":recipe_id,"prompt_id":last["prompt_id"],"version":last["version"],"language":language,"text":body,"body":body,"path":path.to_string_lossy(),"stable_reference":format!("{}@{}#{}",text(last,"prompt_id"),text(last,"version"),language)}),
    )
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(from).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() {
        return Err("融合版本目录包含链接，不能覆盖。".into());
    }
    if meta.is_file() {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(from, to).map_err(|e| e.to_string())?;
        return Ok(());
    }
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        copy_tree(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}
fn tree_hash(path: &Path) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() {
        return Err("事务目标包含符号链接。".into());
    }
    if meta.is_file() {
        return Ok(Some(bytes_hash(
            &fs::read(path).map_err(|e| e.to_string())?,
        )));
    }
    let mut children = BTreeMap::new();
    for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        children.insert(
            entry.file_name().to_string_lossy().to_string(),
            tree_hash(&entry.path())?,
        );
    }
    Ok(Some(resource_current::hash(&json!(children))))
}
/// Small write-ahead transaction. Registry is always installed last; recovery restores only bytes
/// that still match our staged hashes, never an unrelated user edit.
struct Transaction {
    root: PathBuf,
    stage: PathBuf,
    operations: Vec<Value>,
}
impl Transaction {
    fn new(root: &Path) -> Result<Self, String> {
        let stage = safe_join(
            root,
            &format!(
                ".fr-meta-prompt/yuancipu/composition-transactions/{}",
                unique("TX")
            ),
        )?;
        fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
        Ok(Self {
            root: root.to_path_buf(),
            stage,
            operations: vec![],
        })
    }
    fn add_file(&mut self, target: &str, bytes: &[u8]) -> Result<(), String> {
        let expected = tree_hash(&safe_join(&self.root, target)?)?;
        self.add_file_expected(target, bytes, expected)
    }
    fn add_file_expected(
        &mut self,
        target: &str,
        bytes: &[u8],
        expected: Option<String>,
    ) -> Result<(), String> {
        let staged = self.stage.join(format!("new-{}", self.operations.len()));
        write_bytes(&staged, bytes)?;
        self.add_staged_expected(target, &staged, expected)
    }
    fn add_staged_expected(
        &mut self,
        target: &str,
        staged: &Path,
        expected: Option<String>,
    ) -> Result<(), String> {
        let index = self.operations.len();
        let relative = staged
            .strip_prefix(&self.stage)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        self.operations.push(json!({"target":target,"staged":relative,"backup":format!("old-{index}"),"expected":expected,"result":tree_hash(staged)?}));
        Ok(())
    }
    fn commit(&mut self) -> Result<(), String> {
        for operation in &self.operations {
            if tree_hash(&safe_join(&self.root, text(operation, "target"))?)?
                != operation["expected"].as_str().map(String::from)
            {
                return Err(format!(
                    "{} 已在构建期间修改，保留现有内容。",
                    text(operation, "target")
                ));
            }
        }
        write_json(
            &self.stage.join("journal.json"),
            &json!({"schema_version":1,"operations":self.operations}),
        )?;
        let result = (|| {
            for operation in &self.operations {
                let target = safe_join(&self.root, text(operation, "target"))?;
                let staged = safe_join(&self.stage, text(operation, "staged"))?;
                let backup = safe_join(&self.stage, text(operation, "backup"))?;
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                if target.exists() {
                    fs::rename(&target, &backup).map_err(|e| e.to_string())?;
                    if tree_hash(&backup)? != operation["expected"].as_str().map(String::from) {
                        return Err("事务目标在替换前被其他程序修改，正在恢复。".into());
                    }
                }
                fs::rename(&staged, &target).map_err(|e| format!("安装融合文件失败：{e}"))?;
            }
            write_bytes(&self.stage.join("committed"), b"committed")?;
            Ok::<(), String>(())
        })();
        if let Err(error) = result {
            if let Err(rollback) = rollback_transaction(&self.root, &self.stage, &self.operations) {
                return Err(format!(
                    "{error}；自动恢复未完成：{rollback}；原件备份保留于 {}",
                    self.stage.display()
                ));
            }
            cleanup_transaction(&self.root, &self.stage)?;
            return Err(error);
        }
        // Failure to clean a completed private staging directory does not turn a successful build
        // into a failure. The next repository operation retries cleanup using the commit marker.
        let _ = cleanup_transaction(&self.root, &self.stage);
        Ok(())
    }
}
fn rollback_transaction(root: &Path, stage: &Path, operations: &[Value]) -> Result<(), String> {
    for operation in operations.iter().rev() {
        let target = safe_join(root, text(operation, "target"))?;
        let staged = safe_join(stage, text(operation, "staged"))?;
        let backup = safe_join(stage, text(operation, "backup"))?;
        if backup.exists() {
            if target.exists() {
                if tree_hash(&target)? != operation["result"].as_str().map(String::from) {
                    return Err(format!(
                        "{} 出现后续改动，不覆盖；需人工检查事务备份。",
                        target.display()
                    ));
                }
                if staged.exists() {
                    return Err("事务候选与目标同时存在，保留两份待检查。".into());
                }
                fs::rename(&target, &staged).map_err(|e| e.to_string())?;
            }
            fs::rename(&backup, &target).map_err(|e| e.to_string())?;
        } else if operation["expected"].is_null() && !staged.exists() && target.exists() {
            if tree_hash(&target)? != operation["result"].as_str().map(String::from) {
                return Err("新目标出现后续改动，不能自动撤回。".into());
            }
            fs::rename(&target, &staged).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
fn cleanup_transaction(root: &Path, stage: &Path) -> Result<(), String> {
    let transactions = safe_join(root, ".fr-meta-prompt/yuancipu/composition-transactions")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let canonical = stage.canonicalize().map_err(|e| e.to_string())?;
    if canonical.parent() != Some(transactions.as_path())
        || !stage
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.starts_with("TX-"))
    {
        return Err("事务清理路径不安全。".into());
    }
    fs::remove_dir_all(canonical).map_err(|e| e.to_string())
}
fn recover_transactions(root: &Path) -> Result<(), String> {
    let parent = safe_join(root, ".fr-meta-prompt/yuancipu/composition-transactions")?;
    if !parent.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(&parent).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if !entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            continue;
        }
        let stage = entry.path();
        if !stage.join("journal.json").exists() {
            continue;
        }
        if !stage.join("committed").exists() {
            let journal = read_json(&stage.join("journal.json"))?;
            rollback_transaction(
                root,
                &stage,
                journal["operations"].as_array().ok_or("事务日志损坏。")?,
            )?;
        }
        cleanup_transaction(root, &stage)?;
    }
    Ok(())
}

fn output_format(lang: &str) -> String {
    let zh = lang == "zh-CN";
    let mut result = if zh {
        "\n## 唯一正常输出格式\n".to_string()
    } else {
        "\n## Only normal output format\n".to_string()
    };
    for shot in 1..=9 {
        let title = if shot <= 5 {
            if zh {
                "原生半身／膝上商品展示"
            } else {
                "Native Half-body / Knee-up Product View"
            }
        } else if shot <= 7 {
            if zh {
                "背面商品展示"
            } else {
                "Back Product View"
            }
        } else {
            if zh {
                "正向全身商品展示"
            } else {
                "Front Full-body Product View"
            }
        };
        result.push_str(&format!(
            "\n[Prompt {shot:02} | {title}]\n{}\n",
            if zh {
                "<一段完整中文提示词，全部替换为该机位已解析的具体事实>"
            } else {
                "<One complete English paragraph containing the resolved facts for this shot>"
            }
        ));
    }
    result
}
impl Drop for Transaction {
    fn drop(&mut self) {
        if self.stage.exists() && !self.stage.join("journal.json").exists() {
            let _ = cleanup_transaction(&self.root, &self.stage);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn fixture() -> Fixture {
        let root = std::env::temp_dir().join(unique("yuancipu-composition"));
        fs::create_dir_all(&root).unwrap();
        let current = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let relative = format!("prompts/{BASE_ID}/versions/{BASE_VERSION}");
        for name in ["manifest.json"] {
            let file = current.join(&relative).join(name);
            write_bytes(&root.join(&relative).join(name), &fs::read(file).unwrap()).unwrap();
        }
        copy_tree(
            &current.join(&relative).join("source/modules"),
            &root.join(&relative).join("source/modules"),
        )
        .unwrap();
        write_bytes(&root.join("AGENTS.md"), b"fixture").unwrap();
        write_bytes(
            &root.join("scripts/Test-PromptRepository.ps1"),
            b"# fixture",
        )
        .unwrap();
        write_bytes(
            &root.join(format!("prompts/{BASE_ID}/CHANGELOG.md")),
            b"# Prior changes\n",
        )
        .unwrap();
        fs::create_dir_all(root.join("evaluations/runs")).unwrap();
        write_json(&root.join("registry.json"),&json!({"repository_id":"FR-META-PROMPT","schema_version":1,"prompt_families":[{"prompt_id":BASE_ID,"title":{"zh-CN":"测试","en-US":"test"},"path":format!("prompts/{BASE_ID}"),"versions":[{"version":BASE_VERSION,"status":"draft","path":relative,"manifest":format!("{relative}/manifest.json")}],"latest_draft":BASE_VERSION,"latest_release":null,"recommended_version":null}],"evaluation_runs":[]})).unwrap();
        for index in 1..=10 {
            let (native, orientation) = if index <= 5 || index == 10 {
                ("half_body", "front")
            } else if index <= 7 {
                ("knee_up", "back")
            } else {
                ("full_body", "front")
            };
            write_json(
                &root.join(format!(
                    "resources/action-cards/ACT-TEST-{index:03}/current.json"
                )),
                &action(index, native, orientation),
            )
            .unwrap();
        }
        let old_fit =
            read_json(&current.join("resources/fit-cards/FIT-TOPS-BASE-001/1.0.0/manifest.json"))
                .unwrap();
        write_json(&root.join("resources/fit-cards/FIT-TOPS-BASE-001/current.json"),&json!({"schema_version":2,"resource_type":"fit_card","id":"FIT-TOPS-BASE-001","revision":1,"title":old_fit["title"],"origin_reference":null,"source_asset_references":[],"readiness":"ready","unknowns":[],"update_summary":"","fit":old_fit})).unwrap();
        let standard = read_json(&current.join("config/resource-card-standard.json")).unwrap();
        for relative in [
            "config/resource-card-standard.json",
            text(&standard, "specification_path"),
            text(&standard, "schema_path"),
        ] {
            write_bytes(
                &root.join(relative),
                &fs::read(current.join(relative)).unwrap(),
            )
            .unwrap();
        }
        Fixture(root)
    }
    fn action(index: usize, native: &str, orientation: &str) -> Value {
        let mut facts = json!({"native_framing":native,"orientation":orientation});
        for field in [
            "visible_extent",
            "torso_balance",
            "limbs_contacts",
            "head_gaze",
            "expression",
            "hair_dynamics",
            "physical_requirements",
            "occlusion_risks",
        ] {
            facts[field] = json!({"zh-CN":format!("测试动作{index}可见关系；未知部位不补造。"),"en-US":format!("Visible relation for action {index}; unseen regions remain unknown.")});
        }
        json!({"schema_version":2,"resource_type":"action_card","id":format!("ACT-TEST-{index:03}"),"revision":1,"title":{"zh-CN":format!("动作{index}"),"en-US":format!("Action {index}")},"origin_reference":null,"source_asset_references":[],"readiness":"ready","unknowns":[],"update_summary":"","facts":facts,"flags":{"hair_touch":false,"locomotion":false,"two_hand_waist_or_hip":false,"requires_pockets":false,"requires_support":false,"requires_prop":false}})
    }
    fn recipe() -> Value {
        json!({"name":"隔离测试融合","base_prompt_id":BASE_ID,"base_version":BASE_VERSION,"action_card_ids":(1..=9).map(|i|format!("ACT-TEST-{i:03}")).collect::<Vec<_>>(),"action_set_ids":[],"fit_card_id":"FIT-TOPS-BASE-001","variation_code":"V01"})
    }
    fn path(root: &Fixture) -> String {
        root.0.to_string_lossy().into()
    }

    #[test]
    fn experiment_preview_and_stage_preserve_parent_and_verify_current_resources() {
        let f=fixture();
        let built=build_composition(path(&f),recipe()).unwrap();
        let parent=text(&built,"version");
        let registry_before=fs::read(f.0.join("registry.json")).unwrap();
        let parent_dir=f.0.join(format!("prompts/{BASE_ID}/versions/{parent}"));
        let before=tree_hash(&parent_dir).unwrap();
        let preview=experiment_preview(&f.0,BASE_ID,parent,None).unwrap();
        assert_eq!(preview["resourceBound"],true);
        assert!(preview["resourceSnapshot"]["cards"].as_array().unwrap().len()>=9);
        let mut rules=preview["ruleSources"].clone();
        for lang in LANGUAGES {
            rules[lang]["30-product-structure.md"]=json!(format!("{}\nEXPERIMENT-EDIT-{lang}\n",text(&rules[lang],"30-product-structure.md")));
        }
        let changed=experiment_preview(&f.0,BASE_ID,parent,Some(&rules)).unwrap();
        assert_ne!(changed["resourceFingerprint"],preview["resourceFingerprint"]);
        assert!(text(&changed["draft"],"zh-CN").contains("EXPERIMENT-EDIT-zh-CN"));
        let stage=f.0.join(".fr-meta-prompt/experiment-stage/version");
        let package=stage_experiment_version(&f.0,BASE_ID,parent,"8.2.0",Some(&rules),text(&changed,"resourceFingerprint"),&stage).unwrap();
        assert_eq!(fs::read(f.0.join("registry.json")).unwrap(),registry_before);
        assert_eq!(tree_hash(&parent_dir).unwrap(),before);
        assert!(!f.0.join(format!("prompts/{BASE_ID}/versions/8.2.0")).exists());
        // Simulate the archive registrar solely in this isolated fixture.
        let relative=format!("prompts/{BASE_ID}/versions/8.2.0");
        copy_tree(&stage,&f.0.join(&relative)).unwrap();
        let mut registry=read_json(&f.0.join("registry.json")).unwrap();
        registry["prompt_families"][0]["versions"].as_array_mut().unwrap().push(json!({"version":"8.2.0","status":"draft","path":relative,"manifest":format!("{relative}/manifest.json")}));
        register_recipe(&mut registry,&package["recipe"]).unwrap();
        write_json(&f.0.join("registry.json"),&registry).unwrap();
        write_json(&recipe_file(&f.0,text(&package["recipe"],"id")).unwrap(),&package["recipe"]).unwrap();
        let verified=verify_iteration(path(&f),BASE_ID.into(),"8.2.0".into()).unwrap();
        assert_eq!(verified["valid"],true,"{verified}");
        let card_path=f.0.join("resources/action-cards/ACT-TEST-001/current.json");
        let mut card=read_json(&card_path).unwrap();card["revision"]=json!(2);write_json(&card_path,&card).unwrap();
        let next_stage=f.0.join(".fr-meta-prompt/experiment-stage/outdated");
        assert!(stage_experiment_version(&f.0,BASE_ID,parent,"8.3.0",Some(&rules),text(&changed,"resourceFingerprint"),&next_stage).is_err());
        assert!(!next_stage.exists());
    }

    #[test]
    fn concurrent_composition_identifiers_do_not_share_paths() {
        let workers = (0..16)
            .map(|_| std::thread::spawn(|| (0..256).map(|_| unique("CMP")).collect::<Vec<_>>()))
            .collect::<Vec<_>>();
        let mut seen = BTreeSet::new();
        for worker in workers {
            for id in worker.join().unwrap() {
                identifier(&id).unwrap();
                assert!(
                    seen.insert(id),
                    "concurrent transactions must never share an ID"
                );
            }
        }
        assert_eq!(seen.len(), 4096);
    }
    #[test]
    fn gui_rebuild_keeps_legacy_lineage_and_never_reuses_its_selected_base() {
        let f = fixture();
        let built = build_composition(path(&f), recipe()).unwrap();
        let old_path = f.0.join(format!(
            "prompts/{BASE_ID}/versions/{}",
            text(&built, "version")
        ));
        let mut legacy = read_json(&old_path.join("manifest.json")).unwrap();
        legacy["parent_version"] = json!("7.9.9");
        legacy["source_architecture_contract"]
            .as_object_mut()
            .unwrap()
            .remove("iteration_protocol");
        write_json(&old_path.join("manifest.json"), &legacy).unwrap();
        let old_hash = tree_hash(&old_path).unwrap();
        let rebuilt = build_composition(path(&f), built["recipe"].clone()).unwrap();
        assert_ne!(rebuilt["version"], built["version"]);
        assert_eq!(tree_hash(&old_path).unwrap(), old_hash);
        let verified =
            verify_iteration(path(&f), BASE_ID.into(), text(&rebuilt, "version").into()).unwrap();
        assert_eq!(verified["valid"], true, "{verified}");
        let mut selected = rebuilt["recipe"].clone();
        selected["base_version"] = rebuilt["version"].clone();
        let next = build_composition(path(&f), selected).unwrap();
        assert_ne!(next["version"], rebuilt["version"]);
        assert_eq!(
            read_json(&PathBuf::from(text(&next, "path")).join("manifest.json")).unwrap()
                ["parent_version"],
            rebuilt["version"]
        );
        assert_eq!(
            verify_iteration(path(&f), BASE_ID.into(), text(&next, "version").into()).unwrap()
                ["valid"],
            true
        );
    }

    #[test]
    fn current_resource_iteration_preserves_parent_rules_and_replaces_bilingual_card_facts() {
        let f = fixture();
        let built = build_composition(path(&f), recipe()).unwrap();
        let parent = text(&built, "version");
        let parent_root = f.0.join(format!("prompts/{BASE_ID}/versions/{parent}"));
        for lang in LANGUAGES {
            let rule = parent_root.join(format!("source/rules/{lang}/30-product-structure.md"));
            let content = fs::read_to_string(&rule).unwrap()
                + &format!("\nPARENT-CUSTOM-{lang}: retain product details.\n");
            write_bytes(&rule, content.as_bytes()).unwrap();
        }
        let action_path = f.0.join("resources/action-cards/ACT-TEST-001/current.json");
        let mut card = read_json(&action_path).unwrap();
        card["revision"] = json!(2);
        card["facts"]["expression"] =
            json!({"zh-CN":"新动作内容唯一标记","en-US":"NEW-CURRENT-ACTION-ONLY"});
        write_json(&action_path, &card).unwrap();
        let fit_path =
            f.0.join("resources/fit-cards/FIT-TOPS-BASE-001/current.json");
        let mut fit = read_json(&fit_path).unwrap();
        fit["revision"] = json!(2);
        fit["fit"]["features"]["body_ease"] =
            json!({"zh-CN":"新版型唯一标记","en-US":"NEW-CURRENT-FIT-ONLY"});
        write_json(&fit_path, &fit).unwrap();
        let check = preflight_iteration(path(&f), BASE_ID.into(), parent.into()).unwrap();
        assert_eq!(check["valid"], true, "{check}");
        let next = create_iteration(
            path(&f),
            BASE_ID.into(),
            parent.into(),
            "8.2.0".into(),
            text(&check, "fingerprint").into(),
        )
        .unwrap();
        assert_eq!(next["parent_version"], parent);
        for (lang, key, action_mark, fit_mark) in [
            ("zh-CN", "text_zh", "新动作内容唯一标记", "新版型唯一标记"),
            (
                "en-US",
                "text_en",
                "NEW-CURRENT-ACTION-ONLY",
                "NEW-CURRENT-FIT-ONLY",
            ),
        ] {
            let body = text(&next, key);
            assert!(body.contains(&format!("PARENT-CUSTOM-{lang}")));
            assert!(body.contains(action_mark));
            assert!(body.contains(fit_mark));
            let label = if lang == "zh-CN" {
                "本次版型卡:"
            } else {
                "Embedded fit card:"
            };
            assert_eq!(body.matches(label).count(), 1);
        }
        let verified = verify_iteration(path(&f), BASE_ID.into(), "8.2.0".into()).unwrap();
        assert_eq!(verified["valid"], true, "{verified}");
        assert!(!fs::read_to_string(parent_root.join("prompt.en-US.md"))
            .unwrap()
            .contains("NEW-CURRENT-ACTION-ONLY"));
        assert!(list_compositions(path(&f)).unwrap()["bases"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["version"] == "8.2.0" && b["supported"] == true));
    }
    #[test]
    fn iteration_finalize_recompiles_rules_and_refuses_stale_pending_and_frozen_targets() {
        let f = fixture();
        let built = build_composition(path(&f), recipe()).unwrap();
        let pre =
            preflight_iteration(path(&f), BASE_ID.into(), text(&built, "version").into()).unwrap();
        create_iteration(
            path(&f),
            BASE_ID.into(),
            text(&built, "version").into(),
            "8.2.0".into(),
            text(&pre, "fingerprint").into(),
        )
        .unwrap();
        let initial = preflight_iteration(path(&f), BASE_ID.into(), "8.2.0".into()).unwrap();
        let target = f.0.join(format!("prompts/{BASE_ID}/versions/8.2.0"));
        let mut original_rule_bytes = BTreeMap::new();
        for lang in LANGUAGES {
            let rules = target.join(format!("source/rules/{lang}/35-batch-facts.md"));
            // Windows editor inputs and deliberate trailing blank lines must remain untouched.
            let content = fs::read_to_string(&rules).unwrap().replace("\n", "\r\n")
                + &format!("\r\nTARGET-RULE-{lang}\r\n\r\n");
            write_bytes(&rules, content.as_bytes()).unwrap();
            original_rule_bytes.insert(lang, content.into_bytes());
        }
        let fit_path =
            f.0.join("resources/fit-cards/FIT-TOPS-BASE-001/current.json");
        let mut updated_fit = read_json(&fit_path).unwrap();
        updated_fit["revision"] = json!(2);
        updated_fit["fit"]["features"]["body_ease"] =
            json!({"zh-CN":"完成时最新宽松量","en-US":"LATEST-FIT-AT-FINALIZATION"});
        write_json(&fit_path, &updated_fit).unwrap();
        assert!(finalize_iteration(
            path(&f),
            BASE_ID.into(),
            "8.2.0".into(),
            text(&initial, "finalize_fingerprint").into()
        )
        .is_err());
        let check = preflight_iteration(path(&f), BASE_ID.into(), "8.2.0".into()).unwrap();
        assert_eq!(check["finalize_valid"], true, "{check}");
        assert_eq!(
            verify_iteration(path(&f), BASE_ID.into(), "8.2.0".into()).unwrap()["valid"],
            false
        );
        let completed = finalize_iteration(
            path(&f),
            BASE_ID.into(),
            "8.2.0".into(),
            text(&check, "finalize_fingerprint").into(),
        )
        .unwrap();
        assert_eq!(completed["parent_version"], built["version"]);
        assert!(text(&completed, "text_en").contains("TARGET-RULE-en-US"));
        assert!(text(&completed, "text_en").contains("LATEST-FIT-AT-FINALIZATION"));
        for lang in LANGUAGES {
            assert_eq!(
                fs::read(target.join(format!("source/rules/{lang}/35-batch-facts.md"))).unwrap(),
                original_rule_bytes[lang]
            );
        }
        let checked = verify_iteration(path(&f), BASE_ID.into(), "8.2.0".into()).unwrap();
        assert_eq!(checked["valid"], true, "{checked}");
        let card_path = f.0.join("resources/action-cards/ACT-TEST-001/current.json");
        let mut card = read_json(&card_path).unwrap();
        card["readiness"] = json!("needs_information");
        write_json(&card_path, &card).unwrap();
        let old = tree_hash(&target).unwrap();
        let pending = preflight_iteration(path(&f), BASE_ID.into(), "8.2.0".into()).unwrap();
        assert_eq!(pending["valid"], false);
        assert!(finalize_iteration(
            path(&f),
            BASE_ID.into(),
            "8.2.0".into(),
            text(&pending, "finalize_fingerprint").into()
        )
        .is_err());
        assert_eq!(tree_hash(&target).unwrap(), old);
        card["readiness"] = json!("ready");
        write_json(&card_path, &card).unwrap();
        write_json(
            &f.0.join("evaluations/runs/RUN-FREEZE/run.json"),
            &json!({"prompt_reference":format!("{BASE_ID}@8.2.0#en-US")}),
        )
        .unwrap();
        let last = preflight_iteration(path(&f), BASE_ID.into(), "8.2.0".into()).unwrap();
        assert!(finalize_iteration(
            path(&f),
            BASE_ID.into(),
            "8.2.0".into(),
            text(&last, "finalize_fingerprint").into()
        )
        .unwrap_err()
        .contains("Run"));
    }
    #[test]
    fn iteration_preflight_fails_closed_on_missing_bindings_and_allows_nonresource_families() {
        let f = fixture();
        let built = build_composition(path(&f), recipe()).unwrap();
        let parent = f.0.join(format!(
            "prompts/{BASE_ID}/versions/{}",
            text(&built, "version")
        ));
        fs::remove_file(parent.join("source/composition.json")).unwrap();
        let result =
            preflight_iteration(path(&f), BASE_ID.into(), text(&built, "version").into()).unwrap();
        assert_eq!(result["requires_resources"], true);
        assert_eq!(result["valid"], false);
        let relative = "prompts/MP-PLAIN-001/versions/1.0.0";
        write_json(
            &f.0.join(relative).join("manifest.json"),
            &json!({"prompt_id":"MP-PLAIN-001","version":"1.0.0","status":"draft"}),
        )
        .unwrap();
        let mut registry = read_json(&f.0.join("registry.json")).unwrap();
        registry["prompt_families"].as_array_mut().unwrap().push(
            json!({"prompt_id":"MP-PLAIN-001","versions":[{"version":"1.0.0","path":relative}]}),
        );
        write_json(&f.0.join("registry.json"), &registry).unwrap();
        let plain = preflight_iteration(path(&f), "MP-PLAIN-001".into(), "1.0.0".into()).unwrap();
        assert_eq!(plain["valid"], true);
        assert_eq!(plain["requires_resources"], false);
        for flag in [
            json!({"resource_binding":{}}),
            json!({"controlled_action_contract":{"action_set_ids":[]}}),
            json!({"input_contract":{"embedded_fit_card_required":true}}),
        ] {
            let mut incomplete =
                json!({"prompt_id":"MP-PLAIN-001","version":"1.0.0","status":"draft"});
            for (key, value) in flag.as_object().unwrap() {
                incomplete[key] = value.clone();
            }
            write_json(&f.0.join(relative).join("manifest.json"), &incomplete).unwrap();
            let detected =
                preflight_iteration(path(&f), "MP-PLAIN-001".into(), "1.0.0".into()).unwrap();
            assert_eq!(detected["requires_resources"], true, "{detected}");
            assert_eq!(detected["valid"], false);
        }
        write_json(
            &f.0.join(relative).join("manifest.json"),
            &json!({"prompt_id":"MP-PLAIN-001","version":"1.0.0","status":"draft"}),
        )
        .unwrap();
        write_json(
            &f.0.join(relative).join("source/resource-lock.json"),
            &json!({}),
        )
        .unwrap();
        let lock_only =
            preflight_iteration(path(&f), "MP-PLAIN-001".into(), "1.0.0".into()).unwrap();
        assert_eq!(lock_only["requires_resources"], true);
        assert_eq!(lock_only["valid"], false);
    }
    #[test]
    fn iteration_create_stale_fingerprint_never_registers_a_candidate() {
        let f = fixture();
        let built = build_composition(path(&f), recipe()).unwrap();
        let check =
            preflight_iteration(path(&f), BASE_ID.into(), text(&built, "version").into()).unwrap();
        let card_path = f.0.join("resources/action-cards/ACT-TEST-001/current.json");
        let mut card = read_json(&card_path).unwrap();
        card["revision"] = json!(3);
        write_json(&card_path, &card).unwrap();
        let registry = fs::read(f.0.join("registry.json")).unwrap();
        assert!(create_iteration(
            path(&f),
            BASE_ID.into(),
            text(&built, "version").into(),
            "8.2.0".into(),
            text(&check, "fingerprint").into()
        )
        .is_err());
        assert_eq!(fs::read(f.0.join("registry.json")).unwrap(), registry);
        assert!(!f
            .0
            .join(format!("prompts/{BASE_ID}/versions/8.2.0"))
            .exists());
    }

    #[test]
    fn maintenance_rules_preserve_fit_and_invalidate_builds() {
        let fixture = fixture();
        let before = build_composition(path(&fixture), recipe()).unwrap();
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let config = read_json(&source.join("config/tops-fusion-rules.json")).unwrap();
        write_json(&fixture.0.join("config/tops-fusion-rules.json"), &config).unwrap();
        for paths in config["module_overrides"].as_object().unwrap().values() {
            for lang in LANGUAGES {
                let relative = text(paths, lang);
                write_bytes(
                    &fixture.0.join(relative),
                    &fs::read(source.join(relative)).unwrap(),
                )
                .unwrap();
            }
        }
        assert_eq!(
            list_compositions(path(&fixture)).unwrap()["recipes"][0]["stale"],
            true
        );
        let after = build_composition(path(&fixture), before["recipe"].clone()).unwrap();
        assert!(!text(&after, "text_en").contains("approximately 1:7.5"));
        assert!(text(&after, "text_en").contains("adult ribcage volume"));
        assert!(text(&after, "text_en")
            .contains("BOTH sliders together near the bottom of ONE zipper half"));
        assert!(text(&after, "text_zh").contains("修身/贴身保持相应贴合程度"));
        let fit_path = fixture
            .0
            .join("resources/fit-cards/FIT-TOPS-BASE-001/current.json");
        let mut fit = read_json(&fit_path).unwrap();
        fit["fit"]["features"]["body_ease"] = json!({"zh-CN":"修身贴身，胸腰沿人体轮廓贴合，不加入宽大空气层。","en-US":"Close-fitting through chest and waist, following the body without an oversized air gap."});
        fit["revision"] = json!(2);
        write_json(&fit_path, &fit).unwrap();
        let fitted = build_composition(path(&fixture), after["recipe"].clone()).unwrap();
        assert!(text(&fitted, "text_en").contains("Close-fitting through chest and waist"));
        let rule_path = fixture.0.join(text(
            &config["module_overrides"]["35-batch-facts.md"],
            "en-US",
        ));
        let old_text = fs::read_to_string(&rule_path).unwrap();
        write_bytes(
            &rule_path,
            format!("{old_text}\nChanged maintenance requirement.\n").as_bytes(),
        )
        .unwrap();
        assert_eq!(
            list_compositions(path(&fixture)).unwrap()["recipes"][0]["stale"],
            true
        );
        let rebuilt = build_composition(path(&fixture), fitted["recipe"].clone()).unwrap();
        assert!(text(&rebuilt, "text_en").contains("Changed maintenance requirement."));
        assert!(text(&rebuilt, "text_en").contains("Close-fitting through chest and waist"));
        let registry_before = fs::read(fixture.0.join("registry.json")).unwrap();
        let mut invalid = config;
        invalid["module_overrides"]["35-batch-facts.md"]["en-US"] = json!("../outside.md");
        write_json(&fixture.0.join("config/tops-fusion-rules.json"), &invalid).unwrap();
        assert!(build_composition(path(&fixture), rebuilt["recipe"].clone()).is_err());
        assert_eq!(
            fs::read(fixture.0.join("registry.json")).unwrap(),
            registry_before
        );
    }

    #[test]
    fn fixture_build_rebuild_staleness_and_run_freeze() {
        let fixture = fixture();
        let initial = resolve(&fixture.0, &recipe()).unwrap();
        assert_eq!(initial.report["valid"], true, "{}", initial.report);
        let built = build_composition(path(&fixture), recipe()).unwrap();
        assert_eq!(built["version"], "8.1.0");
        let version_root = fixture.0.join(format!("prompts/{BASE_ID}/versions/8.1.0"));
        let manifest = read_json(&version_root.join("manifest.json")).unwrap();
        let base_refs = json!([
            format!("{BASE_ID}@{BASE_VERSION}#zh-CN"),
            format!("{BASE_ID}@{BASE_VERSION}#en-US")
        ]);
        assert!(text(&manifest["iteration_record"], "reason").contains(text(&recipe(), "name")));
        assert!(manifest["iteration_record"]
            .get("supplemental_decision_records")
            .is_none());
        assert_eq!(manifest["fusion"]["base_prompt_reference"], base_refs[0]);
        assert_eq!(manifest["fusion"]["base_prompt_references"], base_refs);
        assert_eq!(
            manifest["source_architecture_contract"]["resource_interface_reference"]["version"],
            BASE_VERSION
        );
        for file in ["source/sources.json", "source/diff.json"] {
            let source = read_json(&version_root.join(file)).unwrap();
            assert_eq!(source["base_reference"], base_refs[0]);
            assert_eq!(source["base_references"], base_refs);
        }
        let zh = text(&built, "text_zh");
        let en = text(&built, "text_en");
        assert!(zh.contains("旧格式2按其原生半身／膝上取景，不新增腿脚"));
        assert!(!zh.contains("H卡只补到膝上"));
        assert!(en.contains("Format 2 retains evidenced pose and native crop without new unseen anatomy"));
        assert!(en.contains("[Prompt 09 |"));
        assert!(zh.contains("逐部件") && en.contains("Image 2"));
        assert_eq!(
            list_compositions(path(&fixture)).unwrap()["recipes"][0]["status"],
            "current"
        );
        let card_path = fixture
            .0
            .join("resources/action-cards/ACT-TEST-001/current.json");
        let mut card = read_json(&card_path).unwrap();
        card["revision"] = json!(2);
        card["facts"]["head_gaze"]["zh-CN"] = json!("稍向躯干左侧转头，目光朝镜头。");
        card["facts"]["head_gaze"]["en-US"] =
            json!("Turn the head slightly left relative to the torso and look at the camera.");
        write_json(&card_path, &card).unwrap();
        let listing = list_compositions(path(&fixture)).unwrap();
        assert_eq!(listing["recipes"][0]["stale"], true);
        let copied = read_composition_artifact(
            path(&fixture),
            text(&built, "recipe_id").into(),
            "zh-CN".into(),
        )
        .unwrap();
        assert_eq!(text(&copied, "text"), zh);
        let rebuilt = build_composition(path(&fixture), built["recipe"].clone()).unwrap();
        assert_eq!(rebuilt["version"], "8.1.0");
        assert!(text(&rebuilt, "text_zh").contains("稍向躯干左侧转头"));
        let old_text = text(&rebuilt, "text_zh").to_owned();
        let mut registry = read_json(&fixture.0.join("registry.json")).unwrap();
        registry["evaluation_runs"] =
            json!([{"run_id":"RUN-TEST-001","prompt_reference":format!("{BASE_ID}@8.1.0#en-US")}]);
        write_json(&fixture.0.join("registry.json"), &registry).unwrap();
        let frozen = build_composition(path(&fixture), rebuilt["recipe"].clone()).unwrap();
        assert_eq!(frozen["version"], "8.1.1");
        let frozen_manifest = read_json(
            &fixture
                .0
                .join(format!("prompts/{BASE_ID}/versions/8.1.1/manifest.json")),
        )
        .unwrap();
        assert_eq!(
            frozen_manifest["fusion"]["previous_artifact_reference"],
            format!("{BASE_ID}@8.1.0#zh-CN")
        );
        assert_eq!(
            frozen_manifest["fusion"]["previous_artifact_references"],
            json!([
                format!("{BASE_ID}@8.1.0#zh-CN"),
                format!("{BASE_ID}@8.1.0#en-US")
            ])
        );
        assert_eq!(
            fs::read_to_string(
                fixture
                    .0
                    .join(format!("prompts/{BASE_ID}/versions/8.1.0/prompt.zh-CN.md"))
            )
            .unwrap(),
            old_text
        );
        assert_eq!(
            read_json(
                &fixture
                    .0
                    .join(format!("prompts/{BASE_ID}/versions/8.1.1/manifest.json"))
            )
            .unwrap()["parent_version"],
            BASE_VERSION
        );
        assert!(build_composition(path(&fixture), built["recipe"].clone())
            .unwrap_err()
            .contains("其他操作修改"));
    }
    #[test]
    fn action_set_changes_adopt_current_order_only_after_build() {
        let fixture = fixture();
        let mut set = json!({"schema_version":2,"resource_type":"action_set","id":"ASET-TEST-001","revision":1,"title":{"zh-CN":"集合","en-US":"Set"},"origin_reference":null,"source_asset_references":[],"readiness":"ready","unknowns":[],"update_summary":"","members":recipe()["action_card_ids"],"strategy":"base_rotation"});
        let set_path = fixture
            .0
            .join("resources/action-sets/ASET-TEST-001/current.json");
        write_json(&set_path, &set).unwrap();
        let mut value = recipe();
        value["action_card_ids"] = json!([]);
        value["action_set_ids"] = json!(["ASET-TEST-001"]);
        let built = build_composition(path(&fixture), value).unwrap();
        set["members"].as_array_mut().unwrap().swap(0, 1);
        set["revision"] = json!(2);
        write_json(&set_path, &set).unwrap();
        let check = check_composition(path(&fixture), built["recipe"].clone()).unwrap();
        assert_eq!(check["expanded_ids"][0], "ACT-TEST-002");
        assert!(check["changes"].to_string().contains("顺序变化"));
        assert_eq!(
            read_composition_artifact(
                path(&fixture),
                text(&built, "recipe_id").into(),
                "en-US".into()
            )
            .unwrap()["text"],
            built["text_en"]
        );
    }
    fn assert_maintenance_block_preserves_artifacts(
        fixture: &Fixture,
        built: &Value,
        blocked_id: &str,
        diagnostic: &str,
    ) {
        let registry_before = fs::read(fixture.0.join("registry.json")).unwrap();
        let recipe_path = recipe_file(&fixture.0, text(built, "recipe_id")).unwrap();
        let recipe_before = fs::read(&recipe_path).unwrap();
        let version_path = fixture.0.join(format!(
            "prompts/{BASE_ID}/versions/{}",
            text(built, "version")
        ));
        let version_before = tree_hash(&version_path).unwrap();
        let check = check_composition(path(fixture), built["recipe"].clone()).unwrap();
        assert_eq!(check["valid"], false, "{check}");
        assert!(
            check["errors"].as_array().unwrap().iter().any(|error| {
                error
                    .as_str()
                    .is_some_and(|text| text.contains(blocked_id) && text.contains(diagnostic))
            }),
            "{check}"
        );
        let listing = list_compositions(path(fixture)).unwrap();
        assert_eq!(listing["recipes"][0]["status"], "invalid");
        assert_eq!(listing["recipes"][0]["stale"], true);
        assert_eq!(listing["recipes"][0]["errors"], check["errors"]);
        for (language, key) in [("zh-CN", "text_zh"), ("en-US", "text_en")] {
            assert_eq!(
                read_composition_artifact(
                    path(fixture),
                    text(built, "recipe_id").into(),
                    language.into(),
                )
                .unwrap()["text"],
                built[key],
            );
        }
        assert!(build_composition(path(fixture), built["recipe"].clone()).is_err());
        assert_eq!(
            fs::read(fixture.0.join("registry.json")).unwrap(),
            registry_before
        );
        assert_eq!(fs::read(recipe_path).unwrap(), recipe_before);
        assert_eq!(tree_hash(&version_path).unwrap(), version_before);
    }

    #[test]
    fn archived_selected_resources_block_rebuild_without_hiding_old_artifacts() {
        for target in ["fit", "action", "set", "set_member"] {
            let fixture = fixture();
            let mut selected = recipe();
            let (id, folder) = match target {
                "fit" => ("FIT-TOPS-BASE-001", "fit-cards"),
                "set" => ("ASET-TEST-001", "action-sets"),
                _ => ("ACT-TEST-001", "action-cards"),
            };
            if matches!(target, "set" | "set_member") {
                write_json(
                    &fixture.0.join("resources/action-sets/ASET-TEST-001/current.json"),
                    &json!({"schema_version":2,"resource_type":"action_set","id":"ASET-TEST-001","revision":1,"title":{"zh-CN":"集合","en-US":"Set"},"origin_reference":null,"source_asset_references":[],"readiness":"ready","unknowns":[],"update_summary":"","members":recipe()["action_card_ids"],"strategy":"base_rotation"}),
                ).unwrap();
                selected["action_set_ids"] = json!(["ASET-TEST-001"]);
                if target == "set_member" {
                    selected["action_card_ids"] = json!([]);
                }
                // A deleted selected set remains an error even if direct cards already cover all shots.
            } else if target == "action" {
                // A deleted selected action must not silently fall back to another complete nine-card pool.
                selected["action_card_ids"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("ACT-TEST-010"));
            }
            let built = build_composition(path(&fixture), selected).unwrap();
            let resource_path = fixture
                .0
                .join(format!("resources/{folder}/{id}/current.json"));
            let mut resource = read_json(&resource_path).unwrap();
            resource["archived"] = json!(true);
            resource["revision"] = json!(2);
            write_json(&resource_path, &resource).unwrap();
            assert_maintenance_block_preserves_artifacts(&fixture, &built, id, "已删除");
            resource.as_object_mut().unwrap().remove("archived");
            resource["revision"] = json!(3);
            write_json(&resource_path, &resource).unwrap();
            assert_eq!(
                check_composition(path(&fixture), built["recipe"].clone()).unwrap()["valid"],
                true
            );
            let restored = build_composition(path(&fixture), built["recipe"].clone()).unwrap();
            assert_eq!(restored["recipe_id"], built["recipe_id"]);
            assert_eq!(restored["version"], built["version"]);
        }
    }

    #[test]
    fn source_review_blocks_ready_cards_until_reviewed_without_rewriting_existing_artifacts() {
        for (id, folder) in [
            ("FIT-TOPS-BASE-001", "fit-cards"),
            ("ACT-TEST-001", "action-cards"),
        ] {
            let fixture = fixture();
            let built = build_composition(path(&fixture), recipe()).unwrap();
            let resource_path = fixture
                .0
                .join(format!("resources/{folder}/{id}/current.json"));
            let mut resource = read_json(&resource_path).unwrap();
            resource["source_review_required"] = json!(true);
            resource["revision"] = json!(2);
            resource["readiness"] = json!("needs_information");
            write_json(&resource_path, &resource).unwrap();
            assert_maintenance_block_preserves_artifacts(&fixture, &built, id, "复核");
            // A manually forged ready value is also rejected by the resource reader.
            resource["readiness"] = json!("ready");
            write_json(&resource_path, &resource).unwrap();
            assert_maintenance_block_preserves_artifacts(&fixture, &built, id, "参考图");
            resource["source_review_required"] = json!(false);
            resource["revision"] = json!(3);
            write_json(&resource_path, &resource).unwrap();
            assert_eq!(
                check_composition(path(&fixture), built["recipe"].clone()).unwrap()["valid"],
                true
            );
            let reviewed = build_composition(path(&fixture), built["recipe"].clone()).unwrap();
            assert_eq!(reviewed["recipe_id"], built["recipe_id"]);
            assert_eq!(reviewed["version"], built["version"]);
        }
    }

    fn reference_fit(fixture: &Fixture) -> Value {
        let mut fit = read_json(
            &fixture
                .0
                .join("resources/fit-cards/FIT-TOPS-BASE-001/current.json"),
        )
        .unwrap();
        fit["revision"] = json!(2);
        fit["title"] =
            json!({"zh-CN":"长袖卫衣版型测试夹具","en-US":"Long-sleeved sweatshirt fit fixture"});
        fit["fit"]["kind"] = json!("reference_fit");
        fit["fit"]["applicability"] = json!({
            "zh-CN":"适用于长袖卫衣类上衣；图2的实际领口、开合、口袋与肩袖构造必须保持，不套用于其他不兼容品类。",
            "en-US":"For long-sleeved sweatshirt tops. Preserve Image 2's actual collar, closure, pockets and shoulder/sleeve construction; do not apply to incompatible garment categories."
        });
        fit["fit"]["evidence_scope"] = json!({
            "zh-CN":"夹具仅明确正向可见落点。插袋受力产生的局部横向撑开不作为固定衣身宽度；背面未提供，不能据此确定背宽。",
            "en-US":"The fixture establishes front-visible landmarks only. Local sideways spreading from pocket-insertion tension is not fixed body width. No back view is provided, so back width cannot be established from it."
        });
        fit["fit"]["features"]["hem_landmark"] = json!({
            "zh-CN":"衣摆自然落至髋部附近，保持商品原生前后关系。",
            "en-US":"Let the hem fall naturally near the hips while preserving the product's native front/back relationship."
        });
        fit["creation_input"] = json!(
            "CREATION_INPUT_MUST_NOT_COMPILE: 此处只保存初次创建任务，不作为第二份版型正文。"
        );
        fit
    }

    #[test]
    fn companion_trousers_survive_save_and_compile_without_changing_top_geometry() {
        let f = fixture();
        let original = build_composition(path(&f), recipe()).unwrap();
        let current = resource_current::read(&f.0, "FIT-TOPS-BASE-001").unwrap();
        assert!(resource_current::render_companion_trousers(&current, "zh-CN").unwrap().is_empty());
        let geometry = current["fit"]["features"].clone();
        let mut candidate = current.clone();
        let mut companion = serde_json::Map::new();
        for field in resource_current::COMPANION_TROUSER_FIELDS {
            companion.insert((*field).into(), json!({"zh-CN":format!("裤装{field}独立目标"),"en-US":format!("Independent trouser {field} target")}));
        }
        candidate["fit"]["companion_trousers"] = Value::Object(companion);
        let mut invalid = candidate.clone();
        invalid["fit"]["companion_trousers"]["leg_volume"]["en-US"] = json!("");
        assert!(resource_current::validate(&invalid).is_err());
        invalid = candidate.clone();
        invalid["fit"]["companion_trousers"]["outfit"] = json!("must reject");
        assert!(resource_current::validate(&invalid).is_err());
        let saved = resource_current::save(&f.0, candidate.clone(), current["revision"].as_u64().unwrap(), text(&current, "content_hash")).unwrap();
        assert_eq!(saved["fit"]["features"], geometry);
        assert_eq!(saved["fit"]["companion_trousers"], candidate["fit"]["companion_trousers"]);
        assert!(resource_current::save(&f.0, candidate, current["revision"].as_u64().unwrap(), text(&current, "content_hash")).is_err());
        assert_eq!(read_composition_artifact(path(&f), text(&original, "recipe_id").into(), "en-US".into()).unwrap()["text"], original["text_en"]);
        let rebuilt = build_composition(path(&f), original["recipe"].clone()).unwrap();
        for (language, key) in [("zh-CN", "text_zh"), ("en-US", "text_en")] {
            for field in resource_current::COMPANION_TROUSER_FIELDS {
                assert!(text(&rebuilt, key).contains(text(&saved["fit"]["companion_trousers"][*field], language)));
            }
        }
        assert!(text(&rebuilt, "text_en").contains("Optional companion-trouser fit"));
        assert!(!text(&original, "text_en").contains("Optional companion-trouser fit"));
    }
    #[test]
    fn reference_fit_scope_is_bilingual_and_old_artifact_waits_for_explicit_rebuild() {
        let fixture = fixture();
        let original = build_composition(path(&fixture), recipe()).unwrap();
        let original_zh = text(&original, "text_zh").to_string();
        let original_en = text(&original, "text_en").to_string();
        let fit = reference_fit(&fixture);
        let geometry = fit["fit"]["features"].clone();
        write_json(
            &fixture
                .0
                .join("resources/fit-cards/FIT-TOPS-BASE-001/current.json"),
            &fit,
        )
        .unwrap();
        assert_eq!(
            list_compositions(path(&fixture)).unwrap()["recipes"][0]["stale"],
            true
        );
        assert_eq!(
            read_composition_artifact(
                path(&fixture),
                text(&original, "recipe_id").into(),
                "zh-CN".into()
            )
            .unwrap()["text"],
            original_zh
        );
        assert_eq!(
            read_composition_artifact(
                path(&fixture),
                text(&original, "recipe_id").into(),
                "en-US".into()
            )
            .unwrap()["text"],
            original_en
        );
        let rebuilt = build_composition(path(&fixture), original["recipe"].clone()).unwrap();
        assert_eq!(rebuilt["version"], original["version"]);
        for (language, key) in [("zh-CN", "text_zh"), ("en-US", "text_en")] {
            let body = text(&rebuilt, key);
            assert!(body.contains(text(&fit["fit"]["applicability"], language)));
            assert!(body.contains(text(&fit["fit"]["evidence_scope"], language)));
            for field in [
                "hem_landmark",
                "shoulder_placement",
                "sleeve_volume",
                "sleeve_endpoint",
                "body_ease",
            ] {
                assert!(body.contains(text(&geometry[field], language)));
            }
            assert!(!body.contains("CREATION_INPUT_MUST_NOT_COMPILE"));
        }
        assert!(text(&rebuilt, "text_zh").contains("要求换用兼容版型卡，然后停止"));
        assert!(text(&rebuilt, "text_en").contains("asking for a compatible fit card and stop"));
        assert!(text(&rebuilt, "text_zh").contains("未知背部设计与精确尺寸不编造"));
        let manifest = read_json(&fixture.0.join(format!(
            "prompts/{BASE_ID}/versions/{}/manifest.json",
            text(&rebuilt, "version")
        )))
        .unwrap();
        assert_eq!(
            manifest["fit_card_contract"]["reference_based_card_status"],
            "selected_current_reference_fit"
        );
        assert!(text(&manifest["iteration_record"], "reason").contains(text(&recipe(), "name")));
        let fit_summary = manifest["iteration_record"]["solved_issues"].to_string();
        assert!(fit_summary.contains(text(&fit["title"], "zh-CN")));
        assert!(fit_summary.contains(text(&fit, "id")));
        assert!(fit_summary
            .contains("五项版型字段与适用范围、可见证据及限制由同一卡片生成双语版型模块"));
        assert!(fit_summary.contains("尚未经过实际生图验证"));
        assert_eq!(
            manifest["iteration_record"]["supplemental_decision_records"],
            json!(["docs/RESOURCE_CREATION_AND_FIT_V1_IMPLEMENTATION.md"])
        );
        assert!(!manifest["iteration_record"]["remaining_issues"]
            .to_string()
            .contains("具体参考版型卡"));
    }

    #[test]
    fn incomplete_or_incompatible_reference_fit_never_creates_a_fusion() {
        let fixture = fixture();
        let fit_path = fixture
            .0
            .join("resources/fit-cards/FIT-TOPS-BASE-001/current.json");
        let valid = reference_fit(&fixture);
        let registry_before = fs::read(fixture.0.join("registry.json")).unwrap();
        // Ready cannot hide unknown geometry or an entirely unknown applicability/evidence field.
        for target in ["body_ease", "applicability", "evidence_scope"] {
            let mut fit = valid.clone();
            let value = json!({"zh-CN":"未知","en-US":"unknown"});
            if target == "body_ease" {
                fit["fit"]["features"][target] = value;
            } else {
                fit["fit"][target] = value;
            }
            write_json(&fit_path, &fit).unwrap();
            assert_eq!(
                check_composition(path(&fixture), recipe()).unwrap()["valid"],
                false,
                "unknown {target} must be rejected"
            );
            assert!(build_composition(path(&fixture), recipe()).is_err());
            assert_eq!(
                fs::read(fixture.0.join("registry.json")).unwrap(),
                registry_before
            );
        }
        let mut pending = valid.clone();
        pending["readiness"] = json!("needs_information");
        write_json(&fit_path, &pending).unwrap();
        assert_eq!(
            check_composition(path(&fixture), recipe()).unwrap()["valid"],
            false
        );
        let mut incompatible = valid;
        incompatible["fit"]["applicable_categories"] = json!(["trousers"]);
        write_json(&fit_path, &incompatible).unwrap();
        let check = check_composition(path(&fixture), recipe()).unwrap();
        assert_eq!(check["valid"], false);
        assert!(check["errors"].to_string().contains("不支持上衣品类"));
        assert!(!fixture.0.join("compositions").exists());
    }

    #[test]
    fn incompatible_pool_and_legacy_references_fail_without_writing() {
        let fixture = fixture();
        let mut small = recipe();
        small["action_card_ids"].as_array_mut().unwrap().pop();
        assert_eq!(
            check_composition(path(&fixture), small.clone()).unwrap()["valid"],
            false
        );
        assert!(build_composition(path(&fixture), small).is_err());
        assert!(!fixture.0.join("compositions").exists());
        let mut legacy = recipe();
        legacy["action_card_ids"][0] = json!("ACT-TEST-001@1.0.0");
        assert!(normalize(&legacy, false).is_err());
        let mut styling = recipe();
        styling["styling_card_ids"] = json!(["STYLE-TEST-001"]);
        assert!(normalize(&styling, false).is_err());
        let mut unsupported = recipe();
        unsupported["base_version"] = json!("7.4.0");
        assert_eq!(
            check_composition(path(&fixture), unsupported).unwrap()["valid"],
            false
        );
    }
    #[test]
    fn all_variations_use_distinct_native_cards_and_obey_quota_backtracking() {
        let mut cards = (1..=10)
            .map(|i| {
                if i <= 5 || i == 10 {
                    action(i, "half_body", "front")
                } else if i <= 7 {
                    action(i, "knee_up", "back")
                } else {
                    action(i, "full_body", "front")
                }
            })
            .collect::<Vec<_>>();
        cards[0]["flags"]["locomotion"] = json!(true);
        cards[5]["flags"]["locomotion"] = json!(true);
        let pools = Pools::from_cards(&cards);
        for code in 1..=28 {
            let selected = select(&cards, &pools, code).unwrap();
            assert!(!selected.contains(&0)); // Back action requires the sole locomotion allowance.
            assert_eq!(selected.iter().collect::<BTreeSet<_>>().len(), 9);
            assert!(selected[..5]
                .iter()
                .all(|i| framing(&cards[*i]) == "half_body"));
            assert!(selected[7..]
                .iter()
                .all(|i| framing(&cards[*i]) == "full_body"));
        }
        cards[6]["facts"]["native_framing"] = json!("full_body");
        cards[5]["facts"]["native_framing"] = json!("full_body");
        assert!(select(&cards, &Pools::from_cards(&cards), 1).is_none());
    }
    #[test]
    fn transaction_rolls_back_and_refuses_to_erase_external_edits() {
        let fixture = fixture();
        write_bytes(&fixture.0.join("before.json"), b"original").unwrap();
        let mut tx = Transaction::new(&fixture.0).unwrap();
        tx.add_file("before.json", b"replacement").unwrap();
        tx.add_file("new.json", b"new").unwrap();
        write_json(
            &tx.stage.join("journal.json"),
            &json!({"schema_version":1,"operations":tx.operations}),
        )
        .unwrap();
        fs::rename(fixture.0.join("before.json"), tx.stage.join("old-0")).unwrap();
        fs::rename(tx.stage.join("new-0"), fixture.0.join("before.json")).unwrap();
        fs::rename(tx.stage.join("new-1"), fixture.0.join("new.json")).unwrap();
        recover_transactions(&fixture.0).unwrap();
        assert_eq!(
            fs::read(fixture.0.join("before.json")).unwrap(),
            b"original"
        );
        assert!(!fixture.0.join("new.json").exists());
        let mut tx = Transaction::new(&fixture.0).unwrap();
        tx.add_file("before.json", b"replacement").unwrap();
        write_bytes(&fixture.0.join("before.json"), b"external edit").unwrap();
        assert!(tx.commit().unwrap_err().contains("构建期间修改"));
        assert_eq!(
            fs::read(fixture.0.join("before.json")).unwrap(),
            b"external edit"
        );
    }
}

#[cfg(test)]
mod live_verification {
    use super::*;
    /// Explicit opt-in only. Never runs in the ordinary suite and has no default repository or IDs.
    #[test]
    #[ignore = "Requires explicit FR_COMPOSITION_REPOSITORY and either FR_COMPOSITION_IDS or FR_COMPOSITION_RECIPE_ID; writes an authorized fusion draft."]
    fn approved_live_composition_build() {
        let root =
            std::env::var("FR_COMPOSITION_REPOSITORY").expect("explicit repository required");
        let recipe = if let Ok(id) = std::env::var("FR_COMPOSITION_RECIPE_ID") {
            let repository = repo(&root).expect("valid repository required");
            recipe_current(&repository, &id)
                .expect("valid existing recipe ID required")
                .expect("existing recipe required")
        } else {
            let ids =
                std::env::var("FR_COMPOSITION_IDS").expect("explicit migrated card IDs required");
            let fit_id = std::env::var("FR_COMPOSITION_FIT_ID")
                .unwrap_or_else(|_| "FIT-TOPS-BASE-001".into());
            let name =
                std::env::var("FR_COMPOSITION_NAME").unwrap_or_else(|_| "代表卡验证方案".into());
            json!({"name":name,"base_prompt_id":BASE_ID,"base_version":BASE_VERSION,
                "action_card_ids":ids.split(',').map(str::trim).filter(|s|!s.is_empty()).collect::<Vec<_>>(),
                "action_set_ids":[],"fit_card_id":fit_id,"variation_code":"V01"})
        };
        let check = check_composition(root.clone(), recipe.clone()).expect("check");
        assert_eq!(check["valid"], true, "{check}");
        let result = build_composition(root.clone(), recipe).expect("real composition build");
        let summary = json!({"recipe_id":result["recipe_id"],"version":result["version"],"prompt_references":result["prompt_references"],"path":result["path"],"report":result["report"]});
        let repository = repo(&root).unwrap();
        write_json(
            &repository.join(".fr-meta-prompt/yuancipu/last-composition-verification.json"),
            &summary,
        )
        .unwrap();
        println!("{}", serde_json::to_string_pretty(&summary).unwrap());
    }

    #[test]
    fn complete_poses_share_front_and_full_pools_without_repetition_or_false_pruning() {
        let mut cards: Vec<Value> = (1..=9).map(|i| json!({"schema_version":3,"resource_type":"action_card","id":format!("ACT-TEST-{i:03}"),"facts":{"orientation":if i > 7 { "back" } else { "front" }},"flags":{"hair_touch":false,"locomotion":false,"two_hand_waist_or_hip":false}})).collect();
        for c in &mut cards {
            c["schema_version"] = json!(3);
            c["facts"].as_object_mut().unwrap().remove("native_framing");
            c["facts"].as_object_mut().unwrap().remove("visible_extent");
        }
        let pools = Pools::from_cards(&cards);
        assert_eq!(pools.front.len(), 7);
        assert_eq!(pools.full.len(), 7);
        for code in 1..=28 {
            let selected = select(&cards, &pools, code).expect("nine distinct completed poses are sufficient");
            assert_eq!(selected.iter().collect::<BTreeSet<_>>().len(), 9);
            assert!(selected[5..7].iter().all(|i| *i >= 7));
        }
        cards.pop();
        assert!(select(&cards, &Pools::from_cards(&cards), 1).is_none());
    }

    #[test]
    fn complete_pose_interface_requires_explicit_execution_policy() {
        let mut manifest = json!({"prompt_id":BASE_ID,"source_architecture_contract":{"architecture":ARCHITECTURE,"modular_state":"canonical","resource_interface_reference":{"prompt_id":BASE_ID,"version":BASE_VERSION,"resource_schema_version":3}},"controlled_action_contract":{"complete_pose_policy":"fixed_at_card_creation_v1"}});
        assert!(interface_supported(&manifest));
        manifest["controlled_action_contract"]["complete_pose_policy"] = Value::Null;
        assert!(!interface_supported(&manifest));
        manifest["source_architecture_contract"]["resource_interface_reference"]["resource_schema_version"] = json!(2);
        assert!(interface_supported(&manifest));
    }

}
