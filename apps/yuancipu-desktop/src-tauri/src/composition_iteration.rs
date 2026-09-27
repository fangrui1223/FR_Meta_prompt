fn has_resource_binding(path: &Path, manifest: &Value) -> bool {
    path.join("source/resource-lock.json").exists()
        || !manifest["resource_binding"].is_null()
        || !manifest["controlled_action_contract"]["action_set_ids"].is_null()
        || manifest["input_contract"]["embedded_fit_card_required"] == true
        || !manifest["fusion"].is_null()
        || !manifest["resource_selection"].is_null()
        || !manifest["fit_card_contract"].is_null()
        || !manifest["controlled_action_contract"]["action_set_reference"].is_null()
        || !manifest["controlled_action_contract"]["action_card_ids"].is_null()
}
fn legacy_id(reference: &str) -> Result<String, String> {
    let (id, version) = reference
        .split_once('@')
        .ok_or("旧版本资源引用不完整，不能猜测稳定 ID。")?;
    identifier(id)?;
    semantic_version(version)?;
    Ok(id.into())
}
fn version_binding(path: &Path, manifest: &Value) -> Result<Value, String> {
    if text(&manifest["source_architecture_contract"], "architecture") == ARCHITECTURE {
        let recipe = normalize(
            &read_json(&path.join("source/composition.json"))
                .map_err(|e| format!("该融合版本缺少明确资源选择，不能复制旧动作正文：{e}"))?,
            false,
        )?;
        if !manifest["resource_selection"].is_null()
            && normalize(&manifest["resource_selection"], false)? != recipe
        {
            return Err("版本资源选择记录不一致，须确认关联；不能猜测或回退旧资源。".into());
        }
        if recipe["fit_card_id"] != manifest["fit_card_contract"]["selected_fit_id"]
            || recipe["action_set_ids"] != manifest["controlled_action_contract"]["action_set_ids"]
        {
            return Err("融合版本动作集或版型关联与 Manifest 不一致。".into());
        }
        if recipe["action_set_ids"]
            .as_array()
            .is_some_and(|v| v.is_empty())
            && recipe["action_card_ids"]
                != manifest["controlled_action_contract"]["action_card_ids"]
        {
            return Err("融合版本动作选择与 Manifest 不一致。".into());
        }
        return Ok(recipe);
    }
    if interface_supported(manifest) {
        let set = legacy_id(text(
            &manifest["controlled_action_contract"],
            "action_set_reference",
        ))?;
        let fit = legacy_id(text(
            &manifest["source_architecture_contract"],
            "default_artifact_fit",
        ))?;
        return normalize(
            &json!({"name":"基于已登记资源关联的迭代","base_prompt_id":manifest["prompt_id"],
            "base_version":manifest["version"],"action_card_ids":[],"action_set_ids":[set],"fit_card_id":fit,
            "variation_code":text(&manifest["source_architecture_contract"],"default_artifact_code"),
            "notes":"旧带版本引用依据 Manifest 显式迁移为稳定 ID；读取当前修订，旧引用保持原义。"}),
            false,
        );
    }
    Err("版本存在资源规则，但没有受支持且明确的资源关联；须先适配，不能复制旧正文迭代。".into())
}
fn parent_resolution(root: &Path, id: &str, version: &str) -> Result<Resolved, String> {
    let (path, manifest) = registered_version(root, id, version)?;
    let mut recipe = version_binding(&path, &manifest)?;
    recipe["base_prompt_id"] = json!(id);
    recipe["base_version"] = json!(version);
    resolve(root, &recipe)
}
fn target_resolution(root: &Path, id: &str, version: &str) -> Result<Resolved, String> {
    let (path, manifest) = registered_version(root, id, version)?;
    if manifest["source_architecture_contract"]["iteration_protocol"] != "current_resources_v1" {
        return Err("历史版本未使用当前迭代协议；请创建下一版，不原地改写历史成品。".into());
    }
    let recipe = version_binding(&path, &manifest)?;
    if text(&recipe, "base_version") == version
        || text(&recipe, "base_version") != text(&manifest, "parent_version")
    {
        return Err("迭代父版本与资源选择不一致，不能形成自引用。".into());
    }
    let mut resolved = resolve(root, &recipe)?;
    let mut expected_rules = BTreeMap::new();
    if resolved.report["valid"] == true {
        for lang in LANGUAGES {
            for (name, body) in render_modules(&resolved, lang)? {
                if !generated_resource_module(&name) {
                    let rules = if name == "38-fit-resolution.md" {
                        legacy_fit_rules(&body, lang)?
                    } else {
                        body
                    };
                    expected_rules.insert(format!("source/modules/{lang}/{name}"), rules);
                }
            }
        }
    }
    // Parent inputs are immutable; target rule edits are inputs, never the target manifest itself.
    for lang in LANGUAGES {
        for name in MODULES {
            if generated_resource_module(name) {
                continue;
            }
            let relative = format!("source/rules/{lang}/{name}");
            let raw = fs::read(safe_join(&path, &relative)?)
                .map_err(|e| format!("规则源缺失 {relative}: {e}"))?;
            if raw.len() > 2 * 1024 * 1024 {
                return Err("单规则模块超过 2 MB。".into());
            }
            let body = String::from_utf8(raw.clone())
                .map_err(|e| e.to_string())?
                .replace("\r\n", "\n");
            if body.trim().is_empty() {
                return Err(format!("规则模块为空：{relative}"));
            }
            if name == "38-fit-resolution.md"
                && (body.contains("\n\n本次版型卡:") || body.contains("\n\nEmbedded fit card:"))
            {
                return Err("版型规则源混入生成的版型卡正文，请仅编辑通用版型规则。".into());
            }
            let key = format!("source/modules/{lang}/{name}");
            if expected_rules
                .get(&key)
                .is_none_or(|expected| expected.trim() != body.trim())
            {
                resolved.report["base_hashes"][format!("iteration_rules/{lang}/{name}")] =
                    json!(bytes_hash(&raw));
            }
            resolved.base_modules.insert(key, body);
        }
    }
    resolved.base_manifest = manifest;
    resolved.rule_pack = Value::Null;
    update_fingerprint(&mut resolved);
    Ok(resolved)
}
fn assert_buildable(resolved: &Resolved) -> Result<(), String> {
    if resolved.report["valid"] != true {
        return Err(format!(
            "当前资源不能用于新版本：{}",
            resolved.report["errors"]
        ));
    }
    Ok(())
}
fn assert_mutable_target(root: &Path, id: &str, version: &str) -> Result<(), String> {
    let (_, manifest) = registered_version(root, id, version)?;
    if text(&manifest, "status") != "draft" {
        return Err("已发布版本不能原地完成或更新。".into());
    }
    let registry = read_json(&root.join("registry.json"))?;
    let prefix = format!("{id}@{version}#");
    let family = registry["prompt_families"]
        .as_array()
        .and_then(|v| v.iter().find(|v| text(v, "prompt_id") == id))
        .ok_or("家族未登记。")?;
    if family["versions"]
        .as_array()
        .and_then(|v| v.iter().find(|v| text(v, "version") == version))
        .is_none_or(|v| text(v, "status") != "draft")
    {
        return Err("注册表中的版本不是可维护草稿。".into());
    }
    if registry["evaluation_runs"].as_array().is_some_and(|runs| {
        runs.iter()
            .any(|r| text(r, "prompt_reference").starts_with(&prefix))
    }) {
        return Err("该版本已有 Run，不能原地更新，请创建下一版。".into());
    }
    let runs = root.join("evaluations/runs");
    if runs.exists() {
        for entry in fs::read_dir(runs).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
                for name in ["run.json", "manifest.json"] {
                    let file = entry.path().join(name);
                    if file.exists()
                        && text(&read_json(&file)?, "prompt_reference").starts_with(&prefix)
                    {
                        return Err("该版本已有未登记 Run，不能原地更新。".into());
                    }
                }
            }
        }
    }
    Ok(())
}
pub fn preflight_iteration(
    repository_path: String,
    prompt_id: String,
    parent_version: String,
) -> Result<Value, String> {
    let root = repo(&repository_path)?;
    let _guard = resource_current::lock_repository(&root)?;
    let (path, manifest) = registered_version(&root, &prompt_id, &parent_version)?;
    if !has_resource_binding(&path, &manifest) {
        return Ok(json!({"requires_resources":false,"supported":false,"valid":true,"errors":[]}));
    }
    let resolved = match parent_resolution(&root, &prompt_id, &parent_version) {
        Ok(value) => value,
        Err(error) => {
            return Ok(
                json!({"requires_resources":true,"supported":false,"valid":false,"errors":[error]}),
            )
        }
    };
    let mut report = resolved.report.clone();
    report["requires_resources"] = json!(true);
    report["supported"] = json!(interface_supported(&manifest));
    report["recipe"] = resolved.recipe.clone();
    report["parent_reference"] = json!(format!("{prompt_id}@{parent_version}#zh-CN"));
    if manifest["source_architecture_contract"]["iteration_protocol"] == "current_resources_v1" {
        match target_resolution(&root, &prompt_id, &parent_version) {
            Ok(target) => {
                report["finalize_fingerprint"] = target.report["fingerprint"].clone();
                report["finalize_valid"] = target.report["valid"].clone();
                report["finalize_errors"] = target.report["errors"].clone();
            }
            Err(error) => {
                report["finalize_valid"] = json!(false);
                report["finalize_errors"] = json!([error]);
            }
        }
    }
    Ok(report)
}
pub fn create_iteration(
    repository_path: String,
    prompt_id: String,
    parent_version: String,
    target_version: String,
    expected_fingerprint: String,
) -> Result<Value, String> {
    semantic_version(&target_version)?;
    let version_tuple = |value: &str| {
        value
            .split('.')
            .map(|v| v.parse::<u64>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    if version_tuple(&target_version) <= version_tuple(&parent_version) {
        return Err("新版本号必须高于父版本。".into());
    }
    let root = repo(&repository_path)?;
    let _guard = resource_current::lock_repository(&root)?;
    recover_transactions(&root)?;
    let mut resolved = parent_resolution(&root, &prompt_id, &parent_version)?;
    assert_buildable(&resolved)?;
    if text(&resolved.report, "fingerprint") != expected_fingerprint
        || expected_fingerprint.is_empty()
    {
        return Err("资源或父版规则在预检后变化，请重新预检；不能生成过期版本。".into());
    }
    let registry_original = fs::read(root.join("registry.json")).map_err(|e| e.to_string())?;
    let mut registry = read_json(&root.join("registry.json"))?;
    let relative = format!("prompts/{prompt_id}/versions/{target_version}");
    if root.join(&relative).exists()
        || registry["prompt_families"]
            .as_array()
            .and_then(|v| v.iter().find(|f| text(f, "prompt_id") == prompt_id))
            .and_then(|f| f["versions"].as_array())
            .is_some_and(|v| v.iter().any(|r| text(r, "version") == target_version))
    {
        return Err("目标版本已存在，不能覆盖；请选择新的版本号。".into());
    }
    resolved.recipe["id"] = json!(unique("CMP"));
    resolved.recipe["name"] = json!(format!(
        "{} · {}",
        text(&resolved.recipe, "name"),
        target_version
    ));
    update_fingerprint(&mut resolved);
    let mut transaction = Transaction::new(&root)?;
    let staged = transaction.stage.join("version");
    fs::create_dir_all(&staged).map_err(|e| e.to_string())?;
    let package = render_package(&staged, &resolved, &target_version, None, false)?;
    let mut saved = resolved.recipe.clone();
    carry_history(&mut saved, None);
    saved["last_build"] = json!({"prompt_id":prompt_id,"version":target_version,"path":relative,"fingerprint":resolved.report["fingerprint"],"dependencies":resolved.report["dependencies"],"expanded_ids":resolved.report["expanded_ids"],"built_at":timestamp(),"artifact_hashes":package["report"]["artifacts"]});
    let family = registry["prompt_families"]
        .as_array_mut()
        .and_then(|a| a.iter_mut().find(|f| text(f, "prompt_id") == prompt_id))
        .ok_or("家族未登记。")?;
    family["versions"].as_array_mut().ok_or("版本列表无效。")?.push(json!({"version":target_version,"status":"draft","created_at":&timestamp()[..10],"path":relative,"manifest":format!("{relative}/manifest.json"),"composition_id":saved["id"]}));
    family["latest_draft"] = json!(target_version);
    register_recipe(&mut registry, &saved)?;
    let log_relative = format!("prompts/{prompt_id}/CHANGELOG.md");
    let log_original = fs::read(safe_join(&root, &log_relative)?).map_err(|e| e.to_string())?;
    let log=format!("## [{target_version}] — {}\n\n- 父版本：{parent_version}；生命周期 draft；当前资源重新检查并编译，保留父版非资源规则。\n- 兼容：稳定 ID 沿用已选关系，使用当前修订；无旧动作或版型正文回退。尚未进行视觉验证。\n- 本次依赖摘要：{}。\n\n{}",&timestamp()[..10],text(&resolved.report,"fingerprint"),String::from_utf8(log_original.clone()).map_err(|e|e.to_string())?);
    transaction.add_staged_expected(&relative, &staged, None)?;
    transaction.add_file_expected(
        &log_relative,
        log.as_bytes(),
        Some(bytes_hash(&log_original)),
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
    if parent_resolution(&root, &prompt_id, &parent_version)?.report["fingerprint"]
        != expected_fingerprint
    {
        return Err("生成期间资源或父版规则变化，候选未登记。".into());
    }
    transaction.commit()?;
    Ok(
        json!({"recipe_id":saved["id"],"prompt_id":prompt_id,"version":target_version,"parent_version":parent_version,
        "prompt_references":LANGUAGES.iter().map(|lang|format!("{prompt_id}@{target_version}#{lang}")).collect::<Vec<_>>(),
        "text_zh":package["text_zh"],"text_en":package["text_en"],"path":root.join(relative).to_string_lossy(),"report":package["report"],"recipe":saved}),
    )
}
pub fn finalize_iteration(
    repository_path: String,
    prompt_id: String,
    version: String,
    expected_fingerprint: String,
) -> Result<Value, String> {
    let root = repo(&repository_path)?;
    let _guard = resource_current::lock_repository(&root)?;
    recover_transactions(&root)?;
    assert_mutable_target(&root, &prompt_id, &version)?;
    let resolved = target_resolution(&root, &prompt_id, &version)?;
    assert_buildable(&resolved)?;
    if expected_fingerprint.is_empty() || resolved.report["fingerprint"] != expected_fingerprint {
        return Err("完成预检后资源或规则已变化，请重新预检。".into());
    }
    let relative = format!("prompts/{prompt_id}/versions/{version}");
    let target = safe_join(&root, &relative)?;
    let old_hash = tree_hash(&target)?;
    let mut transaction = Transaction::new(&root)?;
    let staged = transaction.stage.join("version");
    copy_tree(&target, &staged)?;
    let previous = json!({"prompt_id":prompt_id,"version":version});
    let package = render_package(&staged, &resolved, &version, Some(&previous), true)?;
    let mut candidate = read_json(&staged.join("manifest.json"))?;
    for field in ["title", "iteration_record", "change_summary", "created_at"] {
        if let Some(value) = resolved.base_manifest.get(field) {
            candidate[field] = value.clone();
        }
    }
    write_json(&staged.join("manifest.json"), &candidate)?;
    transaction.add_staged_expected(&relative, &staged, old_hash)?;
    let mut saved =
        recipe_current(&root, text(&resolved.recipe, "id"))?.ok_or("当前迭代组合未登记。")?;
    if normalize(&saved, false)? != resolved.recipe {
        return Err("组合选择已被修改，请按新的选择创建版本，不能把旧任务结果写回该组合。".into());
    }
    if saved["last_build"]["version"] != version {
        return Err("组合已用于其他版本，不能覆盖其关联。".into());
    }
    let expected_recipe =
        bytes_hash(&fs::read(recipe_file(&root, text(&saved, "id"))?).map_err(|e| e.to_string())?);
    saved["last_build"] = json!({"prompt_id":prompt_id,"version":version,"path":relative,"fingerprint":resolved.report["fingerprint"],"dependencies":resolved.report["dependencies"],"expanded_ids":resolved.report["expanded_ids"],"built_at":timestamp(),"artifact_hashes":package["report"]["artifacts"]});
    transaction.add_file_expected(
        &format!("compositions/{}.json", text(&saved, "id")),
        &json_bytes(&saved)?,
        Some(expected_recipe),
    )?;
    assert_mutable_target(&root, &prompt_id, &version)?;
    if target_resolution(&root, &prompt_id, &version)?.report["fingerprint"] != expected_fingerprint
    {
        return Err("完成期间资源或规则变化，未写回。".into());
    }
    transaction.commit()?;
    Ok(
        json!({"prompt_id":prompt_id,"version":version,"parent_version":candidate["parent_version"],
        "prompt_references":LANGUAGES.iter().map(|lang|format!("{prompt_id}@{version}#{lang}")).collect::<Vec<_>>(),
        "path":target.to_string_lossy(),"report":package["report"],"recipe":saved,"text_zh":package["text_zh"],"text_en":package["text_en"]}),
    )
}
pub fn verify_iteration(
    repository_path: String,
    prompt_id: String,
    version: String,
) -> Result<Value, String> {
    let root = repo(&repository_path)?;
    let _guard = resource_current::lock_repository(&root)?;
    let (path, manifest) = registered_version(&root, &prompt_id, &version)?;
    if !has_resource_binding(&path, &manifest) {
        return Ok(json!({"valid":true,"requires_resources":false,"errors":[]}));
    }
    let resolved = match target_resolution(&root, &prompt_id, &version) {
        Ok(value) => value,
        Err(error) => return Ok(json!({"valid":false,"requires_resources":true,"errors":[error]})),
    };
    let mut errors = resolved.report["errors"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let lock = read_json(&path.join("source/resource-lock.json"))?;
    if lock["fingerprint"] != resolved.report["fingerprint"]
        || lock["dependencies"] != resolved.report["dependencies"]
    {
        errors.push(json!(
            "资源、规则或规范已更新；请重新完成草稿，不能交付旧资源版本。"
        ));
    }
    if errors.is_empty() {
        let assembly = read_json(&path.join("source/assembly.json"))?;
        for lang in LANGUAGES {
            let mut complete = text(&assembly["header"], lang).to_owned();
            for (name, body) in render_modules(&resolved, lang)? {
                let actual = fs::read_to_string(path.join(format!("source/modules/{lang}/{name}")))
                    .map_err(|e| e.to_string())?;
                if actual != body {
                    errors.push(json!(format!("{lang}/{name} 未由当前规则与资源重编。")));
                }
                complete.push_str(&body);
                complete.push('\n');
            }
            let actual = fs::read_to_string(path.join(format!("prompt.{lang}.md")))
                .map_err(|e| e.to_string())?;
            if actual != complete
                || manifest["content_hashes"][format!("prompt.{lang}.md")]
                    != bytes_hash(actual.as_bytes())
            {
                errors.push(json!(format!(
                    "{lang} 完整正文或摘要与当前编译结果不一致。"
                )));
            }
        }
    }
    Ok(
        json!({"valid":errors.is_empty(),"requires_resources":true,"errors":errors,"fingerprint":resolved.report["fingerprint"],"dependencies":resolved.report["dependencies"]}),
    )
}
