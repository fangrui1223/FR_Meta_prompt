import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Spinner } from "@fluentui/react-components";
import {
  ArrowSyncRegular,
  CheckmarkCircleRegular,
  ErrorCircleRegular,
  WrenchRegular,
} from "@fluentui/react-icons";
import type { FamilyIndex, VersionIndex } from "../App";
import { CodexTaskDialog } from "./CodexTaskDialog";

type DiagnosticStatus = "passed" | "failed";

type DiagnosticCheck = {
  id: string;
  label: string;
  status: DiagnosticStatus;
  summary: string;
  details: string;
  durationMs: number;
};

type DiagnosticsResult = {
  generatedAtEpochMs: number;
  overallStatus: "passed" | "needs_attention";
  checks: DiagnosticCheck[];
};

type Props = {
  repositoryPath: string | null;
  isTauri: boolean;
  family: FamilyIndex | null;
  version: VersionIndex | null;
};

export function DiagnosticsWorkspace({ repositoryPath, isTauri, family, version }: Props) {
  const [result, setResult] = useState<DiagnosticsResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [commandError, setCommandError] = useState<string | null>(null);
  const [showRepairTask, setShowRepairTask] = useState(false);

  async function runDiagnostics() {
    if (isTauri && !repositoryPath) return;
    setBusy(true);
    setCommandError(null);
    try {
      const next = isTauri && repositoryPath
        ? await invoke<DiagnosticsResult>("run_repository_diagnostics", { repositoryPath })
        : previewDiagnostics(new URLSearchParams(window.location.search).has("diagnostics-failure"));
      setResult(next);
    } catch (reason) {
      setResult(null);
      setCommandError(normalizeError(reason));
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => { void runDiagnostics(); }, [isTauri, repositoryPath]);

  const failedChecks = useMemo(() => result?.checks.filter((check) => check.status === "failed") ?? [], [result]);
  const repairContext = [
    "元词谱只读仓库诊断发现以下问题。请先复现并定位根因，不要根据摘要猜测修复：",
    commandError ? `\n[诊断命令未完成]\n${commandError}` : "",
    ...failedChecks.map((check) => `\n[${check.label}]\n摘要：${check.summary}\n原始输出：\n${check.details || "（无输出）"}`),
  ].filter(Boolean).join("\n");
  const canBuildRepairTask = Boolean((commandError || failedChecks.length) && family && version);

  return <section className="diagnostics-workspace" aria-label="仓库诊断工作区">
    <header className={`diagnostics-summary ${result?.overallStatus === "passed" ? "passed" : commandError || result ? "failed" : "pending"}`}>
      <div className="diagnostics-summary-icon" aria-hidden="true">
        {busy ? <Spinner size="small" /> : result?.overallStatus === "passed" ? <CheckmarkCircleRegular /> : commandError || result ? <ErrorCircleRegular /> : <ArrowSyncRegular />}
      </div>
      <div>
        <p>固定检查 · 只读执行</p>
        <h2>{busy ? "正在运行完整诊断" : result?.overallStatus === "passed" ? "仓库状态正常" : commandError || result ? "发现需要处理的问题" : "等待诊断"}</h2>
        <span>{busy ? "依次核对 WebView2、PowerShell、Git、Git LFS、仓库身份和两套固定校验。" : result ? `${result.checks.filter((check) => check.status === "passed").length} / ${result.checks.length} 项通过 · ${formatTime(result.generatedAtEpochMs)}` : commandError ?? "尚无诊断结果"}</span>
      </div>
      <Button appearance="primary" icon={<ArrowSyncRegular />} disabled={busy} onClick={runDiagnostics}>
        {busy ? "诊断中" : "重新运行完整诊断"}
      </Button>
    </header>

    <div className="diagnostics-safety">
      <b>安全边界</b><span>只运行 7 项固定检查</span><span>不修改文件</span><span>不执行 Git 写入</span><span>不自动猜测修复</span>
    </div>

    {commandError && <article className="diagnostic-check failed">
      <div className="diagnostic-check-icon"><ErrorCircleRegular /></div>
      <div><p>诊断命令</p><h3>完整诊断未能执行</h3><span>{commandError}</span></div>
    </article>}

    <div className="diagnostic-checks">
      {result?.checks.map((check, index) => <article key={check.id} className={`diagnostic-check ${check.status}`}>
        <div className="diagnostic-check-icon" aria-hidden="true">{check.status === "passed" ? <CheckmarkCircleRegular /> : <ErrorCircleRegular />}</div>
        <div className="diagnostic-check-main">
          <p>检查 {String(index + 1).padStart(2, "0")} · {check.durationMs} ms</p>
          <h3>{check.label}</h3>
          <span>{check.summary}</span>
          {check.details && <details><summary>查看原始输出</summary><pre>{check.details}</pre></details>}
        </div>
        <strong>{check.status === "passed" ? "通过" : "需处理"}</strong>
      </article>)}
      {!result && !commandError && <div className="diagnostics-loading"><Spinner size="medium" label="正在准备只读诊断" /></div>}
    </div>

    <footer className="diagnostics-repair">
      <div><WrenchRegular /><span><b>需要修复时</b><small>软件只整理诊断证据并生成任务文字；由你复制后手动交给 Codex。</small></span></div>
      <Button appearance="secondary" icon={<WrenchRegular />} disabled={!canBuildRepairTask} onClick={() => setShowRepairTask(true)}>生成 Codex 修复任务</Button>
    </footer>

    {showRepairTask && family && version && <CodexTaskDialog
      family={family}
      version={version}
      runId={null}
      repositoryPath={repositoryPath}
      isTauri={isTauri}
      initialTaskType="repair_repository"
      initialRequirements={repairContext}
      onClose={() => setShowRepairTask(false)}
    />}
  </section>;
}

function previewDiagnostics(forceFailure: boolean): DiagnosticsResult {
  const checks: DiagnosticCheck[] = [
    { id: "webview2_runtime", label: "Microsoft Edge WebView2", status: "passed", summary: "WebView2 151.0.4129.107", details: "当前元词谱窗口已由系统 WebView2 运行。", durationMs: 1 },
    { id: "powershell_runtime", label: "PowerShell", status: "passed", summary: "PowerShell：7.6.4", details: "已通过固定只读命令检测。", durationMs: 18 },
    { id: "git_runtime", label: "Git", status: "passed", summary: "Git：git version 2.52.0.windows.1", details: "已通过固定只读命令检测。", durationMs: 15 },
    { id: "git_lfs_runtime", label: "Git LFS", status: "passed", summary: "Git LFS：git-lfs/3.7.1", details: "已通过固定只读命令检测。", durationMs: 22 },
    { id: "repository_identity", label: "仓库身份与入口", status: "passed", summary: "fr-meta-prompt · Schema 1 · 1 家族 / 5 Case / 7 Run", details: "registry.json、AGENTS.md 与固定校验脚本均存在。", durationMs: 8 },
    { id: "yuancipu_contracts", label: "元词谱数据契约", status: "passed", summary: "Yuancipu contract validation passed: 502 checks.", details: "Checks: 502\nWarnings: 0\nErrors: 0\nYuancipu contract validation passed.", durationMs: 216 },
    { id: "repository_integrity", label: "完整仓库一致性", status: forceFailure ? "failed" : "passed", summary: forceFailure ? "registry.json 中有 1 个路径无法定位。" : "Repository validation passed.", details: forceFailure ? "Errors: 1\nregistry.json: missing path prompts/example/manifest.json" : "Checks: 506\nWarnings: 0\nErrors: 0\nRepository validation passed.", durationMs: 734 },
  ];
  return { generatedAtEpochMs: Date.now(), overallStatus: forceFailure ? "needs_attention" : "passed", checks };
}

function formatTime(epochMs: number) {
  return new Date(epochMs).toLocaleTimeString("zh-CN", { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "未知诊断错误";
}
