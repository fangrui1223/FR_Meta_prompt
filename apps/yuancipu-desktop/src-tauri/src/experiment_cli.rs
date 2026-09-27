//! Noninteractive bridge for isolated package verification. It calls exactly the
//! same synchronous dispatchers as the desktop commands; it has no alternate writer.
use serde_json::{json, Value};
use std::{ffi::OsString, fs, path::Path};

pub fn run(args: &[OsString]) -> Option<i32> {
    if args.get(1).and_then(|v| v.to_str()) != Some("--experiment-command-file") {
        return None;
    }
    let result = (|| -> Result<Value, String> {
        if args.len() != 3 {
            return Err("需要一个JSON命令文件。".into());
        }
        let file = Path::new(&args[2]);
        if fs::metadata(file).map_err(|e| e.to_string())?.len() > 4 * 1024 * 1024 {
            return Err("命令文件超过4MiB。".into());
        }
        let bytes = fs::read(file).map_err(|e| e.to_string())?;
        let request: Value =
            serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))
                .map_err(|e| e.to_string())?;
        let root = crate::experiments::root_path(Path::new(
            request["repositoryPath"]
                .as_str()
                .ok_or("缺少repositoryPath。")?,
        ))?;
        let action = request["action"].as_str().ok_or("缺少action。")?;
        match request["namespace"].as_str().unwrap_or("store") {
            "store" => crate::experiments::dispatch(&root, action, &request["payload"]),
            "archive" => crate::experiment_archive::dispatch(&root, action, &request["payload"]),
            _ => Err("非交互验证入口仅支持store和archive。".into()),
        }
    })();
    match result {
        Ok(value) => {
            println!(
                "{}",
                json!({"ok":true,"version":env!("CARGO_PKG_VERSION"),"result":value})
            );
            Some(0)
        }
        Err(error) => {
            println!("{}", json!({"ok":false,"error":error}));
            Some(1)
        }
    }
}
