use crate::{error::CommandError, repository::validate_repository_path};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsResult {
    generated_at_epoch_ms: u128,
    overall_status: String,
    checks: Vec<DiagnosticCheck>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticCheck {
    id: String,
    label: String,
    status: String,
    summary: String,
    details: String,
    duration_ms: u128,
}

#[tauri::command]
pub async fn run_repository_diagnostics(
    repository_path: String,
) -> Result<DiagnosticsResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        run_repository_diagnostics_path(Path::new(&repository_path))
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "repository_diagnostics_failed",
            format!("诊断任务异常结束：{error}"),
            true,
        )
    })?
    .map_err(|message| CommandError::new("repository_diagnostics_failed", message, true))
}

#[tauri::command]
pub async fn run_environment_diagnostics() -> Result<DiagnosticsResult, CommandError> {
    tauri::async_runtime::spawn_blocking(|| finish_diagnostics(run_environment_checks()))
        .await
        .map_err(|error| {
            CommandError::new(
                "environment_diagnostics_failed",
                format!("便携环境检查异常结束：{error}"),
                true,
            )
        })?
        .map_err(|message| CommandError::new("environment_diagnostics_failed", message, true))
}

fn run_repository_diagnostics_path(repository_path: &Path) -> Result<DiagnosticsResult, String> {
    let identity_started = Instant::now();
    let repository = validate_repository_path(repository_path)?;
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("无法解析仓库路径：{error}"))?;
    let mut checks = run_environment_checks();
    checks.push(DiagnosticCheck {
        id: "repository_identity".into(),
        label: "仓库身份与入口".into(),
        status: "passed".into(),
        summary: format!(
            "{} · Schema {} · {} 家族 / {} Case / {} Run",
            repository.repository_id,
            repository.schema_version,
            repository.prompt_family_count,
            repository.case_count,
            repository.run_count,
        ),
        details: "registry.json、AGENTS.md、prompts、evaluations 与固定校验脚本均存在；仓库 ID 符合应用白名单。".into(),
        duration_ms: identity_started.elapsed().as_millis(),
    });
    checks.push(run_validator(
        &root,
        "yuancipu_contracts",
        "元词谱数据契约",
        "scripts/Test-YuancipuContracts.ps1",
    ));
    checks.push(run_validator(
        &root,
        "repository_integrity",
        "完整仓库一致性",
        "scripts/Test-PromptRepository.ps1",
    ));
    finish_diagnostics(checks)
}

fn finish_diagnostics(checks: Vec<DiagnosticCheck>) -> Result<DiagnosticsResult, String> {
    let overall_status = if checks.iter().all(|item| item.status == "passed") {
        "passed"
    } else {
        "needs_attention"
    };
    let generated_at_epoch_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("系统时间无效：{error}"))?
        .as_millis();
    Ok(DiagnosticsResult {
        generated_at_epoch_ms,
        overall_status: overall_status.into(),
        checks,
    })
}

fn run_environment_checks() -> Vec<DiagnosticCheck> {
    vec![
        check_webview2(),
        run_dependency_check(
            "powershell_runtime",
            "PowerShell",
            &[
                (
                    "pwsh.exe",
                    &[
                        "-NoLogo",
                        "-NoProfile",
                        "-Command",
                        "$PSVersionTable.PSVersion.ToString()",
                    ],
                ),
                (
                    "powershell.exe",
                    &[
                        "-NoLogo",
                        "-NoProfile",
                        "-Command",
                        "$PSVersionTable.PSVersion.ToString()",
                    ],
                ),
            ],
            "未找到 PowerShell 7 或 Windows PowerShell 5.1。请先启用系统自带 Windows PowerShell，或安装 PowerShell 7；仓库校验和受控写入在修复前不可用。",
        ),
        run_dependency_check(
            "git_runtime",
            "Git",
            &[("git.exe", &["--version"])],
            "未找到 Git for Windows。浏览功能仍可使用，但推荐、发布和本地历史功能在安装 Git 前不可用。",
        ),
        run_dependency_check(
            "git_lfs_runtime",
            "Git LFS",
            &[("git.exe", &["lfs", "version"])],
            "Git LFS 不可用。请安装或修复 Git LFS 后再同步图片；软件不会把缺失的 LFS 对象当作普通图片覆盖。",
        ),
    ]
}

fn check_webview2() -> DiagnosticCheck {
    let started = Instant::now();
    match tauri::webview_version() {
        Ok(version) => DiagnosticCheck {
            id: "webview2_runtime".into(),
            label: "Microsoft Edge WebView2".into(),
            status: "passed".into(),
            summary: format!("WebView2 {version}"),
            details: "当前元词谱窗口已由系统 WebView2 运行；便携包不重复捆绑固定运行时。".into(),
            duration_ms: started.elapsed().as_millis(),
        },
        Err(error) => DiagnosticCheck {
            id: "webview2_runtime".into(),
            label: "Microsoft Edge WebView2".into(),
            status: "failed".into(),
            summary: "未检测到可用的 WebView2 运行时".into(),
            details: format!(
                "请安装 Microsoft Edge WebView2 Evergreen Runtime 后重新启动元词谱。检测错误：{error}"
            ),
            duration_ms: started.elapsed().as_millis(),
        },
    }
}

fn run_dependency_check(
    id: &str,
    label: &str,
    candidates: &[(&str, &[&str])],
    missing_help: &str,
) -> DiagnosticCheck {
    let started = Instant::now();
    let mut failures = Vec::new();
    for (program, arguments) in candidates {
        let mut command = Command::new(program);
        command.args(*arguments);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        match command.output() {
            Ok(output) if output.status.success() => {
                let stdout = bounded_output(&output.stdout);
                let stderr = bounded_output(&output.stderr);
                let version = last_meaningful_line(&stdout)
                    .or_else(|| last_meaningful_line(&stderr))
                    .unwrap_or_else(|| "版本未返回".into());
                return DiagnosticCheck {
                    id: id.into(),
                    label: label.into(),
                    status: "passed".into(),
                    summary: format!("{label}：{version}"),
                    details: format!("已通过固定只读命令检测；可执行入口：{program}"),
                    duration_ms: started.elapsed().as_millis(),
                };
            }
            Ok(output) => failures.push(format!("{program} 返回 {}", output.status)),
            Err(error) => failures.push(format!("{program}：{error}")),
        }
    }
    DiagnosticCheck {
        id: id.into(),
        label: label.into(),
        status: "failed".into(),
        summary: format!("{label} 不可用"),
        details: format!("{missing_help}\n检测记录：{}", failures.join("；")),
        duration_ms: started.elapsed().as_millis(),
    }
}

fn run_validator(root: &Path, id: &str, label: &str, relative_script: &str) -> DiagnosticCheck {
    let started = Instant::now();
    let script = root.join(relative_script);
    if !script.is_file() {
        return DiagnosticCheck {
            id: id.into(),
            label: label.into(),
            status: "failed".into(),
            summary: format!("固定校验脚本不存在：{relative_script}"),
            details: String::new(),
            duration_ms: started.elapsed().as_millis(),
        };
    }
    let mut command = Command::new("powershell.exe");
    command
        .env("YUANCIPU_VALIDATOR_SCRIPT", command_compatible_path(&script))
        .env("YUANCIPU_REPOSITORY_ROOT", command_compatible_path(root))
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            "[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); & $env:YUANCIPU_VALIDATOR_SCRIPT -RepositoryRoot $env:YUANCIPU_REPOSITORY_ROOT",
        ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    match command.output() {
        Ok(output) => {
            let stdout = bounded_output(&output.stdout);
            let stderr = bounded_output(&output.stderr);
            let passed = output.status.success();
            let details = if stderr.trim().is_empty() {
                stdout.clone()
            } else {
                format!("{stdout}\n{stderr}").trim().to_string()
            };
            DiagnosticCheck {
                id: id.into(),
                label: label.into(),
                status: if passed {
                    "passed".into()
                } else {
                    "failed".into()
                },
                summary: last_meaningful_line(&details).unwrap_or_else(|| {
                    if passed {
                        "校验通过".into()
                    } else {
                        "校验失败但未返回摘要".into()
                    }
                }),
                details,
                duration_ms: started.elapsed().as_millis(),
            }
        }
        Err(error) => DiagnosticCheck {
            id: id.into(),
            label: label.into(),
            status: "failed".into(),
            summary: format!("无法启动固定校验脚本：{error}"),
            details: String::new(),
            duration_ms: started.elapsed().as_millis(),
        },
    }
}

fn bounded_output(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.chars()
        .take(50_000)
        .collect::<String>()
        .trim()
        .to_string()
}

fn last_meaningful_line(value: &str) -> Option<String> {
    value
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

fn command_compatible_path(path: &Path) -> PathBuf {
    let value = path.to_string_lossy();
    value
        .strip_prefix(r"\\?\")
        .map(PathBuf::from)
        .unwrap_or_else(|| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_repository_passes_all_read_only_diagnostics() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let result = run_repository_diagnostics_path(&root).expect("diagnostics should run");
        assert_eq!(result.overall_status, "passed", "{:#?}", result.checks);
        assert_eq!(result.checks.len(), 7);
        assert!(result.checks.iter().all(|item| item.status == "passed"));
    }

    #[test]
    fn missing_dependency_has_chinese_recovery_guidance() {
        let check = run_dependency_check(
            "missing_test_runtime",
            "测试依赖",
            &[("yuancipu-command-that-must-not-exist.exe", &["--version"])],
            "请安装测试依赖后重试。",
        );
        assert_eq!(check.status, "failed");
        assert!(check.summary.contains("不可用"));
        assert!(check.details.contains("请安装测试依赖后重试"));
    }

    #[test]
    fn output_is_bounded_and_summary_uses_the_last_line() {
        let value = format!("{}\npassed", "x".repeat(60_000));
        let bounded = bounded_output(value.as_bytes());
        assert_eq!(bounded.chars().count(), 50_000);
        assert_eq!(last_meaningful_line("one\n\ntwo"), Some("two".into()));
    }
}
