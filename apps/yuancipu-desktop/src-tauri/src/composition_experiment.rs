// The caller owns the repository lock. Preview never writes or registers a version.
fn experiment_resolution(
    root: &Path,
    id: &str,
    version: &str,
    supplied: Option<&Value>,
) -> Result<(Resolved, Value), String> {
    let mut resolved = parent_resolution(root, id, version)?;
    assert_buildable(&resolved)?;
    let mut rules = json!({});
    for lang in LANGUAGES {
        rules[lang] = json!({});
        for (name, body) in render_modules(&resolved, lang)? {
            if !generated_resource_module(&name) {
                rules[lang][&name] = json!(if name == "38-fit-resolution.md" {
                    legacy_fit_rules(&body, lang)?
                } else {
                    body
                });
            }
        }
    }
    if let Some(input) = supplied {
        if !input.is_null() {
            let object = input.as_object().ok_or("双语规则源必须是对象。")?;
            if object.len() != 2 || LANGUAGES.iter().any(|lang| !object.contains_key(*lang)) {
                return Err("规则源必须同时包含 zh-CN 和 en-US。".into());
            }
            for lang in LANGUAGES {
                let modules = input[lang].as_object().ok_or("语言规则源必须是对象。")?;
                let expected = rules[lang].as_object().ok_or("缺少规则源。")?;
                if modules.len() != expected.len()
                    || modules.keys().any(|name| !expected.contains_key(name))
                {
                    return Err(format!(
                        "{lang} 规则模块不完整或包含生成模块；不能改写资源产物。"
                    ));
                }
                for (name, body) in modules {
                    let value = body
                        .as_str()
                        .ok_or("规则正文必须是文本。")?
                        .replace("\r\n", "\n");
                    if value.trim().is_empty() || value.len() > 2 * 1024 * 1024 {
                        return Err(format!("规则 {lang}/{name} 为空或超过2MiB。"));
                    }
                    if name == "38-fit-resolution.md"
                        && (value.contains("\n\n本次版型卡:")
                            || value.contains("\n\nEmbedded fit card:"))
                    {
                        return Err("版型规则源混入生成卡片；请只编辑规则。".into());
                    }
                    if text(&rules[lang], name).trim() != value.trim() {
                        resolved.report["base_hashes"][format!("iteration_rules/{lang}/{name}")] =
                            json!(bytes_hash(value.as_bytes()));
                    }
                    rules[lang][name] = json!(value);
                }
            }
        }
    }
    for lang in LANGUAGES {
        for (name, body) in rules[lang].as_object().ok_or("规则源无效。")? {
            resolved.base_modules.insert(
                format!("source/modules/{lang}/{name}"),
                body.as_str().ok_or("规则源不是文本。")?.to_owned(),
            );
        }
    }
    // The initial render already adapted the interface rules. Respect edited rule sources,
    // including action compatibility, just as finalization of a canonical fusion does.
    resolved.base_manifest["source_architecture_contract"]["architecture"] = json!(ARCHITECTURE);
    update_fingerprint(&mut resolved);
    Ok((resolved, rules))
}

pub(crate) fn experiment_preview(
    root: &Path,
    prompt_id: &str,
    version: &str,
    rule_sources: Option<&Value>,
) -> Result<Value, String> {
    let (directory, manifest) = registered_version(root, prompt_id, version)?;
    if !has_resource_binding(&directory, &manifest) {
        if rule_sources.is_some_and(|v| !v.is_null() && v.as_object().is_none_or(|m| !m.is_empty()))
        {
            return Err("普通提示词不接受资源规则模块。".into());
        }
        let mut draft = json!({});
        for lang in LANGUAGES {
            let fallback = format!("prompt.{lang}.md");
            let file = manifest["files"][lang].as_str().unwrap_or(&fallback);
            draft[lang] = json!(fs::read_to_string(safe_join(&directory, file)?)
                .map_err(|e| format!("缺少{lang}提示词：{e}"))?);
        }
        return Ok(
            json!({"draft":draft,"resourceBound":false,"ruleSources":{},"resourceFingerprint":null,"resourceRecipe":null,"resourceSnapshot":null}),
        );
    }
    let (resolved, rules) = experiment_resolution(root, prompt_id, version, rule_sources)?;
    let mut draft = json!({});
    let mut generated = json!({});
    for lang in LANGUAGES {
        let mut body = format!("# {prompt_id}@{version}#{lang}\n\nLifecycle: experiment\nBATCH_VARIATION_CODE: {}\nFIT_REFERENCE: {}#revision-{}\n\n", text(&resolved.recipe,"variation_code"),text(&resolved.fit,"id"),resolved.fit["revision"]);
        generated[lang] = json!({});
        for (name, contents) in render_modules(&resolved, lang)? {
            body.push_str(&contents);
            body.push('\n');
            generated[lang][name] = json!(contents);
        }
        draft[lang] = json!(body);
    }
    // Freeze actual current content now, not at retain-time after cards may have changed.
    let snapshot = json!({"schemaVersion":1,"recipe":resolved.recipe,"cards":resolved.cards,"fit":resolved.fit,
        "report":resolved.report,"rulePack":resolved.rule_pack,"generatedModules":generated,
        "resourceStandard":resource_specification::load(root)?,"ruleSources":rules});
    let after = experiment_resolution(root, prompt_id, version, rule_sources)?.0;
    if after.report["fingerprint"] != resolved.report["fingerprint"] {
        return Err("预览期间资源发生变化，请重试；未保存过期试稿。".into());
    }
    Ok(
        json!({"draft":draft,"resourceBound":true,"ruleSources":rules,"resourceFingerprint":resolved.report["fingerprint"],"resourceRecipe":resolved.recipe,"resourceSnapshot":snapshot}),
    )
}

pub(crate) fn stage_experiment_version(
    root: &Path,
    prompt_id: &str,
    parent_version: &str,
    target_version: &str,
    rule_sources: Option<&Value>,
    expected_fingerprint: &str,
    stage: &Path,
) -> Result<Value, String> {
    semantic_version(target_version)?;
    let version_parts = |v: &str| {
        v.split('.')
            .map(|n| n.parse::<u64>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    if version_parts(target_version) <= version_parts(parent_version) {
        return Err("保留版本必须高于父版本。".into());
    }
    let relative = stage
        .strip_prefix(root)
        .map_err(|_| "归档暂存目录必须位于仓库内。")?;
    let relative = relative
        .to_str()
        .ok_or("暂存路径无效。")?
        .replace('\\', "/");
    if !relative.starts_with(".fr-meta-prompt/") || stage.join("manifest.json").exists() {
        return Err("只能生成到新的本机归档暂存目录，不能覆盖正式版本。".into());
    }
    safe_join(root, &relative)?;
    let (mut resolved, rules) =
        experiment_resolution(root, prompt_id, parent_version, rule_sources)?;
    if expected_fingerprint.is_empty() || resolved.report["fingerprint"] != expected_fingerprint {
        return Err("资源或规则已变化，请生成新试验修订并测试后再保留。".into());
    }
    resolved.recipe["id"] = json!(unique("CMP"));
    resolved.recipe["name"] = json!(format!("保留试验 {prompt_id}@{target_version}"));
    update_fingerprint(&mut resolved);
    fs::create_dir_all(stage).map_err(|e| e.to_string())?;
    for lang in LANGUAGES {
        for (name, body) in rules[lang].as_object().ok_or("规则源无效。")? {
            write_bytes(
                &stage.join(format!("source/rules/{lang}/{name}")),
                body.as_str().ok_or("规则源无效。")?.as_bytes(),
            )?;
        }
    }
    let package = render_package(stage, &resolved, target_version, None, true)?;
    let mut recipe = resolved.recipe.clone();
    carry_history(&mut recipe, None);
    recipe["last_build"] = json!({"prompt_id":prompt_id,"version":target_version,"path":format!("prompts/{prompt_id}/versions/{target_version}"),"fingerprint":resolved.report["fingerprint"],"dependencies":resolved.report["dependencies"],"expanded_ids":resolved.report["expanded_ids"],"built_at":timestamp(),"artifact_hashes":package["report"]["artifacts"]});
    if experiment_resolution(root, prompt_id, parent_version, rule_sources)?
        .0
        .report["fingerprint"]
        != expected_fingerprint
    {
        return Err("生成期间资源发生变化，归档候选未登记。".into());
    }
    fn files(dir: &Path, base: &Path, out: &mut Vec<Value>) -> Result<(), String> {
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
                files(&entry.path(), base, out)?;
            } else {
                out.push(json!({"path":entry.path().strip_prefix(base).map_err(|e|e.to_string())?.to_string_lossy().replace('\\',"/"),"sha256":bytes_hash(&fs::read(entry.path()).map_err(|e|e.to_string())?)}));
            }
        }
        Ok(())
    }
    let mut artifacts = vec![];
    files(stage, stage, &mut artifacts)?;
    let mut repository_files = BTreeSet::new();
    repository_files.insert("config/resource-card-standard.json".to_owned());
    let standard = read_json(&root.join("config/resource-card-standard.json"))?;
    for key in ["specification_path", "schema_path"] {
        repository_files.insert(text(&standard, key).to_owned());
    }
    for dep in resolved.report["dependencies"]
        .as_array()
        .ok_or("缺少资源依赖清单。")?
    {
        let category = match text(dep, "resource_type") {
            "action_card" => "action-cards",
            "action_set" => "action-sets",
            "fit_card" => "fit-cards",
            other => return Err(format!("不支持的资源依赖类型：{other}")),
        };
        let id = text(dep, "id");
        identifier(id)?;
        repository_files.insert(format!("resources/{category}/{id}/current.json"));
    }
    fn collect_repository_files(
        root: &Path,
        dir: &Path,
        out: &mut BTreeSet<String>,
    ) -> Result<(), String> {
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_symlink() {
                return Err("版本依赖包含链接，不能静默导入。".into());
            }
            if kind.is_dir() {
                collect_repository_files(root, &entry.path(), out)?;
            } else if !entry.file_name().to_string_lossy().contains(".tmp.") {
                out.insert(
                    entry
                        .path()
                        .strip_prefix(root)
                        .map_err(|e| e.to_string())?
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
        Ok(())
    }
    collect_repository_files(
        root,
        &registered_version(root, prompt_id, parent_version)?.0,
        &mut repository_files,
    )?;
    if root.join("config/tops-fusion-rules.json").exists() {
        repository_files.insert("config/tops-fusion-rules.json".to_owned());
        let rule_dir = root.join("config/prompt-rules/tops-fit-body-closure-v1");
        if rule_dir.exists() {
            collect_repository_files(root, &rule_dir, &mut repository_files)?;
        }
    }
    Ok(
        json!({"stagePath":stage.to_string_lossy(),"manifest":read_json(&stage.join("manifest.json"))?,"recipe":recipe,"report":package["report"],"draft":{"zh-CN":package["text_zh"],"en-US":package["text_en"]},"resourceFingerprint":resolved.report["fingerprint"],"dependencies":resolved.report["dependencies"],"files":artifacts,"repositoryFiles":repository_files}),
    )
}
