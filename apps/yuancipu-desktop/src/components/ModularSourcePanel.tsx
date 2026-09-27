import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Spinner } from "@fluentui/react-components";
import { CheckmarkCircleRegular, CodeRegular, DismissCircleRegular, DismissRegular, EditRegular, LockClosedRegular, SaveRegular, WarningRegular } from "@fluentui/react-icons";
import { BatchExportPanel } from "./BatchExportPanel";
import type { FamilyIndex, VersionIndex } from "../App";

type Props = {
  family: FamilyIndex;
  version: VersionIndex;
  repositoryPath: string | null;
  isTauri: boolean;
};

type ModuleLanguage = { language: string; byteLength: number; sha256: string };
type ModuleSummary = { name: string; startLine: number | null; endLine: number | null; sourceKind?: string; editable?: boolean; languages: ModuleLanguage[] };
type BuildSummary = {
  buildId: string;
  generatedAt: string;
  validationState: string;
  baselineState: string;
  directEditDetected: boolean;
  blockers: string[];
  warnings: string[];
};
type PackageSummary = {
  present: boolean;
  stableReference: string;
  modularState: string;
  architecture?: string;
  sourceLanguage: string;
  syncedLanguages: string[];
  modules: ModuleSummary[];
  resourceLock: { present: boolean; state: string };
  build: BuildSummary | null;
};
type ModuleBody = {
  stableReference: string;
  language: string;
  name: string;
  relativePath: string;
  byteLength: number;
  sha256: string;
  body: string;
};
type PendingChangeSet = { changeId: string; status: string; workspace: string; task: string };

export function ModularSourcePanel({ family, version, repositoryPath, isTauri }: Props) {
  const [summary, setSummary] = useState<PackageSummary | null>(null);
  const [summaryError, setSummaryError] = useState<string | null>(null);
  const [language, setLanguage] = useState<"zh-CN" | "en-US">("zh-CN");
  const [selectedName, setSelectedName] = useState<string | null>(null);
  const [moduleBody, setModuleBody] = useState<ModuleBody | null>(null);
  const [moduleStatus, setModuleStatus] = useState("选择左侧模块后按需读取正文");
  const [editorOpen, setEditorOpen] = useState(false);
  const [editedBody, setEditedBody] = useState("");
  const [changeSummary, setChangeSummary] = useState("");
  const [proposedVersion, setProposedVersion] = useState("");
  const [savingChange, setSavingChange] = useState(false);
  const [changeError, setChangeError] = useState<string | null>(null);
  const [pendingChange, setPendingChange] = useState<PendingChangeSet | null>(null);

  useEffect(() => {
    let active = true;
    setSummary(null);
    setSummaryError(null);
    setSelectedName(null);
    setModuleBody(null);
    setEditorOpen(false);
    setPendingChange(null);
    const load = async () => {
      try {
        const next = isTauri && repositoryPath
          ? await invoke<PackageSummary>("read_modular_package_summary", {
              repositoryPath,
              promptId: family.promptId,
              version: version.version,
            })
          : createPreviewSummary(family.promptId, version.version);
        if (active) setSummary(next);
      } catch (reason) {
        if (active) setSummaryError(normalizeError(reason));
      }
    };
    void load();
    return () => { active = false; };
  }, [family.promptId, isTauri, repositoryPath, version.version]);

  async function selectModule(name: string, nextLanguage = language) {
    setSelectedName(name);
    setModuleBody(null);
    setModuleStatus(`正在读取 ${name}…`);
    try {
      const next = isTauri && repositoryPath
        ? await invoke<ModuleBody>("read_modular_module", {
            repositoryPath,
            promptId: family.promptId,
            version: version.version,
            language: nextLanguage,
            moduleName: name,
          })
        : createPreviewModule(family.promptId, version.version, name, nextLanguage);
      setModuleBody(next);
      setModuleStatus("正文已按需读取 · 只读");
    } catch (reason) {
      setModuleStatus(`读取失败：${normalizeError(reason)}`);
    }
  }

  function changeLanguage(next: "zh-CN" | "en-US") {
    setLanguage(next);
    if (selectedName) void selectModule(selectedName, next);
  }

  function openPendingEditor() {
    if (!moduleBody) return;
    setEditedBody(moduleBody.body);
    setChangeSummary("");
    setProposedVersion(suggestNextPatch(version.version));
    setChangeError(null);
    setPendingChange(null);
    setEditorOpen(true);
  }

  async function savePendingChange() {
    if (!moduleBody || !changeSummary.trim() || !proposedVersion.trim()) return;
    setSavingChange(true);
    setChangeError(null);
    try {
      const next = isTauri && repositoryPath
        ? await invoke<PendingChangeSet>("create_modular_change_set", {
            repositoryPath,
            promptId: family.promptId,
            parentVersion: version.version,
            proposedVersion: proposedVersion.trim(),
            language,
            moduleName: moduleBody.name,
            summary: changeSummary.trim(),
            body: editedBody,
          })
        : { changeId: "CHANGE-PREVIEW", status: "pending", workspace: ".fr-meta-prompt/yuancipu/pending/CHANGE-PREVIEW", task: "预览模式不会写入仓库。" };
      setPendingChange(next);
      setModuleStatus(`已创建 ${next.changeId} · 未修改正式版本`);
    } catch (reason) {
      setChangeError(normalizeError(reason));
    } finally {
      setSavingChange(false);
    }
  }

  if (summaryError) return <div className="modular-empty modular-error"><DismissCircleRegular /><h3>模块索引读取失败</h3><p>{summaryError}</p></div>;
  if (!summary) return <div className="modular-loading"><Spinner label="正在读取模块清单与最近构建报告…" /></div>;
  if (!summary.present) {
    return <div className="modular-empty"><CodeRegular /><h3>该版本尚未模块化</h3><p>它仍可按普通 Prompt 或 Skill 查看。创建模块化源包后，本页才会显示模块、资源锁和构建报告。</p><code>{summary.stableReference}</code></div>;
  }

  const build = summary.build;
  const baselineExact = build?.baselineState === "exact";
  const blocked = build?.validationState === "blocked";
  const selectedModule = summary.modules.find((item) => item.name === moduleBody?.name);
  return (
    <section className="modular-source-panel" aria-label="模块与构建">
      <header className="modular-summary-head">
        <div>
          <div className="modular-eyebrow"><CodeRegular /><span>{summary.modularState === "canonical" ? "模块化维护母版" : "只读模块源包"}</span><b>{stateLabel(summary.modularState)}</b></div>
          <h3>{summary.stableReference}</h3>
          <p>源母版 {summary.sourceLanguage} · 同步语言 {summary.syncedLanguages.join("、") || "无"} · 正文仅在选择模块后加载</p>
        </div>
        <span className="readonly-badge"><LockClosedRegular />{summary.modularState === "canonical" ? "完整文件由源码生成" : "不执行构建"}</span>
      </header>

      <div className="modular-status-grid">
        <StatusCard tone="neutral" label="模块" value={`${summary.modules.length} 个 · 双语`} note="不在版本树中渲染" />
        <StatusCard tone={baselineExact ? "success" : "warning"} label="基线" value={baselineExact ? (summary.modularState === "canonical" ? "源码重建一致" : "字节完全一致") : build ? "需要检查" : "尚无报告"} note={build?.buildId ?? "未执行影子构建"} />
        <StatusCard tone={summary.resourceLock.state === "ready" ? "success" : "warning"} label="资源锁" value={resourceLockLabel(summary.resourceLock.state)} note={summary.resourceLock.present ? "已检测到文件" : "等待原始证据"} />
        <StatusCard tone={blocked ? "danger" : build ? "success" : "neutral"} label="构建状态" value={blocked ? "已阻断" : build ? "可验证" : "尚无报告"} note={build ? formatDate(build.generatedAt) : "无 generated-artifacts"} />
      </div>

      {build && (build.blockers.length > 0 || build.warnings.length > 0) && (
        <div className="modular-diagnostics">
          {build.blockers.length > 0 && <section><h4><DismissCircleRegular />阻断项 {build.blockers.length}</h4><ul>{build.blockers.map((item) => <li key={item}>{localizeDiagnostic(item)}</li>)}</ul></section>}
          {build.warnings.length > 0 && <section><h4><WarningRegular />注意事项 {build.warnings.length}</h4><ul>{build.warnings.map((item) => <li key={item}>{localizeDiagnostic(item)}</li>)}</ul></section>}
        </div>
      )}

      {summary.architecture === "batch_compiled_modular_v3" && <BatchExportPanel key={`${family.promptId}@${version.version}`} repositoryPath={repositoryPath} promptId={family.promptId} version={version.version} isTauri={isTauri} />}

      {summary.architecture === "fusion_current_v1" && <p className="modular-diagnostics">此融合版本通过“资源库 → 组合与融合”主动重新检查和构建。当前完整提示词仍可查看和复制。</p>}

      <div className="modular-browser">
        <aside>
          <div className="modular-list-head"><div><b>模块目录</b><span>按构建顺序</span></div><div className="module-language-switch" aria-label="模块语言"><Button size="small" appearance={language === "zh-CN" ? "primary" : "subtle"} onClick={() => changeLanguage("zh-CN")}>中文</Button><Button size="small" appearance={language === "en-US" ? "primary" : "subtle"} onClick={() => changeLanguage("en-US")}>英文</Button></div></div>
          <ol className="module-list">{summary.modules.map((item) => {
            const info = item.languages.find((entry) => entry.language === language);
            return <li key={item.name}><button className={selectedName === item.name ? "selected" : ""} onClick={() => void selectModule(item.name)}><span>{moduleTitle(item.name)}</span><b>{item.name}</b><small>{item.startLine && item.endLine ? `第 ${item.startLine}–${item.endLine} 行 · ` : ""}{formatBytes(info?.byteLength ?? 0)}</small></button></li>;
          })}</ol>
        </aside>
        <article className="module-reader">
          <header><div><b>{moduleBody ? moduleTitle(moduleBody.name) : "模块正文"}</b><span>{moduleBody?.stableReference ?? moduleStatus}</span></div>{moduleBody && <div className="module-reader-actions"><small>{formatBytes(moduleBody.byteLength)} · {moduleBody.sha256.slice(0, 19)}…</small><Button size="small" appearance="subtle" icon={<EditRegular />} disabled={!selectedModule?.editable} title={selectedModule?.editable ? "创建隔离的 pending 变更集" : "该模块由数据或资源渲染，请编辑对应表单"} onClick={openPendingEditor}>编辑为变更集</Button></div>}</header>
          {moduleBody ? <pre>{moduleBody.body}</pre> : <div className="module-reader-empty"><CodeRegular /><p>{moduleStatus}</p><span>模块正文不会随详情页一起载入，以减少等待和内存占用。</span></div>}
        </article>
      </div>
      {editorOpen && moduleBody && <div className="modular-edit-backdrop" role="dialog" aria-modal="true" aria-label="创建模块 pending 变更集">
        <section className="modular-edit-dialog">
          <header><div><span>不会修改 {family.promptId}@{version.version}</span><h3>编辑 {moduleTitle(moduleBody.name)}</h3><p>保存后进入隔离的 pending 工作台，由 Codex 做影响分析、双语同步和构建。</p></div><Button appearance="subtle" icon={<DismissRegular />} aria-label="关闭" onClick={() => setEditorOpen(false)} /></header>
          {pendingChange ? <div className="modular-pending-result"><CheckmarkCircleRegular /><h4>{pendingChange.changeId}</h4><p>状态：{pendingChange.status}。正式版本和 registry 均未改变。</p><code>{pendingChange.workspace}</code><textarea readOnly value={pendingChange.task} /><Button appearance="primary" onClick={() => void navigator.clipboard.writeText(pendingChange.task)}>复制 Codex 任务</Button></div> : <div className="modular-edit-fields">
            <div className="modular-edit-row"><label><span>建议目标版本</span><input value={proposedVersion} onChange={(event) => setProposedVersion(event.target.value)} /></label><label><span>编辑语言</span><input value={language} readOnly /></label></div>
            <label><span>变更目的与预期效果</span><textarea className="modular-change-summary" value={changeSummary} onChange={(event) => setChangeSummary(event.target.value)} placeholder="说明为什么改、要解决什么，以及哪些行为必须保持兼容。" /></label>
            <label><span>正式模块源码草稿</span><textarea className="modular-source-editor" value={editedBody} onChange={(event) => setEditedBody(event.target.value)} spellCheck={false} /></label>
            {language === "zh-CN" ? <p className="modular-edit-note">中文是内容母版；保存后英文会进入待同步流程。</p> : <p className="modular-edit-note warning">正在编辑英文。Codex仍会回查中文母版和同步来源哈希。</p>}
            {changeError && <p className="modular-edit-error">{changeError}</p>}
          </div>}
          <footer><span>{pendingChange ? pendingChange.workspace : "pending 保存不授予发布、推荐或 canonical 权限"}</span>{!pendingChange && <Button appearance="primary" icon={<SaveRegular />} disabled={savingChange || !changeSummary.trim() || !proposedVersion.trim()} onClick={() => void savePendingChange()}>{savingChange ? "正在保存…" : "保存 pending 变更集"}</Button>}</footer>
        </section>
      </div>}
    </section>
  );
}

function StatusCard({ tone, label, value, note }: { tone: "neutral" | "success" | "warning" | "danger"; label: string; value: string; note: string }) {
  return <article className={`modular-status-card ${tone}`}><span>{tone === "success" ? <CheckmarkCircleRegular /> : tone === "danger" ? <DismissCircleRegular /> : tone === "warning" ? <WarningRegular /> : <CodeRegular />}{label}</span><b>{value}</b><small>{note}</small></article>;
}

function stateLabel(state: string) {
  return ({ shadow: "影子模块", canonical: "维护母版", draft: "草稿模块" } as Record<string, string>)[state] ?? state;
}

function resourceLockLabel(state: string) {
  return ({ ready: "已锁定", missing: "缺失", invalid: "文件无效", not_applicable: "不适用" } as Record<string, string>)[state] ?? state;
}

function moduleTitle(name: string) {
  const key = name.slice(0, 2);
  return ({ "10": "任务与输入", "20": "优先级", "30": "商品结构与证据", "35": "批次固定事实", "38": "上身版型", "90": "最终自检", "40": "轮换与机位职责", "50": "动作选择与兼容性", "60": "动作卡", "70": "机位、相机与真实感", "80": "输出与预检" } as Record<string, string>)[key] ?? name;
}

function formatBytes(value: number) {
  return value >= 1024 ? `${(value / 1024).toFixed(1)} KB` : `${value} B`;
}

function formatDate(value: string) {
  const timestamp = Date.parse(value);
  return Number.isNaN(timestamp) ? value : new Intl.DateTimeFormat("zh-CN", { month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit" }).format(timestamp);
}

function localizeDiagnostic(value: string) {
  const [code] = value.split(":");
  const labels: Record<string, string> = {
    "SRC-PENDING-01": "41 张动作卡缺少仓库可验证的原始参考图。",
    "SRC-PENDING-02": "原始文件名、来源说明和裁剪到动作卡的映射仍缺失。",
    "RESOURCE-LOCK-01": "资源锁文件尚未创建。",
    "EOL-BASELINE-01": "为保证基线完全一致，当前有意保留混合换行格式。",
  };
  return labels[code] ? `${code}：${labels[code]}` : value;
}

function createPreviewSummary(promptId: string, version: string): PackageSummary {
  if (promptId !== "MP-ECOM-TOPS-001" || version !== "6.0.0") {
    return { present: false, stableReference: `${promptId}@${version}#source`, modularState: "legacy", sourceLanguage: "", syncedLanguages: [], modules: [], resourceLock: { present: false, state: "not_applicable" }, build: null };
  }
  const names = ["10-task-and-input.md", "20-priority.md", "30-locks.md", "40-rotation-and-shot-duties.md", "50-action-selection-and-compatibility.md", "60-action-cards.md", "70-shot-camera-and-realism.md", "80-output-and-preflight.md"];
  return {
    present: true, stableReference: `${promptId}@${version}#source`, modularState: "shadow", sourceLanguage: "zh-CN", syncedLanguages: ["en-US"],
    modules: names.map((name, index) => ({ name, startLine: index * 48 + 1, endLine: Math.min(389, (index + 1) * 48), sourceKind: ["40", "60"].includes(name.slice(0, 2)) ? "generated" : "rule", editable: !["40", "60"].includes(name.slice(0, 2)), languages: [{ language: "zh-CN", byteLength: 2100 + index * 830, sha256: "sha256:preview" }, { language: "en-US", byteLength: 2400 + index * 940, sha256: "sha256:preview" }] })),
    resourceLock: { present: false, state: "missing" },
    build: { buildId: "BUILD-20260827-001", generatedAt: "2026-08-27T21:03:14+08:00", validationState: "blocked", baselineState: "exact", directEditDetected: false, blockers: ["SRC-PENDING-01: missing sources", "SRC-PENDING-02: missing provenance", "RESOURCE-LOCK-01: missing lock"], warnings: ["EOL-BASELINE-01: mixed line endings preserved"] },
  };
}

function createPreviewModule(promptId: string, version: string, name: string, language: string): ModuleBody {
  const title = moduleTitle(name);
  const body = language === "zh-CN"
    ? `# ${title}\n\n这是只读界面预览。桌面版会在你选择模块后，从仓库读取 ${name} 的真实正文。\n\n- 模块不会显示在版本树中\n- 软件不会从本页执行构建\n- 哈希不一致时会停止读取并显示诊断`
    : `# ${title}\n\nThis is a read-only UI preview. The desktop app loads the registered module body only after selection.`;
  return { stableReference: `${promptId}@${version}#source/${language}/${name}`, language, name, relativePath: `source/modules/${language}/${name}`, byteLength: new TextEncoder().encode(body).byteLength, sha256: "sha256:preview", body };
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "未知错误";
}

function suggestNextPatch(version: string) {
  const match = /^(\d+)\.(\d+)\.(\d+)$/.exec(version);
  return match ? `${match[1]}.${match[2]}.${Number(match[3]) + 1}` : "";
}
