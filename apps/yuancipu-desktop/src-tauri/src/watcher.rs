use crate::error::CommandError;
use crate::repository::validate_repository_path;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter, State};

const CHANGE_EVENT: &str = "repository-files-changed";
const ERROR_EVENT: &str = "repository-watch-error";
const DEBOUNCE_MILLIS: u64 = 350;

#[derive(Default)]
pub struct RepositoryWatcherState {
    watcher: Mutex<Option<RecommendedWatcher>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatcherStatus {
    status: &'static str,
    watched_paths: Vec<String>,
    debounce_millis: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RepositoryChangeBatch {
    paths: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RepositoryWatchError {
    message: String,
}

#[tauri::command]
pub fn start_repository_watch(
    app: AppHandle,
    state: State<'_, RepositoryWatcherState>,
    path: String,
) -> Result<WatcherStatus, CommandError> {
    validate_repository_path(Path::new(&path))
        .map_err(|message| CommandError::new("repository_invalid", message, true))?;
    let root = Path::new(&path)
        .canonicalize()
        .map_err(|error| watch_error(format!("无法解析仓库路径：{error}")))?;
    let (sender, receiver) = mpsc::channel::<notify::Result<Event>>();
    let mut watcher = notify::recommended_watcher(move |event| {
        let _ = sender.send(event);
    })
    .map_err(|error| watch_error(format!("无法建立仓库文件监听：{error}")))?;

    let mut watched = vec![
        (root.join("registry.json"), RecursiveMode::NonRecursive),
        (root.join("prompts"), RecursiveMode::Recursive),
        (root.join("evaluations"), RecursiveMode::Recursive),
    ];
    for relative in ["resources", "compositions"] {
        let target = root.join(relative);
        if target.is_dir() { watched.push((target, RecursiveMode::Recursive)); }
    }
    for (target, mode) in &watched {
        watcher
            .watch(target, *mode)
            .map_err(|error| watch_error(format!("无法监听 {}：{error}", target.display())))?;
    }

    let watched_paths = watched.iter().filter_map(|(path, _)|path.strip_prefix(&root).ok()).map(|p|p.to_string_lossy().replace('\\', "/")).collect();
    spawn_refresh_worker(app, root, receiver);
    let mut active = state
        .watcher
        .lock()
        .map_err(|_| watch_error("文件监听状态不可用。"))?;
    *active = Some(watcher);

    Ok(WatcherStatus {
        status: "watching",
        watched_paths,
        debounce_millis: DEBOUNCE_MILLIS,
    })
}

#[tauri::command]
pub fn stop_repository_watch(
    state: State<'_, RepositoryWatcherState>,
) -> Result<WatcherStatus, CommandError> {
    let mut active = state
        .watcher
        .lock()
        .map_err(|_| watch_error("文件监听状态不可用。"))?;
    *active = None;
    Ok(WatcherStatus {
        status: "stopped",
        watched_paths: Vec::new(),
        debounce_millis: DEBOUNCE_MILLIS,
    })
}

fn watch_error(message: impl Into<String>) -> CommandError {
    CommandError::new("repository_watch_failed", message, true)
}

fn spawn_refresh_worker(
    app: AppHandle,
    root: PathBuf,
    receiver: mpsc::Receiver<notify::Result<Event>>,
) {
    thread::spawn(move || {
        while let Ok(first) = receiver.recv() {
            let Some(events) =
                collect_until_quiet(&receiver, first, Duration::from_millis(DEBOUNCE_MILLIS))
            else {
                return;
            };

            let mut paths = Vec::new();
            for event in events {
                match event {
                    Ok(event) => paths.extend(normalize_event_paths(&root, &event.paths)),
                    Err(error) => {
                        let _ = app.emit(
                            ERROR_EVENT,
                            RepositoryWatchError {
                                message: format!("仓库文件监听失败：{error}"),
                            },
                        );
                    }
                }
            }
            paths.sort();
            paths.dedup();
            if !paths.is_empty() {
                let _ = app.emit(CHANGE_EVENT, RepositoryChangeBatch { paths });
            }
        }
    });
}

fn collect_until_quiet(
    receiver: &mpsc::Receiver<notify::Result<Event>>,
    first: notify::Result<Event>,
    quiet_period: Duration,
) -> Option<Vec<notify::Result<Event>>> {
    let mut events = vec![first];
    loop {
        match receiver.recv_timeout(quiet_period) {
            Ok(event) => events.push(event),
            Err(mpsc::RecvTimeoutError::Timeout) => return Some(events),
            Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        }
    }
}

fn normalize_event_paths(root: &Path, paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .filter_map(|path| path.strip_prefix(root).ok())
        .filter(|relative| {
            !relative.components().any(|part| {
                let value = part.as_os_str().to_string_lossy();
                matches!(
                    value.as_ref(),
                    ".git" | "node_modules" | "target" | ".fr-meta-prompt"
                )
            })
        })
        .map(|relative| relative.to_string_lossy().replace('\\', "/"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::{EventKind, event::ModifyKind};

    #[test]
    fn normalizes_only_paths_inside_the_watched_repository() {
        let root = PathBuf::from(r"D:\FR_AI\FR_Meta_prompt");
        let paths = vec![
            root.join("registry.json"),
            root.join("prompts/MP-TEST/versions/1.0.0/manifest.json"),
            PathBuf::from(r"D:\outside.txt"),
        ];
        let normalized = normalize_event_paths(&root, &paths);
        assert_eq!(
            normalized,
            vec![
                "registry.json".to_string(),
                "prompts/MP-TEST/versions/1.0.0/manifest.json".to_string()
            ]
        );
    }

    #[test]
    fn excludes_local_cache_and_build_paths() {
        let root = PathBuf::from(r"D:\FR_AI\FR_Meta_prompt");
        let paths = vec![
            root.join(".fr-meta-prompt/cache/index.json"),
            root.join("apps/yuancipu-desktop/node_modules/package.json"),
            root.join("prompts/MP-TEST/README.md"),
        ];
        assert_eq!(
            normalize_event_paths(&root, &paths),
            vec!["prompts/MP-TEST/README.md".to_string()]
        );
    }

    #[test]
    fn coalesces_multiple_file_events_until_the_queue_is_quiet() {
        let (sender, receiver) = mpsc::channel();
        sender
            .send(Ok(Event::new(EventKind::Modify(ModifyKind::Any))
                .add_path(PathBuf::from("registry.json"))))
            .expect("first event should be queued");
        sender
            .send(Ok(Event::new(EventKind::Modify(ModifyKind::Any))
                .add_path(PathBuf::from("prompts/MP-TEST/README.md"))))
            .expect("second event should be queued");

        let first = receiver.recv().expect("first event should be received");
        let batch = collect_until_quiet(&receiver, first, Duration::from_millis(2))
            .expect("active watcher should produce a batch");
        assert_eq!(batch.len(), 2);
    }
}
