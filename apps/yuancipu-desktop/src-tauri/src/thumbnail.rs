use crate::{error::CommandError, repository::validate_repository_path};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{GenericImageView, ImageFormat};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

const DEFAULT_MAX_EDGE: u32 = 512;
const MIN_MAX_EDGE: u32 = 160;
const MAX_MAX_EDGE: u32 = 1024;
const MAX_SOURCE_BYTES: u64 = 100 * 1024 * 1024;
const MAX_SOURCE_PIXELS: u64 = 100_000_000;
const MAX_ORIGINAL_TRANSFER_BYTES: u64 = 30 * 1024 * 1024;
const MAX_CACHE_FILES: usize = 4096;
const MAX_CACHE_BYTES: u64 = 512 * 1024 * 1024;
static THUMBNAIL_TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThumbnailData {
    pub source_path: String,
    pub cache_key: String,
    pub width: u32,
    pub height: u32,
    pub data_url: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OriginalImageData {
    pub source_path: String,
    pub width: u32,
    pub height: u32,
    pub data_url: String,
}

#[tauri::command]
pub async fn get_or_create_thumbnail(
    app: AppHandle,
    repository_path: String,
    relative_image_path: String,
    max_edge: Option<u32>,
) -> Result<ThumbnailData, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        get_or_create_thumbnail_blocking(&app, &repository_path, &relative_image_path, max_edge)
    })
    .await
    .map_err(|error| thumbnail_error(format!("缩略图后台任务异常结束：{error}")))?
}

fn get_or_create_thumbnail_blocking(
    app: &AppHandle,
    repository_path: &str,
    relative_image_path: &str,
    max_edge: Option<u32>,
) -> Result<ThumbnailData, CommandError> {
    validate_repository_path(Path::new(&repository_path))
        .map_err(|message| CommandError::new("repository_invalid", message, true))?;
    let root = Path::new(&repository_path)
        .canonicalize()
        .map_err(|error| thumbnail_error(format!("无法解析仓库路径：{error}")))?;
    let source = resolve_image_source(&root, &relative_image_path).map_err(thumbnail_error)?;
    let edge = max_edge.unwrap_or(DEFAULT_MAX_EDGE);
    if !(MIN_MAX_EDGE..=MAX_MAX_EDGE).contains(&edge) {
        return Err(thumbnail_error(format!(
            "缩略图最长边必须在 {MIN_MAX_EDGE}—{MAX_MAX_EDGE} 像素之间。"
        )));
    }

    let metadata = fs::metadata(&source)
        .map_err(|error| thumbnail_error(format!("无法读取原图信息：{error}")))?;
    if metadata.len() > MAX_SOURCE_BYTES {
        return Err(thumbnail_error("原图超过 100 MB 安全上限。"));
    }
    let modified = metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map(|value| value.as_nanos())
        .unwrap_or_default();
    let cache_key = format!(
        "{:x}",
        Sha256::digest(format!(
            "{}|{}|{}|{}",
            source.to_string_lossy(),
            metadata.len(),
            modified,
            edge
        ))
    );
    let cache_directory = app
        .path()
        .app_cache_dir()
        .map_err(|error| thumbnail_error(format!("无法定位应用缓存目录：{error}")))?
        .join("thumbnails");
    fs::create_dir_all(&cache_directory)
        .map_err(|error| thumbnail_error(format!("无法创建缩略图缓存目录：{error}")))?;
    let target = cache_directory.join(format!("{cache_key}.png"));

    let (width, height) =
        read_or_create_thumbnail_file(&source, &target, edge).map_err(thumbnail_error)?;
    let bytes = fs::read(&target)
        .map_err(|error| thumbnail_error(format!("无法读取缓存缩略图：{error}")))?;
    let _ = prune_thumbnail_cache(&cache_directory, &target);

    Ok(ThumbnailData {
        source_path: relative_image_path.into(),
        cache_key,
        width,
        height,
        data_url: format!("data:image/png;base64,{}", STANDARD.encode(bytes)),
    })
}

#[tauri::command]
pub async fn get_original_image(
    repository_path: String,
    relative_image_path: String,
) -> Result<OriginalImageData, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        validate_repository_path(Path::new(&repository_path))
            .map_err(|message| CommandError::new("repository_invalid", message, true))?;
        let root = Path::new(&repository_path)
            .canonicalize()
            .map_err(|error| thumbnail_error(format!("无法解析仓库路径：{error}")))?;
        read_original_image_data(&root, &relative_image_path).map_err(thumbnail_error)
    })
    .await
    .map_err(|error| thumbnail_error(format!("原图后台任务异常结束：{error}")))?
}

fn read_original_image_data(root: &Path, relative: &str) -> Result<OriginalImageData, String> {
    let source = resolve_image_source(root, relative)?;
    let metadata = fs::metadata(&source).map_err(|error| format!("无法读取原图信息：{error}"))?;
    if metadata.len() > MAX_ORIGINAL_TRANSFER_BYTES {
        return Err("原图超过 30 MB 单图按需传输上限，请使用缩略图或外部查看。".into());
    }
    let (width, height) =
        image::image_dimensions(&source).map_err(|error| format!("无法识别原图尺寸：{error}"))?;
    if u64::from(width) * u64::from(height) > MAX_SOURCE_PIXELS {
        return Err("原图像素总量超过 1 亿安全上限。".into());
    }
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mime = match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        _ => return Err("不支持的原图格式。".into()),
    };
    let bytes = fs::read(&source).map_err(|error| format!("无法读取原图：{error}"))?;
    Ok(OriginalImageData {
        source_path: relative.into(),
        width,
        height,
        data_url: format!("data:{mime};base64,{}", STANDARD.encode(bytes)),
    })
}

fn resolve_image_source(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::Prefix(_)))
    {
        return Err("图片路径越出仓库边界。".into());
    }

    let components: Vec<_> = relative_path.components().collect();
    let evaluation_scope = components.len() >= 3
        && components[0].as_os_str() == "evaluations"
        && matches!(
            components[1].as_os_str().to_string_lossy().as_ref(),
            "cases" | "runs" | "experiments"
        );
    let experiment_scope = components.len() >= 6
        && components[0].as_os_str() == ".fr-meta-prompt"
        && components[1].as_os_str() == "yuancipu"
        && components[2].as_os_str() == "experiments"
        && components[3].as_os_str().to_string_lossy().starts_with("EXP-")
        && components[4].as_os_str() == "assets";
    let resource_scope = components.len() >= 3 && components[0].as_os_str() == "resources";
    let allowed_scope = evaluation_scope || resource_scope || experiment_scope;
    if !allowed_scope {
        return Err(
            "只允许读取正式测试资料、资源图片或试验的assets图片。".into(),
        );
    }

    let extension = relative_path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp") {
        return Err("缩略图服务只接受 JPG、PNG 或 WebP 图片。".into());
    }

    let source = root
        .join(relative_path)
        .canonicalize()
        .map_err(|_| "图片不存在或无法访问。".to_string())?;
    if !source.starts_with(root) || !source.is_file() {
        return Err("图片路径越出仓库边界或不是普通文件。".into());
    }
    if experiment_scope {
        let scope: PathBuf = components[..5].iter().collect();
        if !source.starts_with(root.join(scope)) {
            return Err("试验图片链接越出所属assets目录。".into());
        }
    }
    Ok(source)
}

fn create_thumbnail_file(
    source: &Path,
    target: &Path,
    max_edge: u32,
) -> Result<(u32, u32), String> {
    let (source_width, source_height) =
        image::image_dimensions(source).map_err(|error| format!("无法识别原图尺寸：{error}"))?;
    if u64::from(source_width) * u64::from(source_height) > MAX_SOURCE_PIXELS {
        return Err("原图像素总量超过 1 亿安全上限。".into());
    }

    let image = image::open(source).map_err(|error| format!("无法解码原图：{error}"))?;
    let thumbnail = image.thumbnail(max_edge, max_edge);
    let dimensions = thumbnail.dimensions();
    let sequence = THUMBNAIL_TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary = target.with_extension(format!("{}.{}.tmp", std::process::id(), sequence));
    if let Err(error) = thumbnail.save_with_format(&temporary, ImageFormat::Png) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("无法生成缩略图：{error}"));
    }

    if target.exists() {
        fs::remove_file(&temporary).map_err(|error| format!("无法清理重复缩略图：{error}"))?;
    } else if let Err(error) = fs::rename(&temporary, target) {
        if target.exists() {
            fs::remove_file(&temporary)
                .map_err(|cleanup| format!("并发缩略图已生成，但无法清理临时文件：{cleanup}"))?;
        } else {
            let _ = fs::remove_file(&temporary);
            return Err(format!("无法写入缩略图缓存：{error}"));
        }
    }
    Ok(dimensions)
}

fn read_or_create_thumbnail_file(
    source: &Path,
    target: &Path,
    max_edge: u32,
) -> Result<(u32, u32), String> {
    if target.exists() {
        match image::image_dimensions(target) {
            Ok(dimensions) => return Ok(dimensions),
            Err(_) => fs::remove_file(target)
                .map_err(|error| format!("损坏的缓存缩略图无法重建：{error}"))?,
        }
    }
    create_thumbnail_file(source, target, max_edge)
}

#[derive(Debug)]
struct CacheEntry {
    path: PathBuf,
    bytes: u64,
    last_used: SystemTime,
}

fn prune_thumbnail_cache(cache_directory: &Path, preserve: &Path) -> Result<(), String> {
    prune_thumbnail_cache_with_limits(cache_directory, preserve, MAX_CACHE_FILES, MAX_CACHE_BYTES)
}

fn prune_thumbnail_cache_with_limits(
    cache_directory: &Path,
    preserve: &Path,
    max_files: usize,
    max_bytes: u64,
) -> Result<(), String> {
    let mut entries = Vec::new();
    for item in
        fs::read_dir(cache_directory).map_err(|error| format!("无法读取缩略图缓存目录：{error}"))?
    {
        let item = item.map_err(|error| format!("无法读取缩略图缓存项：{error}"))?;
        let path = item.path();
        if path.extension().and_then(|value| value.to_str()) != Some("png") {
            continue;
        }
        let metadata = item
            .metadata()
            .map_err(|error| format!("无法读取缩略图缓存信息：{error}"))?;
        if !metadata.is_file() {
            continue;
        }
        entries.push(CacheEntry {
            path,
            bytes: metadata.len(),
            last_used: metadata
                .accessed()
                .or_else(|_| metadata.modified())
                .unwrap_or(UNIX_EPOCH),
        });
    }
    entries.sort_by(|left, right| {
        left.last_used
            .cmp(&right.last_used)
            .then_with(|| left.path.cmp(&right.path))
    });
    let mut file_count = entries.len();
    let mut byte_count = entries.iter().map(|entry| entry.bytes).sum::<u64>();
    for entry in entries {
        if file_count <= max_files && byte_count <= max_bytes {
            break;
        }
        if entry.path == preserve {
            continue;
        }
        match fs::remove_file(&entry.path) {
            Ok(()) => {
                file_count = file_count.saturating_sub(1);
                byte_count = byte_count.saturating_sub(entry.bytes);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                file_count = file_count.saturating_sub(1);
                byte_count = byte_count.saturating_sub(entry.bytes);
            }
            Err(error) => return Err(format!("无法清理旧缩略图缓存：{error}")),
        }
    }
    Ok(())
}

fn thumbnail_error(message: impl Into<String>) -> CommandError {
    CommandError::new("thumbnail_failed", message, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Instant, SystemTime, UNIX_EPOCH};

    fn repository_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    fn collect_images(directory: &Path, output: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(directory).expect("image directory should be readable") {
            let path = entry.expect("image entry should be readable").path();
            if path.is_dir() {
                collect_images(&path, output);
                continue;
            }
            let extension = path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp") {
                output.push(path);
            }
        }
    }

    #[test]
    fn rejects_images_outside_the_evaluation_scope() {
        let root = repository_root()
            .canonicalize()
            .expect("repository should resolve");
        let result = resolve_image_source(&root, "prompts/example.png");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("只允许读取"));
        for rejected in [
            ".fr-meta-prompt/state.png",
            ".fr-meta-prompt/yuancipu/experiments/EXP-TEST/other/image.png",
            ".fr-meta-prompt/yuancipu/experiments/EXP-TEST/assets/../../state.png",
        ] {
            assert!(resolve_image_source(&root, rejected).is_err(), "{rejected}");
        }
    }

    #[test]
    fn creates_a_bounded_thumbnail_without_modifying_the_source() {
        let root = repository_root()
            .canonicalize()
            .expect("repository should resolve");
        let relative = "evaluations/runs/RUN-20260818-001/contact-sheet.jpg";
        let source =
            resolve_image_source(&root, relative).expect("registered image should resolve");
        let source_metadata = fs::metadata(&source).expect("source metadata should be readable");
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "yuancipu-thumbnail-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("test directory should be created");
        let target = directory.join("thumbnail.png");

        let (width, height) =
            create_thumbnail_file(&source, &target, 320).expect("thumbnail should be created");
        assert!(width <= 320 && height <= 320);
        assert!(target.is_file());
        assert_eq!(
            fs::metadata(&source).expect("source should remain").len(),
            source_metadata.len()
        );
        fs::remove_dir_all(&directory).expect("test directory should be removed");
    }

    #[test]
    fn reads_one_original_image_on_demand_with_dimensions() {
        let root = repository_root()
            .canonicalize()
            .expect("repository should resolve");
        let original =
            read_original_image_data(&root, "evaluations/runs/RUN-20260818-001/contact-sheet.jpg")
                .expect("registered original should be readable");
        assert!(original.width > 0 && original.height > 0);
        assert!(original.data_url.starts_with("data:image/jpeg;base64,"));
    }

    #[test]
    fn prunes_thumbnail_cache_without_removing_the_current_file() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "yuancipu-thumbnail-prune-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("cache directory should be created");
        let preserve = directory.join("00-cache.png");
        for index in 0..6 {
            fs::write(
                directory.join(format!("{index:02}-cache.png")),
                [index as u8; 16],
            )
            .expect("cache item should be written");
        }

        prune_thumbnail_cache_with_limits(&directory, &preserve, 3, 48)
            .expect("cache should be pruned");
        let remaining = fs::read_dir(&directory)
            .expect("cache directory should remain")
            .count();
        assert!(preserve.is_file());
        assert!(remaining <= 3);
        fs::remove_dir_all(&directory).expect("test directory should be removed");
    }

    #[test]
    fn concurrent_thumbnail_writes_share_one_valid_cache_file() {
        let root = repository_root()
            .canonicalize()
            .expect("repository should resolve");
        let source =
            resolve_image_source(&root, "evaluations/runs/RUN-20260818-001/contact-sheet.jpg")
                .expect("registered image should resolve");
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "yuancipu-thumbnail-concurrent-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("cache directory should be created");
        let target = directory.join("shared.png");
        let workers: Vec<_> = (0..8)
            .map(|_| {
                let source = source.clone();
                let target = target.clone();
                std::thread::spawn(move || create_thumbnail_file(&source, &target, 320))
            })
            .collect();
        for worker in workers {
            let dimensions = worker
                .join()
                .expect("thumbnail worker should not panic")
                .expect("parallel thumbnail should succeed");
            assert!(dimensions.0 <= 320 && dimensions.1 <= 320);
        }
        assert!(image::image_dimensions(&target).is_ok());
        let temporary_files = fs::read_dir(&directory)
            .expect("cache should be readable")
            .filter_map(Result::ok)
            .filter(|entry| entry.path() != target)
            .count();
        assert_eq!(temporary_files, 0);
        fs::remove_dir_all(&directory).expect("test directory should be removed");
    }

    #[test]
    fn corrupt_cached_thumbnail_is_rebuilt_without_modifying_the_source() {
        let root = repository_root()
            .canonicalize()
            .expect("repository should resolve");
        let source =
            resolve_image_source(&root, "evaluations/runs/RUN-20260818-001/contact-sheet.jpg")
                .expect("registered image should resolve");
        let source_bytes = fs::metadata(&source)
            .expect("source metadata should be readable")
            .len();
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "yuancipu-thumbnail-corrupt-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("cache directory should be created");
        let target = directory.join("cached.png");
        fs::write(&target, b"not an image").expect("corrupt cache should be written");

        let dimensions = read_or_create_thumbnail_file(&source, &target, 320)
            .expect("corrupt cache should be rebuilt");
        assert!(dimensions.0 <= 320 && dimensions.1 <= 320);
        assert!(image::image_dimensions(&target).is_ok());
        assert_eq!(
            fs::metadata(&source)
                .expect("source should remain readable")
                .len(),
            source_bytes
        );
        assert_eq!(
            fs::read_dir(&directory)
                .expect("cache should be readable")
                .count(),
            1
        );
        fs::remove_dir_all(&directory).expect("test directory should be removed");
    }

    #[test]
    fn failed_source_decode_leaves_no_cache_or_temporary_file() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "yuancipu-thumbnail-invalid-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("cache directory should be created");
        let source = directory.join("broken.png");
        let target = directory.join("cached.png");
        fs::write(&source, b"broken image body").expect("broken source should be written");

        assert!(create_thumbnail_file(&source, &target, 320).is_err());
        assert!(!target.exists());
        assert_eq!(
            fs::read_dir(&directory)
                .expect("directory should be readable")
                .count(),
            1
        );
        fs::remove_dir_all(&directory).expect("test directory should be removed");
    }

    #[test]
    #[ignore = "P8-07 explicit registered-image pressure test"]
    fn stress_repository_evaluation_images_with_four_workers_and_bounded_cache() {
        let root = repository_root()
            .canonicalize()
            .expect("repository should resolve");
        let mut sources = Vec::new();
        collect_images(&root.join("evaluations/cases"), &mut sources);
        collect_images(&root.join("evaluations/runs"), &mut sources);
        sources.sort();
        assert!(
            sources.len() >= 70,
            "real repository image corpus is too small"
        );
        let source_bytes = sources
            .iter()
            .map(|path| {
                fs::metadata(path)
                    .expect("source metadata should be readable")
                    .len()
            })
            .sum::<u64>();
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be valid")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "yuancipu-thumbnail-stress-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("stress cache should be created");

        let generation_started = Instant::now();
        let workers: Vec<_> = (0..4)
            .map(|worker| {
                let jobs: Vec<_> = sources
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| index % 4 == worker)
                    .map(|(index, path)| (index, path.clone()))
                    .collect();
                let directory = directory.clone();
                std::thread::spawn(move || {
                    for (index, source) in jobs {
                        let target = directory.join(format!("thumb-{index:03}.png"));
                        let dimensions = create_thumbnail_file(&source, &target, 512)
                            .expect("registered image thumbnail should be generated");
                        assert!(dimensions.0 <= 512 && dimensions.1 <= 512);
                    }
                })
            })
            .collect();
        for worker in workers {
            worker.join().expect("stress worker should not panic");
        }
        let generation_elapsed = generation_started.elapsed();

        let cache_started = Instant::now();
        let targets: Vec<_> = fs::read_dir(&directory)
            .expect("stress cache should be readable")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("png"))
            .collect();
        assert_eq!(targets.len(), sources.len());
        for target in &targets {
            assert!(image::image_dimensions(target).is_ok());
        }
        let cache_elapsed = cache_started.elapsed();
        assert!(cache_elapsed < generation_elapsed);
        let source_bytes_after = sources
            .iter()
            .map(|path| {
                fs::metadata(path)
                    .expect("source should remain readable")
                    .len()
            })
            .sum::<u64>();
        assert_eq!(source_bytes_after, source_bytes);

        let preserve = directory.join(format!("thumb-{:03}.png", sources.len() - 1));
        prune_thumbnail_cache_with_limits(&directory, &preserve, 32, 64 * 1024 * 1024)
            .expect("stress cache should be bounded");
        let remaining = fs::read_dir(&directory)
            .expect("bounded cache should be readable")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry.path().extension().and_then(|value| value.to_str()) == Some("png")
            })
            .count();
        assert!(preserve.is_file());
        assert!(remaining <= 32);
        eprintln!(
            "P8-07 IMAGE STRESS: {} sources, {} bytes, generation {:?}, cache read {:?}, remaining {}",
            sources.len(),
            source_bytes,
            generation_elapsed,
            cache_elapsed,
            remaining
        );
        fs::remove_dir_all(&directory).expect("stress directory should be removed");
    }
}
