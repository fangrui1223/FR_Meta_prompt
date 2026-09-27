//! Retain a complete experiment as one visible draft and immutable execution
//! evidence. A durable plan separates local preservation from Git completion.
use crate::{composition, error::CommandError, experiments, resource_current};
use image::{GenericImage, Rgb, RgbImage};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

#[tauri::command]
pub async fn experiment_archive_command(
    repository_path: String,
    action: String,
    payload: Value,
) -> Result<Value, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = experiments::root_path(Path::new(&repository_path))?;
        dispatch(&root, &action, &payload)
    })
    .await
    .map_err(|e| CommandError::new("experiment_archive_worker", e.to_string(), true))?
    .map_err(|e| {
        CommandError::new(
            if e.contains("conflict") {
                "experiment_conflict"
            } else {
                "experiment_archive"
            },
            e,
            true,
        )
    })
}

pub(crate) fn dispatch(root: &Path, action: &str, payload: &Value) -> Result<Value, String> {
    let _lock = resource_current::lock_repository(root)?;
    match action {
        "overview" => overview(root),
        "retain" | "retry" => retain(root, payload, action == "retry"),
        "fork_pending" => fork_pending(root, payload),
        _ => Err("未知的成果保留操作。".into()),
    }
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}
fn array<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}
fn hash(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}
fn read(path: &Path) -> Result<Value, String> {
    experiments::read_json(path)
}
fn write(path: &Path, value: &Value) -> Result<(), String> {
    put(
        path,
        &serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?,
    )
}
fn now() -> String {
    experiments::timestamp()
}
fn safe(root: &Path, relative: &str) -> Result<PathBuf, String> {
    experiments::checked_path(root, relative)
}
fn token(value: &str) -> Result<&str, String> {
    if value.is_empty()
        || value.len() > 160
        || !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err("归档对象 ID 包含不安全字符。".into());
    }
    Ok(value)
}
fn bytes(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("读取 {} 失败：{e}", path.display()))
}
fn put(path: &Path, content: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("归档文件缺少目录。")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temporary = parent.join(format!("{}.tmp", experiments::unique(".archive-write")));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)
            .map_err(|e| e.to_string())?;
        file.write_all(content)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        fs::rename(&temporary, path).map_err(|e| format!("原子保存 {} 失败：{e}", path.display()))
    })();
    if temporary.exists() {
        let _ = fs::remove_file(&temporary);
    }
    result
}
fn hidden(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    #[cfg(not(windows))]
    {
        let _ = command;
    }
}
fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new("git");
    cmd.arg("-c")
        .arg("core.quotepath=false")
        .arg("-c")
        .arg("core.longpaths=true")
        .arg("-C")
        .arg(root)
        .args(args);
    hidden(&mut cmd);
    let output = cmd.output().map_err(|e| format!("无法运行 Git：{e}"))?;
    if !output.status.success() {
        return Err(format!(
            "Git {}：{}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output.stdout)
}
fn git_text(root: &Path, args: &[&str]) -> Result<String, String> {
    Ok(String::from_utf8_lossy(&git(root, args)?)
        .trim()
        .to_string())
}
fn head_json(root: &Path, relative: &str) -> Result<Value, String> {
    let data = git(root, &["show", &format!("HEAD:{relative}")])?;
    serde_json::from_slice(&data).map_err(|e| format!("Git 中 {relative} JSON 无效：{e}"))
}
fn head_has(root: &Path, relative: &str) -> bool {
    git(root, &["cat-file", "-e", &format!("HEAD:{relative}")]).is_ok()
}
fn required<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    let result = text(value, key);
    if result.is_empty() {
        Err(format!("缺少 {key}。"))
    } else {
        Ok(result)
    }
}
fn current<'a>(experiment: &'a Value) -> Result<&'a Value, String> {
    array(experiment, "revisions")
        .iter()
        .find(|r| text(r, "id") == text(experiment, "currentRevisionId"))
        .ok_or("找不到当前提示词修订。".into())
}
fn next_version(family: &Value) -> Result<String, String> {
    let mut largest = (0_u64, 0_u64, 0_u64);
    for version in array(family, "versions") {
        let parts: Vec<_> = text(version, "version").split('.').collect();
        if parts.len() == 3 {
            if let (Ok(a), Ok(b), Ok(c)) = (
                parts[0].parse::<u64>(),
                parts[1].parse::<u64>(),
                parts[2].parse::<u64>(),
            ) {
                largest = largest.max((a, b, c));
            }
        }
    }
    Ok(format!(
        "{}.{}.{}",
        largest.0,
        largest.1,
        largest.2.checked_add(1).ok_or("版本编号过大。")?
    ))
}
fn verify_image(root: &Path, image: &Value) -> Result<PathBuf, String> {
    token(required(image, "id")?)?;
    let path = safe(root, required(image, "path")?)?;
    let content = bytes(&path)?;
    if hash(&content).trim_start_matches("sha256:")
        != text(image, "sha256").trim_start_matches("sha256:")
    {
        return Err(format!(
            "图片发生变化，请重新导入：{}",
            text(image, "originalName")
        ));
    }
    let (width, height) =
        image::image_dimensions(&path).map_err(|e| format!("图片不可读取：{e}"))?;
    if Some(width as u64) != image["width"].as_u64()
        || Some(height as u64) != image["height"].as_u64()
    {
        return Err("图片尺寸与导入记录不一致。".into());
    }
    Ok(path)
}
fn preflight(root: &Path, experiment: &Value) -> Result<(), String> {
    if experiment
        .get("activeJobId")
        .and_then(Value::as_str)
        .is_some()
    {
        return Err("请先结束正在运行的 AI 讨论或修改，再保留这一轮。".into());
    }
    let revision = current(experiment)?;
    for language in ["zh-CN", "en-US"] {
        if text(&revision["draft"], language).trim().is_empty() {
            return Err("保留需要完整的中文和英文提示词。".into());
        }
    }
    let ids: BTreeSet<_> = array(experiment, "revisions")
        .iter()
        .map(|v| text(v, "id"))
        .collect();
    let groups: BTreeSet<_> = array(experiment, "referenceGroups")
        .iter()
        .map(|v| text(v, "id"))
        .collect();
    for rev in array(experiment, "revisions") {
        token(required(rev, "id")?)?;
        if rev["resourceBound"] == true && rev["resourceSnapshot"].is_null() {
            return Err(
                "资源执行稿缺少当时资源快照，不能以当前资源冒充，请恢复该修订证据。".into(),
            );
        }
    }
    for group in array(experiment, "referenceGroups") {
        token(required(group, "id")?)?;
        for image in array(group, "images") {
            let role = text(image, "role");
            if role.len() < 2
                || role.len() > 64
                || !role.as_bytes()[0].is_ascii_lowercase()
                || !role
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            {
                return Err("请为每张参考图选择明确职责后再保留。".into());
            }
            verify_image(root, image)?;
        }
    }
    for batch in array(experiment, "batches") {
        token(required(batch, "id")?)?;
        if !ids.contains(text(batch, "revisionId")) {
            return Err("结果批次缺少真实执行稿。".into());
        }
        if let Some(group) = batch["referenceGroupId"].as_str() {
            if !groups.contains(group) {
                return Err("结果批次引用不存在的参考组。".into());
            }
        }
        for image in array(batch, "images") {
            verify_image(root, image)?;
        }
    }
    if revision["resourceBound"] == true {
        let preview = composition::experiment_preview(
            root,
            text(experiment, "promptId"),
            text(experiment, "baseVersion"),
            Some(&revision["ruleSources"]),
        )?;
        if preview["resourceFingerprint"] != revision["resourceFingerprint"]
            || preview["draft"] != revision["draft"]
        {
            return Err(
                "资源内容已改变。请刷新资源并生成新修订后再保留；旧批次仍保留原执行稿。".into(),
            );
        }
    }
    git_text(root, &["symbolic-ref", "--quiet", "HEAD"])?;
    if !git_text(root, &["diff", "--name-only", "--diff-filter=U"])?.is_empty() {
        return Err("Git 有未解决冲突，请先处理。".into());
    }
    let staged = git_text(root, &["diff", "--cached", "--name-only"])?;
    let family_path = format!("prompts/{}/", text(experiment, "promptId"));
    if staged
        .lines()
        .any(|p| p == "registry.json" || p.starts_with(&family_path))
    {
        return Err("归档目标已有暂存内容，请先处理这些暂存记录再保留。".into());
    }
    let base_path = format!("{family_path}versions/{}", text(experiment, "baseVersion"));
    let manifest = read(&safe(root, &format!("{base_path}/manifest.json"))?)?;
    if manifest["status"] == "released"
        && !git_text(
            root,
            &[
                "status",
                "--porcelain=v1",
                "--untracked-files=all",
                "--",
                &base_path,
            ],
        )?
        .is_empty()
    {
        return Err(
            "已发布父版本存在未提交改动，不能将这些改动混入保留，请先恢复其不可变边界。".into(),
        );
    }
    Ok(())
}

fn retain(root: &Path, payload: &Value, retry: bool) -> Result<Value, String> {
    let id = required(payload, "id")?;
    let mut experiment = experiments::read_experiment(root, id)?;
    let expected = payload["expectedRevision"]
        .as_u64()
        .ok_or("缺少 expectedRevision。")?;
    if experiment["revision"].as_u64() != Some(expected) {
        return Err("conflict：试验记录已改变，请刷新后重试。".into());
    }
    if experiment["archive"]["status"] == "complete" {
        return Ok(experiment);
    }
    if experiment["archive"]["supersededBy"].as_str().is_some() {
        return Err("这次未完成保留已派生为新的可编辑试验，请打开继续处理的试验。".into());
    }
    let folder = experiments::directory(root, id)?.join("archive");
    let plan_path = folder.join("plan.json");
    let pending = experiment["archive"]["status"] == "pending";
    if !pending {
        if retry {
            return Err("这一轮没有待完成的保留操作。".into());
        }
        preflight(root, &experiment)?;
        // Preparing files is still private. No registry or stable object is
        // published until this complete immutable plan is saved successfully.
        let plan = prepare(root, &experiment, &folder)?;
        write(&plan_path, &plan)?;
        experiment["archive"] = json!({"status":"pending","id":id,"path":plan["archivePath"],"primaryReference":plan["primaryReference"],"version":plan["version"],"error":null});
        experiment = experiments::write_experiment(root, &experiment, expected)?;
    }
    let plan = read(&plan_path)?;
    if text(&plan, "archiveId") != id {
        return Err("保留日志与试验身份不一致。".into());
    }
    match finish(root, &plan, &folder) {
        Ok(commit) => {
            experiment["archive"]["status"] = json!("complete");
            experiment["archive"]["commit"] = json!(commit);
            experiment["archive"]["error"] = Value::Null;
            experiment["status"] = json!("retained");
            let saved = experiments::write_experiment(
                root,
                &experiment,
                experiment["revision"].as_u64().ok_or("缺少修订号。")?,
            )?;
            // Failure here must not misrepresent a durable commit as lost.
            let _ = update_active_state(root, &plan);
            Ok(saved)
        }
        Err(error) => {
            experiment["archive"]["error"] = json!(error);
            experiments::write_experiment(
                root,
                &experiment,
                experiment["revision"].as_u64().ok_or("缺少修订号。")?,
            )
        }
    }
}

/// Explicit recovery does not erase the failed archive or rewrite any old
/// execution revision. Repeating the action resumes the same derived round.
fn fork_pending(root: &Path, payload: &Value) -> Result<Value, String> {
    let id = required(payload, "id")?;
    let mut old = experiments::read_experiment(root, id)?;
    let expected = payload["expectedRevision"]
        .as_u64()
        .ok_or("缺少 expectedRevision。")?;
    if old["revision"].as_u64() != Some(expected) {
        return Err("conflict：试验已改变，请刷新后恢复。".into());
    }
    if old["archive"]["status"] != "pending" {
        return Err("只有历史待完成的试验需要此恢复操作。".into());
    }
    if let Some(target) = old["archive"]["supersededBy"].as_str() {
        return experiments::read_experiment(root, target);
    }
    // Never advance a prepared transaction merely to unlock it. If CAS already
    // succeeded, reconcile that durable commit; otherwise only release a lock
    // whose exact journal and stopped owner prove it belongs to this archive.
    let folder = experiments::directory(root, id)?.join("archive");
    let recovered = if folder.join("git-journal.json").exists() {
        run_history(root, &folder.join("git-plan.json"), true)?["commit"]
            .as_str()
            .map(str::to_owned)
    } else {
        None
    };
    let target = old["archive"]["forkTarget"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| experiments::unique("EXP"));
    if old["archive"]["forkTarget"].is_null() {
        old["archive"]["forkTarget"] = json!(target);
        old = experiments::write_experiment(root, &old, expected)?;
    }
    let destination = experiments::directory(root, &target)?;
    let next = if destination.join("experiment.json").exists() {
        experiments::read_experiment(root, &target)?
    } else {
        let mut next = old.clone();
        next["id"] = json!(target);
        next["revision"] = json!(1);
        next["createdAt"] = json!(now());
        next["updatedAt"] = json!(now());
        next["title"] = json!(format!(
            "{} · 继续",
            text(&old, "title").chars().take(75).collect::<String>()
        ));
        next["status"] = json!("active");
        next["archive"] = json!({"status":"none"});
        next["activeJobId"] = Value::Null;
        next["pendingCandidateId"] = Value::Null;
        next["recovery"] = json!({"sourceExperimentId":id,"sourceArchivePath":old["archive"]["path"],"createdAt":now(),"note":"原保留计划和原始证据完整保留；当前轮次可继续修改。"});
        for container in ["referenceGroups", "batches"] {
            for group in next[container].as_array_mut().ok_or("试验图片结构无效。")? {
                for image in group["images"].as_array_mut().ok_or("试验图片结构无效。")? {
                    let source = verify_image(root, image)?;
                    let relative = format!(
                        ".fr-meta-prompt/yuancipu/experiments/{target}/assets/{}.{}",
                        text(image, "id"),
                        extension(&source)?
                    );
                    let path = safe(root, &relative)?;
                    if path.exists() {
                        if hash(&bytes(&path)?) != hash(&bytes(&source)?) {
                            return Err("恢复图片目录存在其他内容。".into());
                        }
                    } else {
                        put(&path, &bytes(&source)?)?;
                    }
                    image["path"] = json!(relative);
                }
            }
        }
        let revision = current(&old)?;
        if revision["resourceBound"] == true {
            match composition::experiment_preview(
                root,
                text(&old, "promptId"),
                text(&old, "baseVersion"),
                Some(&revision["ruleSources"]),
            ) {
                Ok(preview)
                    if preview["resourceFingerprint"] != revision["resourceFingerprint"]
                        || preview["draft"] != revision["draft"] =>
                {
                    experiments::append_revision(
                        &mut next,
                        &preview,
                        "从未完成保留恢复，按当前资源派生新修订；旧批次执行稿保持不变。",
                    )?;
                }
                Ok(_) => {}
                Err(error) => {
                    next["recovery"]["resourceRefreshError"] = json!(error);
                }
            }
        }
        experiments::initialize_experiment(root, &next)?
    };
    old["archive"]["supersededBy"] = json!(target);
    old["archive"]["resolution"] = json!("forked");
    old["archive"]["error"] = json!(format!(
        "已恢复为可编辑试验 {target}；原保留计划和证据仍完整保留。"
    ));
    if let Some(commit) = recovered {
        old["archive"]["status"] = json!("complete");
        old["archive"]["commit"] = json!(commit);
        old["status"] = json!("retained");
    } else {
        old["status"] = json!("ended");
    }
    experiments::write_experiment(root, &old, old["revision"].as_u64().ok_or("缺少修订号。")?)?;
    Ok(next)
}

fn list_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    fn visit(path: &Path, output: &mut Vec<PathBuf>) -> Result<(), String> {
        let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                return Err("归档目录中禁止链接。".into());
            }
        }
        if metadata.file_type().is_symlink() {
            return Err("归档目录中禁止链接。".into());
        }
        if metadata.is_dir() {
            for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
                visit(&entry.map_err(|e| e.to_string())?.path(), output)?;
            }
        } else if metadata.is_file() {
            output.push(path.to_path_buf());
        }
        Ok(())
    }
    let mut result = Vec::new();
    visit(root, &mut result)?;
    result.sort();
    Ok(result)
}
fn copy_file(source: &Path, stage: &Path, relative: &str) -> Result<(), String> {
    put(&safe(stage, relative)?, &bytes(source)?)
}
fn copy_directory(source: &Path, stage: &Path, prefix: &str) -> Result<(), String> {
    for file in list_files(source)? {
        let relative = file
            .strip_prefix(source)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        if relative.contains(".tmp.") || relative.ends_with(".tmp") {
            continue;
        }
        copy_file(&file, stage, &format!("{prefix}/{relative}"))?;
    }
    Ok(())
}
fn extension(path: &Path) -> Result<String, String> {
    let value = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(value.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return Err("归档图片格式不受支持。".into());
    }
    Ok(value)
}
fn contact_sheet(paths: &[PathBuf], target: &Path) -> Result<usize, String> {
    let count = paths.len().min(64);
    if count == 0 {
        return Ok(0);
    }
    let columns = (count as f64).sqrt().ceil() as u32;
    let rows = (count as u32).div_ceil(columns);
    let mut board = RgbImage::from_pixel(columns * 160, rows * 180, Rgb([242, 242, 242]));
    for (i, path) in paths.iter().take(count).enumerate() {
        let thumbnail = image::open(path)
            .map_err(|e| e.to_string())?
            .thumbnail(152, 172)
            .to_rgb8();
        let x = i as u32 % columns * 160 + (160 - thumbnail.width()) / 2;
        let y = i as u32 / columns * 180 + (180 - thumbnail.height()) / 2;
        board
            .copy_from(&thumbnail, x, y)
            .map_err(|e| e.to_string())?;
    }
    fs::create_dir_all(target.parent().ok_or("预览目录无效。")?).map_err(|e| e.to_string())?;
    board.save(target).map_err(|e| e.to_string())?;
    Ok(count)
}
fn new_run_id(root: &Path, registry: &Value, used: &mut BTreeSet<String>, date: &str) -> String {
    let prefix = format!("RUN-{}-", date.replace('-', ""));
    let mut index = 1;
    loop {
        let candidate = format!("{prefix}{index:03}");
        if !root.join("evaluations/runs").join(&candidate).exists()
            && !array(registry, "evaluation_runs")
                .iter()
                .any(|v| text(v, "run_id") == candidate)
            && used.insert(candidate.clone())
        {
            return candidate;
        }
        index += 1;
    }
}
fn new_case_id(root: &Path, registry: &Value, used: &mut BTreeSet<String>, date: &str) -> String {
    let prefix = format!("CASE-EXP-{}-", date.replace('-', ""));
    let mut index = 1;
    loop {
        let candidate = format!("{prefix}{index:03}");
        if !root.join("evaluations/cases").join(&candidate).exists()
            && !array(registry, "evaluation_cases")
                .iter()
                .any(|v| text(v, "case_id") == candidate)
            && used.insert(candidate.clone())
        {
            return candidate;
        }
        index += 1;
    }
}
fn prepare(root: &Path, experiment: &Value, folder: &Path) -> Result<Value, String> {
    let registry = read(&root.join("registry.json"))?;
    let family_id = required(experiment, "promptId")?;
    let family = array(&registry, "prompt_families")
        .iter()
        .find(|v| text(v, "prompt_id") == family_id)
        .ok_or("Prompt 家族未登记。")?;
    let base = array(family, "versions")
        .iter()
        .find(|v| text(v, "version") == text(experiment, "baseVersion"))
        .ok_or("父版本未登记。")?;
    let version = next_version(family)?;
    let version_path = format!("{}/versions/{version}", text(family, "path"));
    if safe(root, &version_path)?.exists() {
        return Err("conflict：拟保留版本目录已存在，请刷新。".into());
    }
    let id = token(required(experiment, "id")?)?;
    let archive_path = format!("evaluations/experiments/{id}");
    if safe(root, &archive_path)?.exists() {
        return Err("存在同名已保留成果但本机缺少恢复状态，请先核对归档日志。".into());
    }
    let stage = folder.join(format!("stage-{}", experiments::unique("A")));
    fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
    let timestamp = now();
    let date = timestamp.get(..10).ok_or("日期无效。")?;
    let revision = current(experiment)?;
    let mut compositions = Vec::new();
    let mut repository_files = Vec::new();
    let mut manifest;
    if revision["resourceBound"] == true {
        let package = composition::stage_experiment_version(
            root,
            family_id,
            text(experiment, "baseVersion"),
            &version,
            Some(&revision["ruleSources"]),
            text(revision, "resourceFingerprint"),
            &stage.join(&version_path),
        )?;
        manifest = package["manifest"].clone();
        if package["recipe"].is_object() {
            let recipe = &package["recipe"];
            let recipe_id = required(recipe, "id")?;
            let recipe_path = format!("compositions/{recipe_id}.json");
            write(&safe(&stage, &recipe_path)?, recipe)?;
            compositions.push(json!({"id":recipe_id,"name":recipe["name"],"path":recipe_path,"updated_at":timestamp}));
        }
        for path in array(&package, "repositoryFiles") {
            if let Some(path) = path.as_str() {
                repository_files.push(path.to_string());
            }
        }
    } else {
        manifest = read(&safe(root, required(base, "manifest")?)?)?;
        for language in ["zh-CN", "en-US"] {
            put(
                &stage
                    .join(&version_path)
                    .join(format!("prompt.{language}.md")),
                text(&revision["draft"], language)
                    .replace("\r\n", "\n")
                    .as_bytes(),
            )?;
        }
    }
    let iteration = &experiment["iterationRecord"];
    manifest["prompt_id"] = json!(family_id);
    manifest["version"] = json!(version);
    manifest["parent_version"] = experiment["baseVersion"].clone();
    manifest["status"] = json!("draft");
    manifest["created_at"] = json!(date);
    manifest["source_language"] = json!("zh-CN");
    manifest["synced_languages"] = json!(["en-US"]);
    manifest["files"] = json!({"zh-CN":"prompt.zh-CN.md","en-US":"prompt.en-US.md"});
    let mut content_hashes = if revision["resourceBound"] == true {
        manifest["content_hashes"]
            .as_object()
            .cloned()
            .unwrap_or_default()
    } else {
        Map::new()
    };
    for language in ["zh-CN", "en-US"] {
        let name = format!("prompt.{language}.md");
        content_hashes.insert(
            name.clone(),
            json!(hash(&bytes(&stage.join(&version_path).join(&name))?)),
        );
    }
    manifest["content_hashes"] = json!(content_hashes);
    manifest["initial_evaluation_evidence_status"] = json!("untested");
    manifest["experiment_id"] = json!(id);
    manifest["change_summary"] = json!("Retain a complete experiment as a bilingual draft; execution snapshots preserve each batch's actual prompt. Not published or recommended.");
    let reason = if text(iteration, "reason").trim().is_empty() {
        format!(
            "用户主动保留试验“{}”的当前双语提示词及整轮证据。",
            text(experiment, "title")
        )
    } else {
        text(iteration, "reason").to_string()
    };
    manifest["iteration_record"] = json!({"reason":reason,"actual_changes":array(iteration,"actualChanges"),"solved_issues":array(iteration,"confirmedImprovements"),"remaining_issues":array(iteration,"remainingIssues"),"evidence_type":"user_retained_experiment","experiment_id":id,"compatibility":"保留整轮资料；维持草稿状态，不发布、不推荐。"});
    write(&stage.join(&version_path).join("manifest.json"), &manifest)?;
    let primary = format!("{family_id}@{version}#zh-CN");
    let primary_refs = json!({"zh-CN":primary,"en-US":format!("{family_id}@{version}#en-US")});
    let mut artifacts = Vec::new();
    for rev in array(experiment, "revisions") {
        let rev_id = token(required(rev, "id")?)?;
        let relative = format!("{archive_path}/revisions/{rev_id}");
        let mut hashes = Map::new();
        for language in ["zh-CN", "en-US"] {
            let name = format!("prompt.{language}.md");
            let body = text(&rev["draft"], language).as_bytes();
            put(&stage.join(&relative).join(&name), body)?;
            hashes.insert(name, json!(hash(body)));
        }
        let resource_file = if rev["resourceBound"] == true {
            write(
                &stage.join(&relative).join("resource-snapshot.json"),
                &rev["resourceSnapshot"],
            )?;
            Some("resource-snapshot.json")
        } else {
            None
        };
        let artifact = json!({"reference":format!("{id}@{rev_id}"),"experiment_id":id,"revision_id":rev_id,"path":relative,"files":{"zh-CN":"prompt.zh-CN.md","en-US":"prompt.en-US.md"},"content_hashes":hashes,"resource_snapshot":resource_file});
        write(
            &stage.join(&relative).join("revision.json"),
            &json!({"schema_version":1,"artifact":artifact,"created_at":rev["createdAt"],"reason":rev["reason"],"resource_fingerprint":rev["resourceFingerprint"],"resource_recipe":rev["resourceRecipe"],"rule_sources":rev["ruleSources"]}),
        )?;
        artifacts.push(artifact);
    }
    let role_catalog = experiments::list_roles(root, family_id)?;
    let mut cases = Vec::new();
    let mut groups = Vec::new();
    let mut case_ids = BTreeSet::new();
    let mut group_cases = BTreeMap::new();
    for group in array(experiment, "referenceGroups") {
        let mut group_images = Vec::new();
        if array(group, "images").is_empty() {
            groups.push(
                json!({"id":group["id"],"title":group["title"],"case_reference":null,"images":[]}),
            );
            continue;
        }
        let case_id = new_case_id(root, &registry, &mut case_ids, date);
        let path = format!("evaluations/cases/{case_id}/1.0.0");
        let mut roles: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        let mut hashes = Map::new();
        let mut originals = Vec::new();
        let mut signature = Vec::new();
        for image in array(group, "images") {
            let source = verify_image(root, image)?;
            let role = text(image, "role");
            let entries = roles.entry(role.to_string()).or_default();
            let file = format!(
                "references/{role}/{:04}-{}.{}",
                entries.len() + 1,
                text(image, "id"),
                extension(&source)?
            );
            copy_file(&source, &stage, &format!("{path}/{file}"))?;
            let image_hash = text(image, "sha256").trim_start_matches("sha256:");
            entries.push(json!({"sequence":entries.len()+1,"path":file,"file_name":Path::new(&file).file_name().unwrap().to_string_lossy(),"width":image["width"],"height":image["height"],"bytes":fs::metadata(&source).map_err(|e|e.to_string())?.len(),"sha256":image_hash}));
            hashes.insert(file.clone(), json!(format!("sha256:{image_hash}")));
            signature.extend_from_slice(format!("{role}:{image_hash}\n").as_bytes());
            originals.push(source);
            let mut stored = image.clone();
            stored["path"] = json!(format!("{path}/{file}"));
            group_images.push(stored);
        }
        let mut definitions = Map::new();
        for role in roles.keys() {
            let label = array(&role_catalog, "roles")
                .iter()
                .find(|v| text(v, "id") == role)
                .map(|v| text(v, "label"))
                .filter(|s| !s.is_empty())
                .unwrap_or(role);
            definitions.insert(
                role.clone(),
                json!({"display_name":label,"description":"试验中指定的参考职责","required":true}),
            );
        }
        let count = contact_sheet(&originals, &stage.join(&path).join("reference-board.jpg"))?;
        let signature = hash(&signature).trim_start_matches("sha256:").to_string();
        let case = json!({"schema_version":2,"case_id":case_id,"version":"1.0.0","status":"released","title":group["title"],"created_at":date,"prompt_family":family_id,"domain":"experiment","subject":"user_reference_group","reference_signature_version":2,"reference_signature":signature,"required_reference_roles":roles.keys().collect::<Vec<_>>(),"reference_role_definitions":definitions,"reference_roles":roles,"reference_board":"reference-board.jpg","reference_board_preview_count":count,"content_hashes":hashes,"experiment_id":id,"reference_group_id":group["id"],"notes":"原始参考图片完整保留；参考板最多预览前64张。"});
        write(&stage.join(&path).join("case.json"), &case)?;
        cases.push(json!({"case_id":case_id,"version":"1.0.0","status":"released","title":group["title"],"created_at":date,"prompt_family":family_id,"reference_signature_version":2,"reference_signature":signature,"reference_count":originals.len(),"path":path,"reference_board":format!("{path}/reference-board.jpg")}));
        let reference = format!("{case_id}@1.0.0");
        group_cases.insert(text(group, "id").to_string(), reference.clone());
        groups.push(json!({"id":group["id"],"title":group["title"],"case_reference":reference,"images":group_images}));
    }
    let mut runs = Vec::new();
    let mut batches = Vec::new();
    let mut run_ids = BTreeSet::new();
    for batch in array(experiment, "batches") {
        let artifact = artifacts
            .iter()
            .find(|v| text(v, "revision_id") == text(batch, "revisionId"))
            .ok_or("批次执行稿丢失。")?;
        let case = group_cases.get(text(batch, "referenceGroupId"));
        if array(batch, "images").is_empty() {
            batches.push(json!({"id":batch["id"],"title":batch["title"],"execution_reference":artifact["reference"],"case_reference":case,"run_ids":[],"images":[]}));
            continue;
        }
        let mut stored_images = Vec::new();
        let mut batch_run_ids = Vec::new();
        // Internal legacy Run identifiers use two digits. Preserve an
        // unlimited user batch by partitioning only its storage mapping.
        for (part, images) in array(batch, "images").chunks(60).enumerate() {
            let run_id = new_run_id(root, &registry, &mut run_ids, date);
            let path = format!("evaluations/runs/{run_id}");
            let mut results = Map::new();
            let mut shot_keys = Vec::new();
            let mut originals = Vec::new();
            for (number, image) in images.iter().enumerate() {
                let source = verify_image(root, image)?;
                let key = format!("{:02}", number + 1);
                let relative = format!(
                    "generated-images/{key}-{}.{}",
                    text(image, "id"),
                    extension(&source)?
                );
                copy_file(&source, &stage, &format!("{path}/{relative}"))?;
                results.insert(key.clone(),json!({"status":"generated","image":relative,"prompt":null,"sha256":text(image,"sha256").trim_start_matches("sha256:"),"width":image["width"],"height":image["height"],"bytes":fs::metadata(&source).map_err(|e|e.to_string())?.len(),"notes":"","source_image_id":image["id"],"source_shot":image["shot"]}));
                shot_keys.push(key);
                originals.push(source);
                stored_images.push(json!({"id":image["id"],"path":format!("{path}/{relative}"),"shot":image["shot"],"original_name":image["originalName"],"sha256":image["sha256"]}));
            }
            let preview_count =
                contact_sheet(&originals, &stage.join(&path).join("contact-sheet.jpg"))?;
            let execution = text(batch, "executedPrompt");
            let output = if !execution.trim().is_empty() {
                put(
                    &stage
                        .join(&path)
                        .join("reasoning-output/complete-output.md"),
                    execution.as_bytes(),
                )?;
                Some("reasoning-output/complete-output.md")
            } else {
                None
            };
            let equal = ["prompt.zh-CN.md", "prompt.en-US.md"]
                .iter()
                .all(|name| artifact["content_hashes"][name] == manifest["content_hashes"][name]);
            let prompt = if equal { Some(primary.as_str()) } else { None };
            let run = json!({"schema_version":1,"run_id":run_id,"status":"complete","run_mode":"full","created_at":date,"prompt_reference":prompt,"primary_prompt_reference":primary,"experiment_id":id,"batch_id":batch["id"],"execution_reference":artifact["reference"],"execution_artifact":artifact,"case_reference":case,"reference_evidence_status":if case.is_some(){"linked"}else{"unlinked"},"reasoning_model":{"provider":"","model":"","settings":{}},"image_generation":{"platform":text(batch,"platform"),"model":text(batch,"model"),"settings":{},"seed_available":false},"prompt_artifacts":{"complete_output":output,"completeness":if output.is_some(){"full"}else{"unparsed"},"individual_prompt_directory":null},"contact_sheet":"contact-sheet.jpg","contact_sheet_preview_count":preview_count,"shot_contract":{"total_shots":shot_keys.len(),"planned_shots":shot_keys,"selected_for_test":shot_keys,"generated_shots":shot_keys,"measurement_basis":"received_outputs","coverage":{"generated_count":shot_keys.len(),"contract_total":shot_keys.len(),"ratio":1.0}},"shot_results":results,"evaluation":{"evidence_status":"full-visual-tested","stability_status":"not_assessed","ai_score":null,"human_score":null},"notes":"用户保留的整轮结果；内部编号仅标识接收图片，不代表受控镜头配额。整轮满意度不换算为逐Run评分。"});
            write(&stage.join(&path).join("run.json"), &run)?;
            runs.push(json!({"run_id":run_id,"status":"complete","run_mode":"full","created_at":date,"path":path,"prompt_reference":prompt,"primary_prompt_reference":primary,"experiment_id":id,"execution_reference":artifact["reference"],"execution_artifact":artifact,"case_reference":case,"reference_evidence_status":if case.is_some(){"linked"}else{"unlinked"},"contact_sheet":format!("{path}/contact-sheet.jpg"),"coverage":1.0,"generated_shots":shot_keys,"prompt_artifact_completeness":if output.is_some(){"full"}else{"unparsed"}}));
            // coverage describes received files only. No external generation plan
            // was supplied, so it is not a nine-shot coverage or stability claim.
            let run_file = stage.join(&path).join("run.json");
            let mut saved_run = read(&run_file)?;
            saved_run["batch_part"] = json!(part + 1);
            saved_run["received_output_count"] = json!(images.len());
            saved_run["planned_coverage_status"] = json!("not_assessed");
            write(&run_file, &saved_run)?;
            if let Some(entry) = runs.last_mut() {
                entry["measurement_basis"] = json!("received_outputs");
                entry["received_output_count"] = json!(images.len());
                entry["planned_coverage_status"] = json!("not_assessed");
            }
            batch_run_ids.push(run_id);
        }
        batches.push(json!({"id":batch["id"],"title":batch["title"],"execution_reference":artifact["reference"],"case_reference":case,"run_ids":batch_run_ids,"images":stored_images}));
    }
    let index = json!({"schema_version":1,"experiment_id":id,"title":experiment["title"],"created_at":experiment["createdAt"],"retained_at":timestamp,"primary_prompt_reference":primary,"primary_prompt_references":primary_refs,"base_prompt_reference":format!("{}@{}#zh-CN",family_id,text(experiment,"baseVersion")),"current_revision_id":experiment["currentRevisionId"],"revisions":artifacts,"reference_groups":groups,"batches":batches,"human_rating":{"grade":experiment["rating"],"feedback":experiment["feedback"],"reviewed_at":if experiment["rating"].is_null(){Value::Null}else{json!(timestamp)},"scope":"whole_experiment"},"assessment_history":experiment["assessmentHistory"],"iteration_record":{"reason":reason,"actual_changes":array(iteration,"actualChanges"),"solved_issues":array(iteration,"confirmedImprovements"),"remaining_issues":array(iteration,"remainingIssues")},"stability":{"status":"not_assessed","reason":"整轮可能含不同参考、执行稿和重试，未将满意度视为受控比较或统计稳定性。"},"messages":experiment["messages"]});
    write(&stage.join(&archive_path).join("index.json"), &index)?;
    // Copy newly required ancestors, never sweep unrelated working changes.
    let committed = head_json(root, "registry.json")?;
    let committed_family = array(&committed, "prompt_families")
        .iter()
        .find(|v| text(v, "prompt_id") == family_id);
    let mut ancestors = Vec::new();
    let mut walk = text(experiment, "baseVersion").to_string();
    let mut visited = BTreeSet::new();
    while !walk.is_empty() {
        if !visited.insert(walk.clone()) {
            return Err("父版本链存在循环。".into());
        }
        if committed_family.is_some_and(|f| {
            array(f, "versions")
                .iter()
                .any(|v| text(v, "version") == walk)
        }) {
            break;
        }
        let record = array(family, "versions")
            .iter()
            .find(|v| text(v, "version") == walk)
            .ok_or("父版本链未完整登记。")?;
        copy_directory(
            &safe(root, required(record, "path")?)?,
            &stage,
            text(record, "path"),
        )?;
        let old = read(&safe(root, required(record, "manifest")?)?)?;
        ancestors.push(record.clone());
        walk = text(&old, "parent_version").to_string();
    }
    // The selected current resources and compiler inputs are necessary
    // dependencies of this newly built version. Only this explicit compiler
    // list is included; unrelated cards and working changes are not swept in.
    for relative in repository_files {
        let source = safe(root, &relative)?;
        if source.is_dir() {
            copy_directory(&source, &stage, &relative)?;
        } else {
            copy_file(&source, &stage, &relative)?;
        }
    }
    for revision in array(experiment, "revisions") {
        preserve_source_assets(root, &stage, &revision["resourceSnapshot"])?;
    }
    let version_record = json!({"version":version,"status":"draft","created_at":date,"path":version_path,"manifest":format!("{version_path}/manifest.json")});
    let marker = format!("<!-- experiment:{id} -->");
    let readme_append=format!("\n\n{marker}\n## 保留试验 {version}\n\n草稿：`{primary}` / `{}@{}#en-US`。父版本：`{}`。\n\n[整轮资料](../../{}/index.json)；每批以保存的执行稿为准。保留不代表发布或推荐。\n",family_id,version,text(experiment,"baseVersion"),archive_path);
    let changelog_append=format!("\n\n{marker}\n## {version} — {date}\n\n状态：draft；父版本：{}。\n\n原因：{}\n\n实际修改：{}\n\n兼容性：保留整轮提示词、参考与结果证据；历史批次保持各自执行稿，不发布、不推荐。\n",text(experiment,"baseVersion"),reason,array(iteration,"actualChanges").iter().filter_map(Value::as_str).collect::<Vec<_>>().join("；"));
    let mut family_seed = family.clone();
    family_seed["versions"] = json!([]);
    family_seed["latest_draft"] = Value::Null;
    family_seed["latest_release"] = Value::Null;
    family_seed["recommended_version"] = Value::Null;
    let files = file_manifest(&stage)?;
    let attr_marker = format!("# experiment:{id}");
    let mut attr_append = format!("\n{attr_marker}\n{archive_path}/revisions/** -text -eol\n");
    for run in &runs {
        attr_append.push_str(&format!(
            "{}/reasoning-output/** -text -eol\n",
            text(run, "path")
        ));
    }
    Ok(
        json!({"schemaVersion":1,"archiveId":id,"sourceRevision":experiment["revision"],"sourceFingerprint":hash(&serde_json::to_vec(experiment).map_err(|e|e.to_string())?),"stageRoot":stage,"archivePath":archive_path,"primaryReference":primary,"version":version,"versionPath":version_path,"promptId":family_id,"baseVersion":experiment["baseVersion"],"resourceBound":revision["resourceBound"],"familySeed":family_seed,"ancestorVersions":ancestors,"versionRecord":version_record,"cases":cases,"runs":runs,"compositions":compositions,"experimentRecord":{"experiment_id":id,"title":experiment["title"],"path":archive_path,"primary_prompt_reference":primary,"created_at":date},"documents":[{"path":format!("{}/README.md",text(family,"path")),"marker":marker,"append":readme_append},{"path":format!("{}/CHANGELOG.md",text(family,"path")),"marker":marker,"append":changelog_append},{"path":".gitattributes","marker":attr_marker,"append":attr_append}],"files":files,"createdAt":timestamp}),
    )
}

fn preserve_source_assets(root: &Path, stage: &Path, snapshot: &Value) -> Result<(), String> {
    fn collect(value: &Value, ids: &mut BTreeSet<String>) {
        match value {
            Value::String(s) if s.starts_with("SRC-") => {
                let id = s.split('@').next().unwrap_or(s);
                if token(id).is_ok() {
                    ids.insert(id.to_string());
                }
            }
            Value::Array(list) => {
                for item in list {
                    collect(item, ids)
                }
            }
            Value::Object(map) => {
                for item in map.values() {
                    collect(item, ids)
                }
            }
            _ => {}
        }
    }
    let mut ids = BTreeSet::new();
    collect(snapshot, &mut ids);
    for id in ids {
        let relative = format!("resources/source-assets/{id}");
        let folder = safe(root, &relative)?;
        if !folder.is_dir() {
            return Err(format!("执行资源引用的原图资料缺失：{id}"));
        }
        if !head_has(root, &format!("{relative}/manifest.json")) {
            copy_directory(&folder, stage, &relative)?;
        }
    }
    Ok(())
}

fn file_manifest(stage: &Path) -> Result<Vec<Value>, String> {
    list_files(stage)?.iter().map(|path|Ok(json!({"path":path.strip_prefix(stage).map_err(|e|e.to_string())?.to_string_lossy().replace('\\',"/"),"sha256":hash(&bytes(path)?)}))).collect()
}
fn merge_record(
    target: &mut Value,
    key: &str,
    item: &Value,
    identity: &[&str],
) -> Result<(), String> {
    if target.get(key).is_none() {
        target[key] = json!([]);
    }
    let list = target[key]
        .as_array_mut()
        .ok_or_else(|| format!("注册表 {key} 不是数组。"))?;
    if let Some(old) = list
        .iter()
        .find(|old| identity.iter().all(|k| old.get(*k) == item.get(*k)))
    {
        if old != item {
            return Err(format!(
                "conflict：登记对象已存在不同内容：{}",
                identity
                    .iter()
                    .map(|k| text(item, k))
                    .collect::<Vec<_>>()
                    .join("@")
            ));
        }
    } else {
        list.push(item.clone());
    }
    Ok(())
}
fn merge_registry(registry: &mut Value, plan: &Value) -> Result<(), String> {
    let family_id = text(plan, "promptId");
    let list = registry["prompt_families"]
        .as_array_mut()
        .ok_or("注册表缺少家族列表。")?;
    if !list.iter().any(|f| text(f, "prompt_id") == family_id) {
        list.push(plan["familySeed"].clone());
    }
    let family = list
        .iter_mut()
        .find(|f| text(f, "prompt_id") == family_id)
        .unwrap();
    for version in array(plan, "ancestorVersions") {
        merge_record(family, "versions", version, &["version"])?;
    }
    merge_record(family, "versions", &plan["versionRecord"], &["version"])?;
    family["latest_draft"] = plan["version"].clone();
    for (key, source, identity) in [
        ("evaluation_cases", "cases", vec!["case_id", "version"]),
        ("evaluation_runs", "runs", vec!["run_id"]),
        ("compositions", "compositions", vec!["id"]),
    ] {
        for item in array(plan, source) {
            merge_record(registry, key, item, &identity)?;
        }
    }
    merge_record(
        registry,
        "experiments",
        &plan["experimentRecord"],
        &["experiment_id"],
    )?;
    registry["updated_at"] = plan["createdAt"].clone();
    Ok(())
}
fn append_document(existing: &[u8], doc: &Value) -> Result<Vec<u8>, String> {
    let mut body = String::from_utf8(existing.to_vec()).map_err(|_| "家族文档不是 UTF-8。")?;
    if !body.contains(text(doc, "marker")) {
        body.push_str(text(doc, "append"));
    }
    Ok(body.into_bytes())
}
fn publish_local(root: &Path, plan: &Value) -> Result<(), String> {
    let stage = Path::new(required(plan, "stageRoot")?);
    for file in array(plan, "files") {
        let relative = required(file, "path")?;
        let source = safe(stage, relative)?;
        let content = bytes(&source)?;
        if hash(&content) != text(file, "sha256") {
            return Err(format!("归档暂存文件发生变化：{relative}"));
        }
        let target = safe(root, relative)?;
        if target.exists() {
            if bytes(&target)? != content {
                return Err(format!("conflict：归档目标已存在其他内容：{relative}"));
            }
        } else {
            put(&target, &content)?;
        }
    }
    // Metadata merges are repeatable. Unrelated working changes remain local.
    let mut registry = read(&root.join("registry.json"))?;
    merge_registry(&mut registry, plan)?;
    for doc in array(plan, "documents") {
        let target = safe(root, required(doc, "path")?)?;
        let old = if target.exists() {
            bytes(&target)?
        } else {
            Vec::new()
        };
        put(&target, &append_document(&old, doc)?)?;
    }
    write(&root.join("registry.json"), &registry)
}
fn finish(root: &Path, plan: &Value, folder: &Path) -> Result<String, String> {
    // A journal is written only after local publication and validation. Resume
    // its frozen transaction first, including a crash before update-ref, so a
    // later working edit cannot strand its owned index.lock.
    let git_plan_path = folder.join("git-plan.json");
    let journal = folder.join("git-journal.json");
    if journal.exists() {
        let log = read(&journal)?;
        if !text(&log, "branch").is_empty()
            && git_text(root, &["symbolic-ref", "--quiet", "HEAD"])? != text(&log, "branch")
        {
            return Err("恢复记录属于另一 Git 分支，请切回原分支后重试。".into());
        }
    }
    let prepared = if journal.exists() {
        let j = read(&journal)?;
        !text(&j, "commit").is_empty() && j["archiveId"] == plan["archiveId"]
    } else {
        false
    };
    if !prepared {
        publish_local(root, plan)?;
        let head = git_text(root, &["rev-parse", "HEAD"])?;
        let projection = folder.join(format!("projection-{}", experiments::unique("P")));
        fs::create_dir_all(&projection).map_err(|e| e.to_string())?;
        let stage = Path::new(required(plan, "stageRoot")?);
        for file in array(plan, "files") {
            let source = safe(stage, required(file, "path")?)?;
            let target = safe(&projection, text(file, "path"))?;
            fs::create_dir_all(target.parent().ok_or("暂存目录无效。")?)
                .map_err(|e| e.to_string())?;
            if fs::hard_link(&source, &target).is_err() {
                copy_file(&source, &projection, text(file, "path"))?;
            }
        }
        let mut registry = head_json(root, "registry.json")?;
        merge_registry(&mut registry, plan)?;
        write(&projection.join("registry.json"), &registry)?;
        for doc in array(plan, "documents") {
            let relative = required(doc, "path")?;
            let base = if head_has(root, relative) {
                git(root, &["show", &format!("HEAD:{relative}")])?
            } else {
                Vec::new()
            };
            put(&safe(&projection, relative)?, &append_document(&base, doc)?)?;
        }
        write(
            &git_plan_path,
            &json!({"schemaVersion":1,"archiveId":plan["archiveId"],"expectedHead":head,"stageRoot":projection,"files":file_manifest(&projection)?,"immutablePaths":array(plan,"files").iter().map(|f|f["path"].clone()).collect::<Vec<_>>(),"resourceBound":plan["resourceBound"],"promptId":plan["promptId"],"version":plan["version"],"executable":std::env::current_exe().map_err(|e|e.to_string())?}),
        )?;
    }
    let value = run_history(root, &git_plan_path, false)?;
    let commit = required(&value, "commit")?.to_string();
    let index_path = format!("{}/index.json", text(plan, "archivePath"));
    let committed_index: Value =
        serde_json::from_slice(&git(root, &["show", &format!("{commit}:{index_path}")])?)
            .map_err(|e| e.to_string())?;
    if committed_index["experiment_id"] != plan["archiveId"] {
        return Err("提交成果身份校验失败。".into());
    }
    Ok(commit)
}
fn run_history(root: &Path, git_plan_path: &Path, release_only: bool) -> Result<Value, String> {
    let script = root.join("scripts/Save-YuancipuExperimentHistory.ps1");
    if !script.exists() {
        return Err("缺少成果历史保存脚本，本机资料已保留。".into());
    }
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(script)
        .arg("-RepositoryRoot")
        .arg(root)
        .arg("-PlanPath")
        .arg(git_plan_path);
    if release_only {
        command.arg("-ReleasePreparedLock");
    }
    hidden(&mut command);
    let result = command
        .output()
        .map_err(|e| format!("无法建立本地历史：{e}"))?;
    if !result.status.success() {
        return Err(format!(
            "本机资料已保存，本地历史待完成：{}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    let output = String::from_utf8_lossy(&result.stdout);
    let value = output
        .lines()
        .rev()
        .find_map(|line| serde_json::from_str::<Value>(line).ok())
        .ok_or("历史保存返回无效，本机资料仍保留，请重试核对。")?;
    Ok(value)
}
fn update_active_state(root: &Path, plan: &Value) -> Result<(), String> {
    let path = root.join(".fr-meta-prompt/state.json");
    let mut state = if path.exists() {
        read(&path)?
    } else {
        json!({"schema_version":1,"pending_run_ids":[],"pending_git_commit":false})
    };
    let language = if text(&state, "active_language") == "en-US" {
        "en-US"
    } else {
        "zh-CN"
    };
    state["active_prompt_reference"] = json!(format!(
        "{}@{}#{language}",
        text(plan, "promptId"),
        text(plan, "version")
    ));
    state["active_language"] = json!(language);
    state["updated_at"] = json!(now());
    write(&path, &state)
}

fn overview(root: &Path) -> Result<Value, String> {
    let mut experiments_list = Vec::new();
    let mut other = BTreeMap::<String, Value>::new();
    let directory = root.join(".fr-meta-prompt/yuancipu/experiments");
    if directory.exists() {
        for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if !entry.file_type().map_err(|e| e.to_string())?.is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().to_string();
            match experiments::read_experiment(root, &id) {
                Ok(value) => experiments_list.push(value),
                Err(error) => {
                    other.insert(id.clone(),json!({"id":id,"title":format!("试验记录需恢复：{error}"),"status":"uncommitted","path":entry.path(),"fileCount":1,"actions":[]}));
                }
            }
        }
    }
    experiments_list.sort_by(|a, b| text(b, "updatedAt").cmp(text(a, "updatedAt")));
    let status = git(
        root,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?;
    let mut pending = BTreeMap::<String, Value>::new();
    let mut technical = BTreeMap::<String, Value>::new();
    let parts: Vec<_> = status
        .split(|b| *b == 0)
        .filter(|b| !b.is_empty())
        .collect();
    let mut index = 0;
    while index < parts.len() {
        let record = String::from_utf8_lossy(parts[index]);
        index += 1;
        if record.len() < 4 {
            continue;
        }
        if record.as_bytes()[0] == b'R' || record.as_bytes()[0] == b'C' {
            index += 1;
        }
        let path = &record[3..];
        let segments: Vec<_> = path.split('/').collect();
        let (map, key, title, state) =
            if path.starts_with("evaluations/runs/") && segments.len() > 2 {
                (
                    &mut pending,
                    segments[2].to_string(),
                    format!("测试资料 {}", segments[2]),
                    "pending_commit",
                )
            } else if is_technical(path) {
                (
                    &mut technical,
                    segments[0].to_string(),
                    format!("软件与技术文件：{}", segments[0]),
                    "technical",
                )
            } else {
                let key = if path.starts_with("prompts/")
                    && segments.len() > 3
                    && segments[2] == "versions"
                {
                    segments[..4].join("/")
                } else if segments.len() > 2
                    && (segments[0] == "resources" || segments[0] == "evaluations")
                {
                    segments[..3].join("/")
                } else {
                    path.to_string()
                };
                (
                    &mut other,
                    key.clone(),
                    format!("待建立历史：{key}"),
                    "uncommitted",
                )
            };
        let item=map.entry(key.clone()).or_insert_with(||json!({"id":key,"title":title,"status":state,"path":path,"fileCount":0,"actions":[]}));
        item["fileCount"] = json!(item["fileCount"].as_u64().unwrap_or(0) + 1);
    }
    let state_path = root.join(".fr-meta-prompt/state.json");
    if state_path.exists() {
        let state = read(&state_path)?;
        for id in array(&state, "pending_run_ids")
            .iter()
            .filter_map(Value::as_str)
        {
            if let Some(item) = pending.get_mut(id) {
                item["localStatePending"] = json!(true);
            } else {
                other.insert(format!("state:{id}"),json!({"id":format!("state:{id}"),"title":format!("{id} 的本机收件标记待核对，Git 未发现内容变更"),"status":"uncommitted","path":".fr-meta-prompt/state.json","fileCount":0,"actions":[]}));
            }
        }
    }
    Ok(
        json!({"experiments":experiments_list,"pendingRuns":pending.into_values().collect::<Vec<_>>(),"technicalChanges":technical.into_values().collect::<Vec<_>>(),"otherChanges":other.into_values().collect::<Vec<_>>()}),
    )
}
fn is_technical(path: &str) -> bool {
    [
        "apps/",
        "scripts/",
        "schemas/",
        "docs/",
        "target/",
        ".playwright-cli/",
        ".codex/",
    ]
    .iter()
    .any(|p| path.starts_with(p))
        || matches!(
            path,
            ".gitignore" | ".gitattributes" | "AGENTS.md" | "PROJECT_BLUEPRINT.md"
        )
        || path.contains(".tmp.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_projection_is_idempotent_and_does_not_adopt_unrelated_runs() {
        let mut head = json!({"prompt_families":[{"prompt_id":"MP-TEST-ROUND-001","versions":[{"version":"1.0.0"}],"latest_draft":"1.0.0","recommended_version":"1.0.0"}],"evaluation_runs":[{"run_id":"RUN-OLD-001"}],"evaluation_cases":[],"compositions":[]});
        let plan = json!({"promptId":"MP-TEST-ROUND-001","version":"1.0.1","versionRecord":{"version":"1.0.1","status":"draft"},"ancestorVersions":[],"cases":[{"case_id":"CASE-EXP-001","version":"1.0.0"}],"runs":[{"run_id":"RUN-NEW-001","prompt_reference":null,"execution_reference":"EXP-1@REV-1"}],"compositions":[],"experimentRecord":{"experiment_id":"EXP-1"},"createdAt":"2026-09-27"});
        merge_registry(&mut head, &plan).unwrap();
        let first = head.clone();
        merge_registry(&mut head, &plan).unwrap();
        assert_eq!(head, first);
        assert_eq!(head["evaluation_runs"].as_array().unwrap().len(), 2);
        assert_eq!(head["prompt_families"][0]["recommended_version"], "1.0.0");
        assert!(head["evaluation_runs"][1]["prompt_reference"].is_null());
        let mut collision = plan.clone();
        collision["runs"][0]["execution_reference"] = json!("EXP-1@REV-WRONG");
        assert!(merge_registry(&mut head, &collision)
            .unwrap_err()
            .contains("conflict"));
    }

    #[test]
    fn metadata_projection_does_not_duplicate_recovery_sections() {
        let doc = json!({"marker":"<!-- experiment:EXP-1 -->","append":"\n<!-- experiment:EXP-1 -->\nA retained draft\n"});
        let first = append_document(b"Original history\n", &doc).unwrap();
        assert_eq!(append_document(&first, &doc).unwrap(), first);
        assert!(String::from_utf8(first)
            .unwrap()
            .starts_with("Original history"));
    }

    #[test]
    fn next_version_follows_numeric_semver_without_changing_lifecycle() {
        let family = json!({"versions":[{"version":"1.9.99"},{"version":"2.0.8"},{"version":"2.0.10"},{"version":"2.0.9"}]});
        assert_eq!(next_version(&family).unwrap(), "2.0.11");
        assert!(token("REV-1/../../unsafe").is_err());
        assert!(is_technical(
            "prompts/MP-TEST-001/source/file.json.tmp.guid"
        ));
        assert!(!is_technical("resources/action-cards/ACT-001/current.json"));
    }

    #[test]
    fn contact_sheet_does_not_mutate_or_drop_originals() {
        let root = std::env::temp_dir().join(experiments::unique("yuancipu-archive-test"));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("input.png");
        RgbImage::from_pixel(13, 17, Rgb([27, 84, 130]))
            .save(&source)
            .unwrap();
        let before = bytes(&source).unwrap();
        let images = vec![source.clone(); 7];
        assert_eq!(
            contact_sheet(&images, &root.join("contact.jpg")).unwrap(),
            7
        );
        assert_eq!(bytes(&source).unwrap(), before);
        assert_eq!(
            image::image_dimensions(root.join("contact.jpg")).unwrap(),
            (480, 540)
        );
    }
}
