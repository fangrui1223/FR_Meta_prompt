use crate::{
    error::CommandError, indexer::resolve_registered_path, repository::validate_repository_path,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::ImageFormat;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{BufReader, Cursor, Read},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
use tauri::{AppHandle, Manager};

const MAX_INITIAL_PATHS: usize = 32;
const MAX_INTAKE_IMAGES: usize = 60;
const MAX_REJECTIONS: usize = 30;
const MAX_DIRECTORY_DEPTH: usize = 5;
const MAX_SOURCE_BYTES: u64 = 100 * 1024 * 1024;
const MAX_SOURCE_PIXELS: u64 = 100_000_000;
const PREVIEW_EDGE: u32 = 220;
const MAX_PROMPT_FILES: usize = 20;
const MAX_PROMPT_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntakeSourceItem {
    id: String,
    name: String,
    source_path: String,
    size_bytes: u64,
    width: u32,
    height: u32,
    target_kind: String,
    preview_data_url: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntakeRejectedItem {
    name: String,
    source_path: String,
    reason: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntakeInspectionResult {
    items: Vec<IntakeSourceItem>,
    rejected: Vec<IntakeRejectedItem>,
    total_bytes: u64,
    truncated: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntakePromptItem {
    id: String,
    name: String,
    source_path: String,
    content: String,
    suggested_shot: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntakePromptResult {
    items: Vec<IntakePromptItem>,
    rejected: Vec<IntakeRejectedItem>,
    truncated: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntakeCaseReference {
    source_path: String,
    role_id: String,
    sequence: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExactCaseMatch {
    case_reference: String,
    title: String,
    status: String,
    reference_count: usize,
    reference_board: Option<String>,
    signature_version: u32,
    signature: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseMatchResult {
    exact_matches: Vec<ExactCaseMatch>,
    checked_cases: usize,
    candidate_signature_v1: String,
    candidate_signature_v2: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualRoleEvidence {
    role_id: String,
    current_count: usize,
    candidate_count: usize,
    matched_count: usize,
    similarity: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualCaseCandidate {
    case_reference: String,
    title: String,
    reference_board: Option<String>,
    similarity: f64,
    role_evidence: Vec<VisualRoleEvidence>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualCaseMatchResult {
    candidates: Vec<VisualCaseCandidate>,
    checked_cases: usize,
    algorithm: String,
    threshold: f64,
}

#[derive(Debug, Deserialize)]
struct CaseRegistry {
    #[serde(default)]
    evaluation_cases: Vec<RegisteredCase>,
}

#[derive(Debug, Deserialize)]
struct RegisteredCase {
    case_id: String,
    version: String,
    status: String,
    title: String,
    prompt_family: String,
    reference_signature: String,
    reference_count: usize,
    path: String,
    reference_board: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CaseDocument {
    schema_version: u32,
    #[serde(default)]
    reference_signature_version: Option<u32>,
    reference_signature: String,
}

#[tauri::command]
pub async fn inspect_intake_sources(
    repository_path: String,
    source_paths: Vec<String>,
    target_kind: String,
) -> Result<IntakeInspectionResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        validate_repository_path(Path::new(&repository_path))?;
        inspect_sources(&source_paths, &target_kind)
    })
    .await
    .map_err(|error| intake_error(format!("投递检查任务异常结束：{error}")))?
    .map_err(intake_error)
}

#[tauri::command]
pub async fn read_intake_prompt_sources(
    repository_path: String,
    source_paths: Vec<String>,
) -> Result<IntakePromptResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        validate_repository_path(Path::new(&repository_path))?;
        read_prompt_sources(&source_paths)
    })
    .await
    .map_err(|error| intake_error(format!("思考模型输出读取任务异常结束：{error}")))?
    .map_err(intake_error)
}

#[tauri::command]
pub async fn match_intake_cases(
    repository_path: String,
    prompt_id: String,
    references: Vec<IntakeCaseReference>,
) -> Result<CaseMatchResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let repository = validate_repository_path(Path::new(&repository_path))?;
        let root = Path::new(&repository.path)
            .canonicalize()
            .map_err(|error| format!("无法解析仓库路径：{error}"))?;
        match_case_sources(&root, &prompt_id, &references)
    })
    .await
    .map_err(|error| intake_error(format!("Case 精确匹配任务异常结束：{error}")))?
    .map_err(intake_error)
}

#[tauri::command]
pub async fn find_visually_similar_cases(
    app: AppHandle,
    repository_path: String,
    prompt_id: String,
    references: Vec<IntakeCaseReference>,
) -> Result<VisualCaseMatchResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let repository = validate_repository_path(Path::new(&repository_path))?;
        let root = Path::new(&repository.path)
            .canonicalize()
            .map_err(|error| format!("无法解析仓库路径：{error}"))?;
        let cache = app
            .path()
            .app_cache_dir()
            .map_err(|error| format!("无法定位视觉哈希缓存：{error}"))?
            .join("visual-hashes");
        visually_similar_cases(&root, &prompt_id, &references, Some(&cache))
    })
    .await
    .map_err(|error| intake_error(format!("Case 视觉相似检查任务异常结束：{error}")))?
    .map_err(intake_error)
}

fn inspect_sources(
    source_paths: &[String],
    target_kind: &str,
) -> Result<IntakeInspectionResult, String> {
    if !matches!(target_kind, "reference" | "generated") {
        return Err("投递区域必须是参考图或生成图。".into());
    }
    if source_paths.is_empty() || source_paths.len() > MAX_INITIAL_PATHS {
        return Err(format!("每次请选择 1—{MAX_INITIAL_PATHS} 个图片或文件夹。"));
    }

    let mut candidates = Vec::new();
    let mut rejected = Vec::new();
    let mut truncated = false;
    for value in source_paths {
        let source = PathBuf::from(value);
        let metadata = match fs::symlink_metadata(&source) {
            Ok(metadata) => metadata,
            Err(error) => {
                push_rejection(&mut rejected, &source, format!("无法访问：{error}"));
                continue;
            }
        };
        if metadata.file_type().is_symlink() {
            push_rejection(&mut rejected, &source, "不读取符号链接或目录联接。".into());
        } else if metadata.is_file() {
            candidates.push(source);
        } else if metadata.is_dir() {
            collect_directory(&source, 0, &mut candidates, &mut rejected, &mut truncated)?;
        } else {
            push_rejection(&mut rejected, &source, "不是普通文件或文件夹。".into());
        }
        if candidates.len() >= MAX_INTAKE_IMAGES {
            truncated = true;
            break;
        }
    }

    candidates.sort_by_key(|path| path.to_string_lossy().to_ascii_lowercase());
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    let mut total_bytes = 0u64;
    for source in candidates {
        if items.len() >= MAX_INTAKE_IMAGES {
            truncated = true;
            break;
        }
        let canonical = match source.canonicalize() {
            Ok(path) => path,
            Err(error) => {
                push_rejection(&mut rejected, &source, format!("无法解析来源：{error}"));
                continue;
            }
        };
        let dedupe_key = canonical.to_string_lossy().to_ascii_lowercase();
        if !seen.insert(dedupe_key) {
            continue;
        }
        match inspect_image(&canonical, target_kind) {
            Ok(item) => {
                total_bytes = total_bytes.saturating_add(item.size_bytes);
                items.push(item);
            }
            Err(reason) => push_rejection(&mut rejected, &canonical, reason),
        }
    }
    Ok(IntakeInspectionResult {
        items,
        rejected,
        total_bytes,
        truncated,
    })
}

fn read_prompt_sources(source_paths: &[String]) -> Result<IntakePromptResult, String> {
    if source_paths.is_empty() || source_paths.len() > MAX_INITIAL_PATHS {
        return Err(format!(
            "每次请选择 1—{MAX_INITIAL_PATHS} 个 TXT/MD 文件或文件夹。"
        ));
    }
    let mut candidates = Vec::new();
    let mut rejected = Vec::new();
    let mut truncated = false;
    for value in source_paths {
        let source = PathBuf::from(value);
        let metadata = match fs::symlink_metadata(&source) {
            Ok(metadata) => metadata,
            Err(error) => {
                push_rejection(&mut rejected, &source, format!("无法访问：{error}"));
                continue;
            }
        };
        if metadata.file_type().is_symlink() {
            push_rejection(&mut rejected, &source, "不读取符号链接或目录联接。".into());
        } else if metadata.is_file() {
            candidates.push(source);
        } else if metadata.is_dir() {
            collect_prompt_directory(&source, 0, &mut candidates, &mut rejected, &mut truncated)?;
        }
        if candidates.len() >= MAX_PROMPT_FILES {
            truncated = true;
            break;
        }
    }
    candidates.sort_by_key(|path| path.to_string_lossy().to_ascii_lowercase());
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for source in candidates {
        if items.len() >= MAX_PROMPT_FILES {
            truncated = true;
            break;
        }
        let canonical = match source.canonicalize() {
            Ok(path) => path,
            Err(error) => {
                push_rejection(&mut rejected, &source, format!("无法解析来源：{error}"));
                continue;
            }
        };
        if !seen.insert(canonical.to_string_lossy().to_ascii_lowercase()) {
            continue;
        }
        let extension = canonical
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(extension.as_str(), "txt" | "md") {
            push_rejection(
                &mut rejected,
                &canonical,
                "仅接受 UTF-8 TXT 或 Markdown 文件。".into(),
            );
            continue;
        }
        let metadata =
            fs::metadata(&canonical).map_err(|error| format!("无法读取文件信息：{error}"))?;
        if metadata.len() > MAX_PROMPT_BYTES {
            push_rejection(
                &mut rejected,
                &canonical,
                "单个提示词文件超过 2 MB 安全上限。".into(),
            );
            continue;
        }
        let content = match fs::read_to_string(&canonical) {
            Ok(value) => value,
            Err(_) => {
                push_rejection(
                    &mut rejected,
                    &canonical,
                    "文件不是有效 UTF-8 文本。".into(),
                );
                continue;
            }
        };
        let name = canonical
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| "未命名提示词".into());
        let id = format!(
            "{:x}",
            Sha256::digest(format!(
                "{}|{}|{}",
                canonical.to_string_lossy(),
                metadata.len(),
                content
            ))
        );
        items.push(IntakePromptItem {
            id,
            suggested_shot: suggested_shot(&name),
            name,
            source_path: canonical.to_string_lossy().into_owned(),
            content,
        });
    }
    Ok(IntakePromptResult {
        items,
        rejected,
        truncated,
    })
}

fn collect_prompt_directory(
    directory: &Path,
    depth: usize,
    candidates: &mut Vec<PathBuf>,
    rejected: &mut Vec<IntakeRejectedItem>,
    truncated: &mut bool,
) -> Result<(), String> {
    if depth > 3 {
        push_rejection(
            rejected,
            directory,
            "提示词文件夹层级超过 3 层，已停止向下读取。".into(),
        );
        return Ok(());
    }
    let mut entries = fs::read_dir(directory)
        .map_err(|error| format!("无法读取文件夹 {}：{error}", directory.display()))?
        .filter_map(Result::ok)
        .collect::<Vec<_>>();
    entries.sort_by_key(|entry| entry.file_name().to_string_lossy().to_ascii_lowercase());
    for entry in entries {
        if candidates.len() >= MAX_PROMPT_FILES {
            *truncated = true;
            return Ok(());
        }
        let path = entry.path();
        let metadata = match fs::symlink_metadata(&path) {
            Ok(value) => value,
            Err(error) => {
                push_rejection(rejected, &path, format!("无法读取：{error}"));
                continue;
            }
        };
        if metadata.file_type().is_symlink() {
            push_rejection(rejected, &path, "不读取符号链接或目录联接。".into());
        } else if metadata.is_dir() {
            collect_prompt_directory(&path, depth + 1, candidates, rejected, truncated)?;
        } else if metadata.is_file() {
            candidates.push(path);
        }
    }
    Ok(())
}

fn suggested_shot(name: &str) -> Option<String> {
    let lowered = name.to_ascii_lowercase();
    (1..=9).map(|shot| format!("{shot:02}")).find(|shot| {
        lowered.contains(&format!("prompt-{shot}"))
            || lowered.contains(&format!("prompt_{shot}"))
            || lowered.starts_with(&format!("{shot}."))
    })
}

fn match_case_sources(
    root: &Path,
    prompt_id: &str,
    references: &[IntakeCaseReference],
) -> Result<CaseMatchResult, String> {
    if references.is_empty() || references.len() > MAX_INTAKE_IMAGES {
        return Err("Case 匹配需要 1—60 张已确认职责的参考图。".into());
    }
    let mut canonical = Vec::with_capacity(references.len());
    let mut sequences = HashSet::new();
    for reference in references {
        if !valid_role_id(&reference.role_id) {
            return Err(format!("参考职责 ID 无效：{}", reference.role_id));
        }
        if !(1..=9999).contains(&reference.sequence)
            || !sequences.insert((reference.role_id.clone(), reference.sequence))
        {
            return Err(format!(
                "职责 {} 的图片顺序必须在 1—9999 内且不能重复。",
                reference.role_id
            ));
        }
        let source = PathBuf::from(&reference.source_path)
            .canonicalize()
            .map_err(|error| format!("无法解析参考图来源：{error}"))?;
        validate_explicit_image(&source)?;
        canonical.push(CaseReferenceHash {
            file_name: source
                .file_name()
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_default(),
            role_id: reference.role_id.clone(),
            sequence: reference.sequence,
            sha256: sha256_file(&source)?,
        });
    }
    let signature_v1 = signature_v1(&canonical);
    let signature_v2 = signature_v2(&canonical);
    let registry: CaseRegistry = serde_json::from_str(
        &fs::read_to_string(root.join("registry.json"))
            .map_err(|error| format!("无法读取 registry.json：{error}"))?,
    )
    .map_err(|error| format!("registry.json 无法解析：{error}"))?;
    let registered = registry
        .evaluation_cases
        .into_iter()
        .filter(|case| case.prompt_family == prompt_id)
        .collect::<Vec<_>>();
    let checked_cases = registered.len();
    let mut exact_matches = Vec::new();
    for case in registered {
        let directory = resolve_registered_path(root, &case.path)?;
        let document: CaseDocument = serde_json::from_str(
            &fs::read_to_string(directory.join("case.json"))
                .map_err(|error| format!("无法读取 {}：{error}", case.path))?,
        )
        .map_err(|error| format!("Case 无法解析：{}：{error}", case.path))?;
        let signature_version = document
            .reference_signature_version
            .unwrap_or(if document.schema_version >= 2 { 2 } else { 1 });
        let candidate = if signature_version == 2 {
            &signature_v2
        } else {
            &signature_v1
        };
        if case.reference_count == references.len()
            && case.reference_signature == *candidate
            && document.reference_signature == *candidate
        {
            exact_matches.push(ExactCaseMatch {
                case_reference: format!("{}@{}", case.case_id, case.version),
                title: case.title,
                status: case.status,
                reference_count: case.reference_count,
                reference_board: case.reference_board,
                signature_version,
                signature: candidate.clone(),
            });
        }
    }
    Ok(CaseMatchResult {
        exact_matches,
        checked_cases,
        candidate_signature_v1: signature_v1,
        candidate_signature_v2: signature_v2,
    })
}

struct CaseReferenceHash {
    file_name: String,
    role_id: String,
    sequence: u32,
    sha256: String,
}

fn signature_v1(references: &[CaseReferenceHash]) -> String {
    let mut ordered = references.iter().collect::<Vec<_>>();
    ordered.sort_by(|left, right| {
        left.role_id
            .cmp(&right.role_id)
            .then_with(|| left.file_name.cmp(&right.file_name))
    });
    sha256_text(
        &ordered
            .into_iter()
            .map(|item| format!("{}|{}", item.role_id, item.sha256))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

fn signature_v2(references: &[CaseReferenceHash]) -> String {
    let mut ordered = references.iter().collect::<Vec<_>>();
    ordered.sort_by(|left, right| {
        left.role_id
            .cmp(&right.role_id)
            .then_with(|| left.sequence.cmp(&right.sequence))
    });
    sha256_text(
        &ordered
            .into_iter()
            .map(|item| format!("v2|{}|{:04}|{}", item.role_id, item.sequence, item.sha256))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

fn sha256_text(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let file = fs::File::open(path).map_err(|error| format!("无法打开参考图：{error}"))?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|error| format!("无法读取参考图：{error}"))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub(crate) fn validate_explicit_image(source: &Path) -> Result<(), String> {
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp") || !source.is_file() {
        return Err("参考图必须是可访问的 JPG、PNG 或 WebP 普通文件。".into());
    }
    let metadata = fs::metadata(source).map_err(|error| format!("无法读取参考图信息：{error}"))?;
    if metadata.len() > MAX_SOURCE_BYTES {
        return Err("单张参考图超过 100 MB 安全上限。".into());
    }
    let (width, height) =
        image::image_dimensions(source).map_err(|error| format!("无法识别参考图尺寸：{error}"))?;
    if u64::from(width) * u64::from(height) > MAX_SOURCE_PIXELS {
        return Err("参考图像素总量超过 1 亿安全上限。".into());
    }
    Ok(())
}

fn valid_role_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && !value.starts_with('-')
        && !value.ends_with('-')
        && value.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        })
}

const VISUAL_SIMILARITY_THRESHOLD: f64 = 0.72;

fn visually_similar_cases(
    root: &Path,
    prompt_id: &str,
    references: &[IntakeCaseReference],
    cache: Option<&Path>,
) -> Result<VisualCaseMatchResult, String> {
    if references.is_empty() || references.len() > MAX_INTAKE_IMAGES {
        return Err("视觉相似检查需要 1—60 张已确认职责的参考图。".into());
    }
    let current = visual_hashes_for_sources(references, cache)?;
    let registry: CaseRegistry = serde_json::from_str(
        &fs::read_to_string(root.join("registry.json"))
            .map_err(|error| format!("无法读取 registry.json：{error}"))?,
    )
    .map_err(|error| format!("registry.json 无法解析：{error}"))?;
    let registered = registry
        .evaluation_cases
        .into_iter()
        .filter(|case| case.prompt_family == prompt_id)
        .collect::<Vec<_>>();
    let checked_cases = registered.len();
    let mut candidates = Vec::new();
    for case in registered {
        let directory = resolve_registered_path(root, &case.path)?;
        let value: Value = serde_json::from_str(
            &fs::read_to_string(directory.join("case.json"))
                .map_err(|error| format!("无法读取 {}：{error}", case.path))?,
        )
        .map_err(|error| format!("Case 无法解析：{}：{error}", case.path))?;
        let candidate_hashes = visual_hashes_for_case(&directory, &value, cache)?;
        let (similarity, role_evidence) = visual_similarity(&current, &candidate_hashes);
        if similarity >= VISUAL_SIMILARITY_THRESHOLD {
            candidates.push(VisualCaseCandidate {
                case_reference: format!("{}@{}", case.case_id, case.version),
                title: case.title,
                reference_board: case.reference_board,
                similarity,
                role_evidence,
            });
        }
    }
    candidates.sort_by(|left, right| {
        right
            .similarity
            .total_cmp(&left.similarity)
            .then_with(|| left.case_reference.cmp(&right.case_reference))
    });
    candidates.truncate(5);
    Ok(VisualCaseMatchResult {
        candidates,
        checked_cases,
        algorithm: "dhash64-role-aware-v1".into(),
        threshold: VISUAL_SIMILARITY_THRESHOLD,
    })
}

fn visual_hashes_for_sources(
    references: &[IntakeCaseReference],
    cache: Option<&Path>,
) -> Result<BTreeMap<String, Vec<(u32, u64)>>, String> {
    let mut result: BTreeMap<String, Vec<(u32, u64)>> = BTreeMap::new();
    let mut sequences = HashSet::new();
    for reference in references {
        if !valid_role_id(&reference.role_id)
            || !(1..=9999).contains(&reference.sequence)
            || !sequences.insert((reference.role_id.clone(), reference.sequence))
        {
            return Err("参考职责或顺序无效，不能进行视觉相似检查。".into());
        }
        let path = PathBuf::from(&reference.source_path)
            .canonicalize()
            .map_err(|error| format!("无法解析参考图来源：{error}"))?;
        validate_explicit_image(&path)?;
        result
            .entry(reference.role_id.clone())
            .or_default()
            .push((reference.sequence, dhash64(&path, cache)?));
    }
    result
        .values_mut()
        .for_each(|items| items.sort_by_key(|(sequence, _)| *sequence));
    Ok(result)
}

fn visual_hashes_for_case(
    directory: &Path,
    document: &Value,
    cache: Option<&Path>,
) -> Result<BTreeMap<String, Vec<(u32, u64)>>, String> {
    let roles = document
        .get("reference_roles")
        .and_then(Value::as_object)
        .ok_or("Case 缺少 reference_roles。")?;
    let mut result = BTreeMap::new();
    for (role_id, entries) in roles {
        let entries = entries
            .as_array()
            .ok_or_else(|| format!("Case 职责 {role_id} 不是图片列表。"))?;
        let mut images = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
            let relative = entry
                .get("path")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("Case 职责 {role_id} 图片缺少路径。"))?;
            let source = directory
                .join(relative)
                .canonicalize()
                .map_err(|error| format!("Case 参考图不存在：{relative}：{error}"))?;
            if !source.starts_with(directory) {
                return Err("Case 参考图越出 Case 目录。".into());
            }
            let sequence = entry
                .get("sequence")
                .and_then(Value::as_u64)
                .and_then(|value| u32::try_from(value).ok())
                .unwrap_or((index + 1) as u32);
            images.push((sequence, dhash64(&source, cache)?));
        }
        images.sort_by_key(|(sequence, _)| *sequence);
        result.insert(role_id.clone(), images);
    }
    Ok(result)
}

fn visual_similarity(
    current: &BTreeMap<String, Vec<(u32, u64)>>,
    candidate: &BTreeMap<String, Vec<(u32, u64)>>,
) -> (f64, Vec<VisualRoleEvidence>) {
    let role_ids = current
        .keys()
        .chain(candidate.keys())
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let mut total_similarity = 0.0;
    let mut total_denominator = 0usize;
    let mut evidence = Vec::new();
    for role_id in role_ids {
        let current_images = current.get(&role_id).cloned().unwrap_or_default();
        let candidate_images = candidate.get(&role_id).cloned().unwrap_or_default();
        let denominator = current_images.len().max(candidate_images.len());
        if denominator == 0 {
            continue;
        }
        let mut available = candidate_images
            .iter()
            .map(|(_, hash)| *hash)
            .collect::<Vec<_>>();
        let mut score = 0.0;
        let mut matched = 0usize;
        for (_, current_hash) in &current_images {
            let best = available
                .iter()
                .enumerate()
                .map(|(index, hash)| (index, hash_similarity(*current_hash, *hash)))
                .max_by(|left, right| left.1.total_cmp(&right.1));
            if let Some((index, similarity)) = best {
                score += similarity;
                matched += 1;
                available.remove(index);
            }
        }
        let role_similarity = score / denominator as f64;
        total_similarity += score;
        total_denominator += denominator;
        evidence.push(VisualRoleEvidence {
            role_id,
            current_count: current_images.len(),
            candidate_count: candidate_images.len(),
            matched_count: matched,
            similarity: role_similarity,
        });
    }
    (
        if total_denominator == 0 {
            0.0
        } else {
            total_similarity / total_denominator as f64
        },
        evidence,
    )
}

fn dhash64(path: &Path, cache: Option<&Path>) -> Result<u64, String> {
    if let Some(directory) = cache {
        let metadata =
            fs::metadata(path).map_err(|error| format!("无法读取视觉相似参考图信息：{error}"))?;
        let modified = metadata
            .modified()
            .ok()
            .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
            .map(|value| value.as_nanos())
            .unwrap_or_default();
        let key = format!(
            "{:x}",
            Sha256::digest(format!(
                "dhash64-v1|{}|{}|{}",
                path.to_string_lossy(),
                metadata.len(),
                modified
            ))
        );
        let target = directory.join(format!("{key}.txt"));
        if let Ok(value) = fs::read_to_string(&target) {
            if let Ok(hash) = u64::from_str_radix(value.trim(), 16) {
                return Ok(hash);
            }
        }
        let hash = dhash64_uncached(path)?;
        fs::create_dir_all(directory).map_err(|error| format!("无法创建视觉哈希缓存：{error}"))?;
        let temporary = directory.join(format!("{key}-{}.tmp", std::process::id()));
        fs::write(&temporary, format!("{hash:016x}\n"))
            .map_err(|error| format!("无法写入视觉哈希缓存：{error}"))?;
        if fs::rename(&temporary, &target).is_err() {
            let _ = fs::remove_file(&temporary);
        }
        return Ok(hash);
    }
    dhash64_uncached(path)
}

fn dhash64_uncached(path: &Path) -> Result<u64, String> {
    let image = image::open(path).map_err(|error| format!("无法解码视觉相似参考图：{error}"))?;
    let gray = image
        .resize_exact(9, 8, image::imageops::FilterType::Triangle)
        .to_luma8();
    let mut hash = 0u64;
    for y in 0..8 {
        for x in 0..8 {
            hash <<= 1;
            if gray.get_pixel(x, y)[0] > gray.get_pixel(x + 1, y)[0] {
                hash |= 1;
            }
        }
    }
    Ok(hash)
}

fn hash_similarity(left: u64, right: u64) -> f64 {
    1.0 - f64::from((left ^ right).count_ones()) / 64.0
}

fn collect_directory(
    directory: &Path,
    depth: usize,
    candidates: &mut Vec<PathBuf>,
    rejected: &mut Vec<IntakeRejectedItem>,
    truncated: &mut bool,
) -> Result<(), String> {
    if depth > MAX_DIRECTORY_DEPTH {
        push_rejection(
            rejected,
            directory,
            format!("文件夹层级超过 {MAX_DIRECTORY_DEPTH} 层，已停止向下读取。"),
        );
        return Ok(());
    }
    let mut entries = fs::read_dir(directory)
        .map_err(|error| format!("无法读取文件夹 {}：{error}", directory.display()))?
        .filter_map(Result::ok)
        .collect::<Vec<_>>();
    entries.sort_by_key(|entry| entry.file_name().to_string_lossy().to_ascii_lowercase());
    for entry in entries {
        if candidates.len() >= MAX_INTAKE_IMAGES {
            *truncated = true;
            return Ok(());
        }
        let path = entry.path();
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) => {
                push_rejection(rejected, &path, format!("无法读取：{error}"));
                continue;
            }
        };
        if metadata.file_type().is_symlink() {
            push_rejection(rejected, &path, "不读取符号链接或目录联接。".into());
        } else if metadata.is_dir() {
            collect_directory(&path, depth + 1, candidates, rejected, truncated)?;
        } else if metadata.is_file() {
            candidates.push(path);
        }
    }
    Ok(())
}

fn inspect_image(source: &Path, target_kind: &str) -> Result<IntakeSourceItem, String> {
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp") {
        return Err("仅接受 JPG、PNG 或 WebP 图片。".into());
    }
    let metadata = fs::metadata(source).map_err(|error| format!("无法读取文件信息：{error}"))?;
    if metadata.len() > MAX_SOURCE_BYTES {
        return Err("单张图片超过 100 MB 安全上限。".into());
    }
    let (width, height) =
        image::image_dimensions(source).map_err(|error| format!("无法识别图片尺寸：{error}"))?;
    if u64::from(width) * u64::from(height) > MAX_SOURCE_PIXELS {
        return Err("图片像素总量超过 1 亿安全上限。".into());
    }
    let decoded = image::open(source).map_err(|error| format!("无法解码图片：{error}"))?;
    let preview = decoded.thumbnail(PREVIEW_EDGE, PREVIEW_EDGE);
    let mut bytes = Cursor::new(Vec::new());
    preview
        .write_to(&mut bytes, ImageFormat::Png)
        .map_err(|error| format!("无法生成投递预览：{error}"))?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map(|value| value.as_nanos())
        .unwrap_or_default();
    let id = format!(
        "{:x}",
        Sha256::digest(format!(
            "{}|{}|{}",
            source.to_string_lossy(),
            metadata.len(),
            modified
        ))
    );
    Ok(IntakeSourceItem {
        id,
        name: source
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| "未命名图片".into()),
        source_path: source.to_string_lossy().into_owned(),
        size_bytes: metadata.len(),
        width,
        height,
        target_kind: target_kind.into(),
        preview_data_url: format!(
            "data:image/png;base64,{}",
            STANDARD.encode(bytes.into_inner())
        ),
    })
}

fn push_rejection(rejected: &mut Vec<IntakeRejectedItem>, source: &Path, reason: String) {
    if rejected.len() >= MAX_REJECTIONS {
        return;
    }
    rejected.push(IntakeRejectedItem {
        name: source
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| source.to_string_lossy().into_owned()),
        source_path: source.to_string_lossy().into_owned(),
        reason,
    });
}

fn intake_error(message: impl Into<String>) -> CommandError {
    CommandError::new("intake_inspection_failed", message, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn inspects_an_explicit_image_without_modifying_it() {
        let source = repository_root()
            .join("evaluations/runs/RUN-20260818-001/contact-sheet.jpg")
            .canonicalize()
            .expect("image should exist");
        let before = fs::metadata(&source)
            .expect("metadata should be readable")
            .len();
        let result = inspect_sources(&[source.to_string_lossy().into_owned()], "generated")
            .expect("inspection should pass");
        assert_eq!(result.items.len(), 1);
        assert!(result.rejected.is_empty());
        assert!(
            result.items[0]
                .preview_data_url
                .starts_with("data:image/png;base64,")
        );
        assert_eq!(
            fs::metadata(&source).expect("source should remain").len(),
            before
        );
    }

    #[test]
    fn rejects_unsupported_sources_and_invalid_targets() {
        let source = repository_root()
            .join("README.md")
            .canonicalize()
            .expect("readme should exist");
        let result = inspect_sources(&[source.to_string_lossy().into_owned()], "reference")
            .expect("inspection can report rejection");
        assert!(result.items.is_empty());
        assert_eq!(result.rejected.len(), 1);
        assert!(inspect_sources(&[source.to_string_lossy().into_owned()], "unknown").is_err());
    }

    #[test]
    fn reads_utf8_prompt_files_and_suggests_the_shot() {
        let source = repository_root().join("evaluations/runs/RUN-20260825-001/reasoning-output/individual-prompts/prompt-01.md").canonicalize().expect("prompt should exist");
        let result = read_prompt_sources(&[source.to_string_lossy().into_owned()])
            .expect("prompt should be readable");
        assert_eq!(result.items.len(), 1);
        assert_eq!(result.items[0].suggested_shot.as_deref(), Some("01"));
        assert!(!result.items[0].content.is_empty());
    }

    #[test]
    fn exactly_matches_an_existing_case_by_content_and_roles() {
        let root = repository_root()
            .canonicalize()
            .expect("repository should resolve");
        let base = root.join("evaluations/cases/CASE-ECOM-TROUSERS-005/1.0.0/references");
        let references = [
            ("identity", "identity/01-identity.png"),
            ("product", "product/02-product.jpg"),
            ("styling", "styling/03-styling.png"),
            ("style", "style/04-style.jpg"),
        ]
        .into_iter()
        .map(|(role_id, path)| IntakeCaseReference {
            source_path: base.join(path).to_string_lossy().into_owned(),
            role_id: role_id.into(),
            sequence: 1,
        })
        .collect::<Vec<_>>();
        let result = match_case_sources(&root, "MP-ECOM-TROUSERS-001", &references)
            .expect("case match should pass");
        assert_eq!(result.exact_matches.len(), 1);
        assert_eq!(
            result.exact_matches[0].case_reference,
            "CASE-ECOM-TROUSERS-005@1.0.0"
        );
        assert_eq!(result.exact_matches[0].signature_version, 1);
    }

    #[test]
    fn finds_a_resized_reference_as_visual_evidence_without_exact_reuse() {
        let root = repository_root()
            .canonicalize()
            .expect("repository should resolve");
        let base = root.join("evaluations/cases/CASE-ECOM-TROUSERS-005/1.0.0/references");
        let directory =
            std::env::temp_dir().join(format!("yuancipu-visual-case-{}", std::process::id()));
        fs::create_dir_all(&directory).expect("temp directory should be created");
        let resized = directory.join("identity-resized.jpg");
        image::open(base.join("identity/01-identity.png"))
            .expect("identity should decode")
            .resize(900, 900, image::imageops::FilterType::Lanczos3)
            .save(&resized)
            .expect("resized fixture should save");
        let references = [
            ("identity", resized),
            ("product", base.join("product/02-product.jpg")),
            ("styling", base.join("styling/03-styling.png")),
            ("style", base.join("style/04-style.jpg")),
        ]
        .into_iter()
        .map(|(role_id, path)| IntakeCaseReference {
            source_path: path.to_string_lossy().into_owned(),
            role_id: role_id.into(),
            sequence: 1,
        })
        .collect::<Vec<_>>();
        assert!(
            match_case_sources(&root, "MP-ECOM-TROUSERS-001", &references)
                .expect("exact matching should run")
                .exact_matches
                .is_empty()
        );
        let result = visually_similar_cases(&root, "MP-ECOM-TROUSERS-001", &references, None)
            .expect("visual matching should run");
        let candidate = result
            .candidates
            .iter()
            .find(|item| item.case_reference == "CASE-ECOM-TROUSERS-005@1.0.0")
            .expect("resized Case should be suggested");
        assert!(candidate.similarity > 0.9);
        fs::remove_dir_all(&directory).expect("temp directory should be removed");
    }
}
