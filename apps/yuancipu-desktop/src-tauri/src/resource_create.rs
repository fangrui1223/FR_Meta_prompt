//! Create current cards and preserve uploaded originals without a legacy version alias.
pub(crate) const SOURCE_REVIEW_NOTICE: &str =
    "参考图已更改，现有结构字段须对照当前图片重新整理；旧图文件保留。";

use crate::{error::CommandError, repository::validate_repository_path, resource_current};
use image::{ImageFormat, ImageReader};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{Cursor, Read, Write},
    path::{Component, Path, PathBuf},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const MAX_FILES: usize = 20;
const MAX_FILE_BYTES: u64 = 30 * 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 100 * 1024 * 1024;
const MAX_PIXELS: u64 = 100_000_000;
const ACTION_FACTS: &[&str] = resource_current::COMPLETE_TEXT_FIELDS;
const ACTION_FLAGS: &[&str] = &[
    "locomotion",
    "hair_touch",
    "two_hand_waist_or_hip",
    "requires_pockets",
    "requires_support",
    "requires_prop",
];
const FIT_FEATURES: &[&str] = &[
    "hem_landmark",
    "shoulder_placement",
    "sleeve_volume",
    "sleeve_endpoint",
    "body_ease",
];

struct ImageInput {
    bytes: Vec<u8>,
    filename: String,
    extension: &'static str,
    media_type: &'static str,
}

#[tauri::command]
pub async fn create_current_resource(
    repository_path: String,
    resource_type: String,
    title_zh: String,
    source_files: Vec<String>,
    user_notes: String,
) -> Result<Value, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let repository = validate_repository_path(Path::new(&repository_path))?;
        create(
            Path::new(&repository.path),
            &resource_type,
            &title_zh,
            &source_files,
            &user_notes,
        )
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "resource_create_failed",
            format!("创建任务异常：{error}"),
            true,
        )
    })?
    .map_err(|error| CommandError::new("resource_create_failed", error, true))
}

/// Same service used by the desktop command and the optional live integration test.
pub fn create(
    root: &Path,
    resource_type: &str,
    title_zh: &str,
    source_files: &[String],
    user_notes: &str,
) -> Result<Value, String> {
    if !matches!(resource_type, "action_card" | "fit_card") {
        return Err("此入口只创建动作卡或版型卡。".into());
    }
    let title_zh = title_zh.trim();
    if title_zh.is_empty() || title_zh.chars().count() > 200 {
        return Err("卡片名称必须为 1—200 个字符。".into());
    }
    if user_notes.chars().count() > 4_000 {
        return Err("提炼要求最多 4000 个字符。".into());
    }
    let root = root
        .canonicalize()
        .map_err(|e| format!("无法解析仓库：{e}"))?;
    // Decode and pin all bytes before creating any resource directories.
    let images = prepare_images(source_files)?;
    for input in &images {
        check_lfs_rule(&root, input.extension)?;
    }
    let (card_directory, card_prefix, source_prefix, asset_kind) = if resource_type == "action_card"
    {
        ("action-cards", "ACT-POSE-", "SRC-POSE-", "pose")
    } else {
        ("fit-cards", "FIT-CARD-", "SRC-FIT-", "fit")
    };
    let _guard = resource_current::lock_repository(&root)?;
    let cards = safe_child(&root, &format!("resources/{card_directory}"))?;
    let id = allocate_id(&cards, card_prefix)?;
    let mut candidate = template(&id, resource_type, title_zh, user_notes);
    resource_current::validate(&candidate)?;
    let mut created_folders = Vec::new();
    let mut created_files = Vec::new();
    let mut source_assets = Vec::new();
    let result = (|| -> Result<Value, String> {
        source_assets = import_images(
            &root,
            &id,
            source_prefix,
            asset_kind,
            images,
            &mut created_files,
            &mut created_folders,
        )?;
        candidate["source_asset_references"] = json!(
            source_assets
                .iter()
                .map(|asset| asset["source_asset_id"].clone())
                .collect::<Vec<_>>()
        );
        // Publish the card last, while still holding the same lock as saves/builds.
        let card = resource_current::save_locked(&root, candidate, 0, "")?;
        Ok(json!({"card":card,"source_assets":source_assets}))
    })();
    finish_creation(
        &root,
        &cards.join(&id),
        result,
        created_files,
        created_folders,
    )
}

#[tauri::command]
pub async fn update_current_resource_images(
    repository_path: String,
    id: String,
    source_files: Vec<String>,
    mode: String,
    expected_revision: u64,
    expected_hash: String,
    user_notes: Option<String>,
) -> Result<Value, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let repository = validate_repository_path(Path::new(&repository_path))?;
        update_images(
            Path::new(&repository.path),
            &id,
            &source_files,
            &mode,
            expected_revision,
            &expected_hash,
            user_notes.as_deref(),
        )
    })
    .await
    .map_err(|e| {
        CommandError::new(
            "resource_images_failed",
            format!("图片更新任务异常：{e}"),
            true,
        )
    })?
    .map_err(|e| {
        CommandError::new(
            if e.starts_with("resource_conflict:") {
                "resource_conflict"
            } else {
                "resource_images_failed"
            },
            e,
            true,
        )
    })
}

pub fn update_images(
    root: &Path,
    id: &str,
    source_files: &[String],
    mode: &str,
    expected_revision: u64,
    expected_hash: &str,
    user_notes: Option<&str>,
) -> Result<Value, String> {
    if !matches!(mode, "replace" | "append") {
        return Err("图片操作必须是替换或追加。".into());
    }
    if source_files.is_empty() {
        return Err("请至少选择一张参考图。".into());
    }
    if user_notes.is_some_and(|v| v.chars().count() > 4_000 || v.contains('\0')) {
        return Err("补充说明超过4000字或包含无效字符。".into());
    }
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let images = prepare_images(source_files)?;
    for image in &images {
        check_lfs_rule(&root, image.extension)?;
    }
    let _guard = resource_current::lock_repository(&root)?;
    let mut card = resource_current::read(&root, id)?;
    if card["revision"].as_u64() != Some(expected_revision)
        || resource_current::hash(&card) != expected_hash
    {
        return Err("resource_conflict: 卡片已发生变化，请重新载入后再更新参考图。".into());
    }
    if card["archived"] == true {
        return Err("已删除的卡片请先恢复，再更新参考图。".into());
    }
    let (directory, source_prefix, asset_kind) = match card["resource_type"].as_str() {
        Some("action_card") => ("action-cards", "SRC-POSE-", "pose"),
        Some("fit_card") => ("fit-cards", "SRC-FIT-", "fit"),
        _ => return Err("只有动作卡与版型卡支持参考图更新。".into()),
    };
    if card["fit"]["kind"] == "neutral_baseline" {
        return Err("商品原生基线是无图规则卡；请新增参考版型卡，不要用图片替换原生基线。".into());
    }
    let mut references = if mode == "append" {
        card["source_asset_references"]
            .as_array()
            .cloned()
            .ok_or("当前来源引用无效。")?
    } else {
        vec![]
    };
    if references.len() + images.len() > MAX_FILES {
        return Err("更新后同一卡片最多关联20张参考图。".into());
    }
    let mut created_folders = Vec::new();
    let mut created_files = Vec::new();
    let result = (|| {
        let source_assets = import_images(
            &root,
            id,
            source_prefix,
            asset_kind,
            images,
            &mut created_files,
            &mut created_folders,
        )?;
        references.extend(
            source_assets
                .iter()
                .map(|asset| asset["source_asset_id"].clone()),
        );
        card["source_asset_references"] = json!(references);
        card["source_review_required"] = json!(true);
        card["readiness"] = json!("needs_information");
        // Retain former fields for comparison and undo, but do not compile them against new evidence.
        let notice = SOURCE_REVIEW_NOTICE;
        let mut unknowns = card["unknowns"].as_array().cloned().unwrap_or_default();
        unknowns.retain(|v| v.as_str() != Some(notice));
        unknowns.insert(0, json!(notice));
        unknowns.truncate(64);
        card["unknowns"] = json!(unknowns);
        card["update_summary"] = json!(if mode == "replace" {
            "已替换本卡参考图，尚未按新图复核结构内容；可以整理或撤销。"
        } else {
            "已追加本卡参考图，尚未结合补充视角复核结构内容；可以整理或撤销。"
        });
        if let Some(notes) = user_notes {
            if notes.trim().is_empty() {
                card.as_object_mut().unwrap().remove("creation_input");
            } else {
                card["creation_input"] = json!(notes.trim());
            }
        }
        let saved = resource_current::save_locked(&root, card, expected_revision, expected_hash)?;
        Ok(json!({"card":saved,"source_assets":source_assets}))
    })();
    let folder = safe_child(&root, &format!("resources/{directory}/{id}"))?;
    finish_creation(&root, &folder, result, created_files, created_folders)
}

fn import_images(
    root: &Path,
    id: &str,
    source_prefix: &str,
    asset_kind: &str,
    images: Vec<ImageInput>,
    created_files: &mut Vec<(PathBuf, String)>,
    created_folders: &mut Vec<PathBuf>,
) -> Result<Vec<Value>, String> {
    let sources = safe_child(root, "resources/source-assets")?;
    let now = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|e| e.to_string())?;
    let mut source_assets = Vec::new();
    for input in images {
        let source_id = allocate_id(&sources, source_prefix)?;
        let relative_folder = format!("resources/source-assets/{source_id}");
        let folder = safe_child(&root, &relative_folder)?;
        fs::create_dir_all(&sources).map_err(|e| format!("无法创建来源目录：{e}"))?;
        // Reserving a fresh directory cannot replace a pre-existing source asset.
        fs::create_dir(&folder).map_err(|e| format!("来源 ID 已存在或无法创建：{e}"))?;
        created_folders.push(folder.clone());
        let filename = format!("original.{}", input.extension);
        let relative_path = format!("{relative_folder}/{filename}");
        let digest = format!("sha256:{:x}", Sha256::digest(&input.bytes));
        let image_path = folder.join(&filename);
        write_new(&image_path, &input.bytes)?;
        created_files.push((image_path, digest.clone()));
        let manifest = json!({
            "$schema":"../../../schemas/yuancipu/modular-resources/source-asset.schema.json",
            "schema_version":1,"resource_type":"source_asset","source_asset_id":source_id,
            "asset_kind":asset_kind,"relative_path":relative_path,
            "media_type":input.media_type,"byte_length":input.bytes.len(),"sha256":digest,
            "created_at":now,
            "provenance":{"origin_type":"user_provided_reference",
                "description":format!("用户维护资源卡 {id} 时提供的原始参考图；只作本卡事实提炼依据。"),
                "original_filename":input.filename,"license_notes":null},
            "sensitivity":"normal","lifecycle_status":"draft"
        });
        let mut bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        let manifest_path = folder.join("manifest.json");
        write_new(&manifest_path, &bytes)?;
        created_files.push((
            manifest_path,
            format!("sha256:{:x}", Sha256::digest(&bytes)),
        ));
        source_assets.push(json!({"source_asset_id":source_id,"relative_path":relative_path,
                "original_filename":input.filename,"sha256":digest,"byte_length":input.bytes.len()}));
    }
    Ok(source_assets)
}

fn finish_creation(
    root: &Path,
    card_folder: &Path,
    result: Result<Value, String>,
    created_files: Vec<(PathBuf, String)>,
    created_folders: Vec<PathBuf>,
) -> Result<Value, String> {
    if let Err(error) = &result {
        if ["current.json", "current.transaction.json", "undo.json"]
            .iter()
            .any(|name| card_folder.join(name).exists())
        {
            return Err(format!(
                "{error}；卡片已有提交或恢复记录，已保留所有来源图。请刷新检查卡片后再重试。"
            ));
        }
        // Only remove unchanged files this request created, never an external original.
        // A committed card or unexpected files keep their source assets intact.
        for (file, expected_hash) in created_files.into_iter().rev() {
            if let Ok(resolved) = file.canonicalize() {
                if resolved.starts_with(&root) {
                    if let Ok(bytes) = fs::read(&file) {
                        if format!("sha256:{:x}", Sha256::digest(&bytes)) == expected_hash {
                            let _ = fs::remove_file(&file);
                        }
                    }
                }
            }
        }
        for folder in created_folders.into_iter().rev() {
            if let Ok(resolved) = folder.canonicalize() {
                if resolved.starts_with(&root) {
                    let _ = fs::remove_dir(folder);
                }
            }
        }
    }
    result
}

fn template(id: &str, resource_type: &str, title: &str, notes: &str) -> Value {
    let unknown = json!({"zh-CN":"未知；待依据参考图或用户提供的事实整理。",
        "en-US":"Unknown; requires review of references or facts supplied by the user."});
    let mut card = json!({"schema_version":2,"resource_type":resource_type,"id":id,"revision":0,
        "title":{"zh-CN":title,"en-US":if resource_type=="action_card" {"Action card awaiting bilingual review"} else {"Fit card awaiting bilingual review"}},
        "origin_reference":null,"source_asset_references":[],"readiness":"needs_information",
        "unknowns":["新建卡片尚未整理；请填写结构字段或按所选规范更新。"],
        "update_summary":"已创建卡片，尚未完成事实提炼与双语整理。"});
    if !notes.trim().is_empty() {
        card["creation_input"] = json!(notes.trim());
    }
    if resource_type == "action_card" {
        let mut facts = ACTION_FACTS
            .iter()
            .map(|field| ((*field).to_string(), unknown.clone()))
            .collect::<Map<_, _>>();
        card["schema_version"] = json!(3);
        card["completion_notes"] = unknown.clone();
        facts.insert("orientation".into(), json!("unknown"));
        card["facts"] = Value::Object(facts);
        card["flags"] = Value::Object(
            ACTION_FLAGS
                .iter()
                .map(|field| ((*field).to_string(), Value::Null))
                .collect(),
        );
    } else {
        card["fit"] = json!({
            "applicable_categories":["tops"],
            "applicability":{"zh-CN":"未知，待填写适用服装范围。","en-US":"Unknown; specify the applicable garment range."},
            "evidence_scope":{"zh-CN":"未知，待依据参考图或用户事实补充可见范围和遮挡限制。","en-US":"Unknown; document visible evidence and limitations from references or user facts."},
            "structural_constraints":{"zh-CN":"图2商品结构优先。只调整穿着版型；不得复制参考图的领口、拉链、口袋、拼接、颜色、穿搭或动作。",
                "en-US":"Image 2 product structure takes precedence. Control wearing fit only; do not copy the reference neckline, zipper, pockets, seams, colors, outfit, or pose."},
            "features":FIT_FEATURES.iter().map(|field| ((*field).to_string(), unknown.clone())).collect::<Map<_,_>>()});
    }
    card
}

fn prepare_images(paths: &[String]) -> Result<Vec<ImageInput>, String> {
    if paths.len() > MAX_FILES {
        return Err("单张卡片最多接受 20 张参考图。".into());
    }
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    let mut total = 0usize;
    for raw in paths {
        let path = Path::new(raw)
            .canonicalize()
            .map_err(|e| format!("无法读取来源图片：{e}"))?;
        if !seen.insert(path.clone()) {
            continue;
        }
        let metadata = fs::metadata(&path).map_err(|e| format!("无法读取来源图片：{e}"))?;
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_FILE_BYTES {
            return Err("来源必须是 1 字节—30 MB 的普通图片文件。".into());
        }
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp") {
            return Err("参考图仅支持 JPG、PNG 和 WebP。".into());
        }
        let mut bytes = Vec::new();
        File::open(&path)
            .map_err(|e| e.to_string())?
            .take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.is_empty() || bytes.len() as u64 > MAX_FILE_BYTES {
            return Err("来源图片在读取时超过大小限制。".into());
        }
        total = total.checked_add(bytes.len()).ok_or("来源图片总量过大。")?;
        if total > MAX_TOTAL_BYTES {
            return Err("单次参考图总大小不能超过 100 MB。".into());
        }
        let format = image::guess_format(&bytes).map_err(|e| format!("不是有效参考图：{e}"))?;
        let (stored_extension, media_type) = match (format, extension.as_str()) {
            (ImageFormat::Jpeg, "jpg" | "jpeg") => ("jpg", "image/jpeg"),
            (ImageFormat::Png, "png") => ("png", "image/png"),
            (ImageFormat::WebP, "webp") => ("webp", "image/webp"),
            _ => return Err("参考图实际格式与文件扩展名不一致。".into()),
        };
        let (width, height) = ImageReader::with_format(Cursor::new(&bytes), format)
            .into_dimensions()
            .map_err(|e| format!("无法识别参考图尺寸：{e}"))?;
        if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
            return Err("参考图像素总量超过 1 亿或尺寸无效。".into());
        }
        ImageReader::with_format(Cursor::new(&bytes), format)
            .decode()
            .map_err(|e| format!("参考图无法完整解码：{e}"))?;
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("参考图文件名无效。")?
            .to_string();
        if filename.chars().count() > 255 {
            return Err("参考图文件名过长。".into());
        }
        result.push(ImageInput {
            bytes,
            filename,
            extension: stored_extension,
            media_type,
        });
    }
    Ok(result)
}

fn check_lfs_rule(root: &Path, extension: &str) -> Result<(), String> {
    let attributes = fs::read_to_string(root.join(".gitattributes"))
        .map_err(|e| format!("无法检查图片 LFS 规则：{e}"))?;
    let pattern = format!("*.{extension}");
    if !attributes.lines().any(|line| {
        let mut fields = line.split_whitespace();
        fields.next() == Some(pattern.as_str()) && fields.any(|value| value == "filter=lfs")
    }) {
        return Err(format!(
            "仓库尚未为 {extension} 图片配置 Git LFS；未导入图片。"
        ));
    }
    Ok(())
}

fn safe_child(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative = Path::new(relative);
    if relative
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err("资源路径含无效片段。".into());
    }
    let target = root.join(relative);
    let mut ancestor = target.as_path();
    while !ancestor.exists() {
        ancestor = ancestor.parent().ok_or("资源路径无有效父目录。")?;
    }
    if !ancestor
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(root)
    {
        return Err("资源路径通过链接越出仓库。".into());
    }
    Ok(target)
}

fn allocate_id(directory: &Path, prefix: &str) -> Result<String, String> {
    let mut largest = 0u32;
    if directory.exists() {
        for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
            let name = entry
                .map_err(|e| e.to_string())?
                .file_name()
                .to_string_lossy()
                .to_string();
            if let Some(suffix) = name.strip_prefix(prefix) {
                if suffix.len() == 4 && suffix.bytes().all(|b| b.is_ascii_digit()) {
                    largest = largest.max(suffix.parse::<u32>().map_err(|e| e.to_string())?);
                }
            }
        }
    }
    if largest >= 9_999 {
        return Err(format!("{prefix} 稳定 ID 已用尽，请调整资源编号规范。"));
    }
    Ok(format!("{prefix}{:04}", largest + 1))
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("无法创建来源文件 {}：{e}", path.display()))?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    struct TestRoot(PathBuf);
    impl TestRoot {
        fn new() -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "yuancipu-resource-create-{}-{nonce}",
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join(".gitattributes"), "*.jpg filter=lfs diff=lfs merge=lfs -text\n*.png filter=lfs diff=lfs merge=lfs -text\n*.webp filter=lfs diff=lfs merge=lfs -text\n").unwrap();
            Self(path)
        }
        fn image(&self) -> PathBuf {
            let path = self.0.join("用户参考图.PNG");
            image::RgbImage::from_pixel(4, 4, image::Rgb([17, 25, 36]))
                .save_with_format(&path, ImageFormat::Png)
                .unwrap();
            path
        }
    }
    impl Drop for TestRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn creates_manual_cards_with_unknown_facts_and_no_legacy_alias() {
        let root = TestRoot::new();
        for kind in ["action_card", "fit_card"] {
            let result = create(&root.0, kind, "手动卡片", &[], "仅记录可见事实").unwrap();
            let card = &result["card"];
            assert_eq!(card["revision"], 1);
            assert_eq!(card["readiness"], "needs_information");
            assert!(card["origin_reference"].is_null());
            assert_eq!(card["creation_input"], "仅记录可见事实");
            assert_eq!(card["undo_available"], false);
            assert!(result["source_assets"].as_array().unwrap().is_empty());
        }
    }

    #[test]
    fn copies_original_bytes_and_registers_fit_source() {
        let root = TestRoot::new();
        let path = root.image();
        let original = fs::read(&path).unwrap();
        let result = create(
            &root.0,
            "fit_card",
            "宽松版型",
            &[path.to_string_lossy().into()],
            "衣身宽松",
        )
        .unwrap();
        let asset = &result["source_assets"][0];
        assert_eq!(asset["source_asset_id"], "SRC-FIT-0001");
        let stored = root.0.join(asset["relative_path"].as_str().unwrap());
        assert_eq!(fs::read(stored).unwrap(), original);
        assert_eq!(fs::read(path).unwrap(), original);
        assert_eq!(
            asset["sha256"],
            format!("sha256:{:x}", Sha256::digest(&original))
        );
        assert_eq!(
            result["card"]["source_asset_references"],
            json!(["SRC-FIT-0001"])
        );
        assert!(
            result["card"]["thumbnail_path"]
                .as_str()
                .unwrap()
                .ends_with("original.png")
        );
    }

    #[test]
    fn invalid_images_and_missing_lfs_fail_before_any_card_is_created() {
        let root = TestRoot::new();
        let path = root.0.join("invalid.jpg");
        fs::write(&path, b"not an image").unwrap();
        assert!(
            create(
                &root.0,
                "action_card",
                "动作",
                &[path.to_string_lossy().into()],
                ""
            )
            .is_err()
        );
        assert!(!root.0.join("resources").exists());
        let path = root.image();
        fs::write(root.0.join(".gitattributes"), "").unwrap();
        assert!(
            create(
                &root.0,
                "action_card",
                "动作",
                &[path.to_string_lossy().into()],
                ""
            )
            .unwrap_err()
            .contains("LFS")
        );
        assert!(!root.0.join("resources").exists());
    }

    #[test]
    fn skips_existing_legacy_and_source_ids_without_replacing_them() {
        let root = TestRoot::new();
        fs::create_dir_all(root.0.join("resources/action-cards/ACT-POSE-0041/1.0.0")).unwrap();
        fs::create_dir_all(root.0.join("resources/source-assets/SRC-POSE-0041")).unwrap();
        let sentinel = root
            .0
            .join("resources/source-assets/SRC-POSE-0041/original.png");
        fs::write(&sentinel, b"previous source").unwrap();
        let result = create(
            &root.0,
            "action_card",
            "动作",
            &[root.image().to_string_lossy().into()],
            "",
        )
        .unwrap();
        assert_eq!(result["card"]["id"], "ACT-POSE-0042");
        assert_eq!(
            result["source_assets"][0]["source_asset_id"],
            "SRC-POSE-0042"
        );
        assert_eq!(fs::read(sentinel).unwrap(), b"previous source");
    }

    #[test]
    fn concurrent_creations_receive_distinct_ids() {
        let root = TestRoot::new();
        let mut workers = Vec::new();
        for _ in 0..4 {
            let path = root.0.clone();
            workers.push(std::thread::spawn(move || {
                create(&path, "action_card", "并发动作", &[], "").unwrap()["card"]["id"].clone()
            }));
        }
        let ids = workers
            .into_iter()
            .map(|worker| worker.join().unwrap().as_str().unwrap().to_string())
            .collect::<HashSet<_>>();
        assert_eq!(ids.len(), 4);
    }

    #[test]
    fn failed_post_commit_read_and_pending_transaction_keep_sources() {
        let root = TestRoot::new();
        let root_path = root.0.canonicalize().unwrap();
        for marker in ["current.json", "current.transaction.json"] {
            let source_folder = root_path.join(format!("source-{marker}"));
            let card_folder = root_path.join(format!("card-{marker}"));
            fs::create_dir(&source_folder).unwrap();
            fs::create_dir(&card_folder).unwrap();
            fs::write(card_folder.join(marker), b"{}").unwrap();
            let image = source_folder.join("original.png");
            fs::write(&image, b"pinned bytes").unwrap();
            let error = finish_creation(
                &root_path,
                &card_folder,
                Err("Injected post-commit read failure".into()),
                vec![(
                    image.clone(),
                    format!("sha256:{:x}", Sha256::digest(b"pinned bytes")),
                )],
                vec![source_folder],
            )
            .unwrap_err();
            assert!(error.contains("已保留所有来源图"));
            assert_eq!(fs::read(image).unwrap(), b"pinned bytes");
        }
    }

    #[test]
    fn failed_unpublished_creation_removes_only_unchanged_owned_files() {
        let root = TestRoot::new();
        let root_path = root.0.canonicalize().unwrap();
        let folder = root_path.join("new-source");
        fs::create_dir(&folder).unwrap();
        let own = folder.join("own.png");
        let changed = folder.join("changed.png");
        fs::write(&own, b"owned").unwrap();
        fs::write(&changed, b"external change").unwrap();
        let result = finish_creation(
            &root_path,
            &root_path.join("absent-card"),
            Err("Before commit".into()),
            vec![
                (
                    own.clone(),
                    format!("sha256:{:x}", Sha256::digest(b"owned")),
                ),
                (
                    changed.clone(),
                    format!("sha256:{:x}", Sha256::digest(b"old bytes")),
                ),
            ],
            vec![folder],
        );
        assert!(result.is_err());
        assert!(!own.exists());
        assert_eq!(fs::read(changed).unwrap(), b"external change");
    }

    #[test]
    fn rejects_oversized_notes_unsupported_types_and_path_escape() {
        let root = TestRoot::new();
        assert!(create(&root.0, "source_asset", "来源", &[], "").is_err());
        assert!(create(&root.0, "fit_card", "", &[], "").is_err());
        assert!(create(&root.0, "fit_card", "版型", &[], &"a".repeat(4001)).is_err());
        assert!(safe_child(&root.0, "../outside").is_err());
        assert!(safe_child(&root.0, "/outside").is_err());
    }

    #[test]
    #[ignore = "Creates an explicitly requested resource in FR_RESOURCE_CREATE_REPOSITORY"]
    fn live_create_resource_from_image() {
        let root = std::env::var("FR_RESOURCE_CREATE_REPOSITORY").expect("repository required");
        let kind = std::env::var("FR_RESOURCE_CREATE_KIND").unwrap_or_else(|_| "fit_card".into());
        let title = std::env::var("FR_RESOURCE_CREATE_TITLE").expect("title required");
        let image = std::env::var("FR_RESOURCE_CREATE_IMAGE").expect("image required");
        let notes = std::env::var("FR_RESOURCE_CREATE_NOTES").unwrap_or_default();
        let result = create(Path::new(&root), &kind, &title, &[image], &notes).unwrap();
        println!("RESOURCE_CREATE_RESULT={}", result);
        if let Ok(output) = std::env::var("FR_RESOURCE_CREATE_RESULT") {
            let root = Path::new(&root).canonicalize().unwrap();
            let output =
                safe_child(&root, &output).expect("result must use safe relative repository path");
            if let Some(parent) = output.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            write_new(&output, &serde_json::to_vec_pretty(&result).unwrap()).unwrap();
        }
    }

    #[test]
    fn replace_images_preserves_identity_originals_and_restores_last_effective_card() {
        for kind in ["action_card", "fit_card"] {
            let root = TestRoot::new();
            let first = root.image();
            let first_bytes = fs::read(&first).unwrap();
            let created = create(
                &root.0,
                kind,
                "测试资源",
                &[first.to_string_lossy().into()],
                "原意图",
            )
            .unwrap();
            let mut old = created["card"].clone();
            let text = json!({"zh-CN":"可见的身体关系明确。","en-US":"The visible body relationship is clear."});
            if kind == "fit_card" {
                for field in FIT_FEATURES {
                    old["fit"]["features"][*field] = text.clone();
                }
                old["fit"]["applicability"] = text.clone();
                old["fit"]["evidence_scope"] = text.clone();
            } else {
                for field in ACTION_FACTS {
                    old["facts"][*field] = text.clone();
                }
                old["completion_notes"] = text.clone();
                old["facts"]["orientation"] = json!("front");
                for field in ACTION_FLAGS {
                    old["flags"][*field] = json!(false);
                }
            }
            old["readiness"] = json!("ready");
            old["unknowns"] = json!([]);
            let old = resource_current::save(
                &root.0,
                old,
                1,
                created["card"]["content_hash"].as_str().unwrap(),
            )
            .unwrap();
            let old_sources = resource_current::source_images(&root.0, &old).unwrap();
            let second = root.0.join("补充新图.png");
            image::RgbImage::from_pixel(5, 3, image::Rgb([88, 99, 77]))
                .save(&second)
                .unwrap();
            let replacement = update_images(
                &root.0,
                old["id"].as_str().unwrap(),
                &[second.to_string_lossy().into()],
                "replace",
                2,
                old["content_hash"].as_str().unwrap(),
                Some("新图要求"),
            )
            .unwrap();
            let pending = &replacement["card"];
            assert_eq!(pending["id"], old["id"]);
            assert_eq!(pending["revision"], 3);
            assert_eq!(pending["readiness"], "needs_information");
            assert_eq!(pending["source_review_required"], true);
            assert_eq!(pending["creation_input"], "新图要求");
            assert_ne!(
                pending["source_asset_references"],
                old["source_asset_references"]
            );
            assert_eq!(pending["facts"], old["facts"]);
            assert_eq!(pending["fit"], old["fit"]);
            for source in old_sources {
                assert_eq!(fs::read(source).unwrap(), first_bytes);
            }
            let new_sources = resource_current::source_images(&root.0, pending).unwrap();
            assert_eq!(
                fs::read(&new_sources[0]).unwrap(),
                fs::read(&second).unwrap()
            );
            assert!(
                resource_current::save(
                    &root.0,
                    old.clone(),
                    2,
                    old["content_hash"].as_str().unwrap()
                )
                .unwrap_err()
                .contains("resource_conflict")
            );
            let mut bypass = pending.clone();
            bypass["readiness"] = json!("ready");
            assert!(resource_current::validate(&bypass).is_err());
            let restored = resource_current::undo(
                &root.0,
                old["id"].as_str().unwrap(),
                3,
                pending["content_hash"].as_str().unwrap(),
            )
            .unwrap();
            assert_eq!(
                restored["source_asset_references"],
                old["source_asset_references"]
            );
            assert_eq!(restored["readiness"], "ready");
            assert_ne!(restored["source_review_required"], true);
            assert_eq!(restored["creation_input"], "原意图");
            assert!(new_sources[0].is_file());
        }
    }

    #[test]
    fn append_images_keeps_references_and_failed_changes_leave_card_and_sources_untouched() {
        let root = TestRoot::new();
        let first = root.image().to_string_lossy().to_string();
        let created = create(&root.0, "fit_card", "参考版型", &[first.clone()], "原意图").unwrap();
        let old = &created["card"];
        let id = old["id"].as_str().unwrap();
        let result = update_images(
            &root.0,
            id,
            &[first.clone()],
            "append",
            1,
            old["content_hash"].as_str().unwrap(),
            None,
        )
        .unwrap();
        let card = &result["card"];
        assert_eq!(
            card["source_asset_references"][0],
            old["source_asset_references"][0]
        );
        assert_eq!(card["source_asset_references"].as_array().unwrap().len(), 2);
        assert_eq!(card["creation_input"], "原意图");
        let count = || {
            fs::read_dir(root.0.join("resources/source-assets"))
                .unwrap()
                .count()
        };
        let before = count();
        assert!(
            update_images(
                &root.0,
                id,
                &[first.clone()],
                "replace",
                1,
                old["content_hash"].as_str().unwrap(),
                None
            )
            .unwrap_err()
            .contains("resource_conflict")
        );
        let invalid = root.0.join("损坏图片.jpg");
        fs::write(&invalid, b"not an image").unwrap();
        for (paths, mode) in [
            (vec![invalid.to_string_lossy().into()], "replace"),
            (vec![], "replace"),
            (vec![first.clone()], "bad-mode"),
        ] {
            assert!(
                update_images(
                    &root.0,
                    id,
                    &paths,
                    mode,
                    2,
                    card["content_hash"].as_str().unwrap(),
                    None
                )
                .is_err()
            );
        }
        assert_eq!(count(), before);
        assert_eq!(
            resource_current::read(&root.0, id).unwrap()["content_hash"],
            card["content_hash"]
        );
        let impact = resource_current::usage(&root.0, id).unwrap();
        let archived = resource_current::set_archived(
            &root.0,
            id,
            true,
            2,
            card["content_hash"].as_str().unwrap(),
            impact["usage_hash"].as_str(),
        )
        .unwrap();
        assert!(
            update_images(
                &root.0,
                id,
                &[first],
                "append",
                3,
                archived["content_hash"].as_str().unwrap(),
                None
            )
            .unwrap_err()
            .contains("先恢复")
        );
        assert_eq!(count(), before);
    }

    #[test]
    fn image_free_baseline_cannot_be_repurposed_by_upload() {
        let root = TestRoot::new();
        let mut card = template("FIT-TOPS-BASE-001", "fit_card", "原生基线", "");
        card["fit"]["kind"] = json!("neutral_baseline");
        let saved = resource_current::save(&root.0, card, 0, "").unwrap();
        assert!(
            update_images(
                &root.0,
                "FIT-TOPS-BASE-001",
                &[root.image().to_string_lossy().into()],
                "replace",
                1,
                saved["content_hash"].as_str().unwrap(),
                None
            )
            .unwrap_err()
            .contains("新增参考版型")
        );
        assert!(!root.0.join("resources/source-assets").exists());
        assert_eq!(
            resource_current::read(&root.0, "FIT-TOPS-BASE-001").unwrap()["content_hash"],
            saved["content_hash"]
        );
    }
}
