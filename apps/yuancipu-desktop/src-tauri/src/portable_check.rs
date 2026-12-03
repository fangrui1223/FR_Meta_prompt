//! Opt-in packaging diagnostics. Normal launches never write a probe receipt.
use serde::Serialize;
use std::{ffi::OsString, fs::OpenOptions, io::Write, path::{Path, PathBuf}, sync::Mutex};
use tauri::Manager;

#[derive(Serialize)]
struct AssetReport {
    version: &'static str,
    production_protocol: bool,
    release_profile: bool,
    embedded_index: bool,
    javascript_assets: usize,
    stylesheet_assets: usize,
    passed: bool,
}

fn write_receipt(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path).map_err(|error| error.to_string())?;
    file.write_all(&serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?).map_err(|error| error.to_string())
}

pub fn run_cli(args: &[OsString]) -> Option<i32> {
    let flag = args.get(1)?.to_str()?;
    if !matches!(flag, "--portable-self-check" | "--portable-startup-check") { return None; }
    let Some(path) = args.get(2).filter(|_| args.len() == 3).map(PathBuf::from) else { return Some(2); };
    if !path.is_absolute() || path.exists() { return Some(2); }
    if flag == "--portable-startup-check" {
        crate::run_with_startup_probe(Some(path));
        return Some(0);
    }
    let context: tauri::Context<tauri::Wry> = tauri::generate_context!();
    let assets = context.assets();
    let mut report = AssetReport {
        version: env!("CARGO_PKG_VERSION"),
        production_protocol: !tauri::is_dev(),
        release_profile: !cfg!(debug_assertions),
        embedded_index: assets.get(&"index.html".into()).is_some(),
        javascript_assets: assets.iter().filter(|(key, bytes)| key.ends_with(".js") && !bytes.is_empty()).count(),
        stylesheet_assets: assets.iter().filter(|(key, bytes)| key.ends_with(".css") && !bytes.is_empty()).count(),
        passed: false,
    };
    report.passed = report.production_protocol && report.release_profile && report.embedded_index
        && report.javascript_assets > 0 && report.stylesheet_assets > 0;
    Some(if write_receipt(&path, &report).is_ok() && report.passed { 0 } else { 2 })
}

pub struct StartupProbe { receipt: Mutex<Option<PathBuf>> }

impl StartupProbe {
    pub fn new(receipt: Option<PathBuf>) -> Self { Self { receipt: Mutex::new(receipt) } }

    /// Called by the real React startup effect over IPC, never by window creation.
    pub fn record_frontend_ready(&self, app: &tauri::AppHandle) -> Result<(), String> {
        let mut target = self.receipt.lock().map_err(|error| error.to_string())?;
        let Some(path) = target.as_ref() else { return Ok(()); };
        let url = app.get_webview_window("main").ok_or("Missing main webview")?
            .url().map_err(|error| error.to_string())?;
        #[derive(Serialize)]
        struct StartupReport {
            version: &'static str,
            process_id: u32,
            production_protocol: bool,
            frontend_ready: bool,
            page_url: String,
        }
        write_receipt(path, &StartupReport {
            version: env!("CARGO_PKG_VERSION"), process_id: std::process::id(),
            production_protocol: !tauri::is_dev(), frontend_ready: true, page_url: url.to_string(),
        })?;
        *target = None;
        Ok(())
    }
}
