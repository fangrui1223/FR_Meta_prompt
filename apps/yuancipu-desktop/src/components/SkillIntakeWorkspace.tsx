import { UnifiedSelect } from "./UnifiedSelect";
import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { Button, Checkbox, Spinner } from "@fluentui/react-components";
import {
  ArrowUploadRegular,
  CheckmarkCircleRegular,
  CodeRegular,
  DocumentBulletListRegular,
  ErrorCircleRegular,
  FolderOpenRegular,
  ShieldCheckmarkRegular,
} from "@fluentui/react-icons";
import type { FamilyIndex, VersionIndex } from "../App";
import { CodexTaskDialog } from "./CodexTaskDialog";

type SkillPackageFile = { path: string; bytes: number; sha256: string; classification: "text" | "script" | "binary" };
type SkillInspection = {
  schemaVersion: number;
  checkedAt: string;
  sourceDirectory: string;
  state: "passed" | "failed";
  safetyBlockers: string[];
  errors: string[];
  warnings: string[];
  summary: { fileCount: number; totalBytes: number; scriptCount: number };
  scriptsDetectedButNotExecuted: string[];
  files: SkillPackageFile[];
  execution: { installed: boolean; invoked: boolean; scriptsExecuted: boolean };
};
type ImportResult = {
  workspaceId: string;
  workspaceRelativePath: string;
  promptId: string;
  version: string;
  parentVersion: string;
  staticValidationState: string;
  fileCount: number;
  scriptCount: number;
  warnings: string[];
  registryChanged: boolean;
  installed: boolean;
  invoked: boolean;
  scriptsExecuted: boolean;
};

type Props = {
  families: FamilyIndex[];
  repositoryPath: string | null;
  isTauri: boolean;
  initialFamilyId: string | null;
};

export function SkillIntakeWorkspace({ families, repositoryPath, isTauri, initialFamilyId }: Props) {
  const initialFamily = families.find((item) => item.promptId === initialFamilyId) ?? families[0];
  const [familyId, setFamilyId] = useState(initialFamily?.promptId ?? "");
  const family = families.find((item) => item.promptId === familyId) ?? families[0];
  const [parentVersionId, setParentVersionId] = useState(pickParent(family));
  const parentVersion = family?.versions.find((item) => item.version === parentVersionId) ?? family?.versions[family.versions.length - 1] ?? null;
  const [targetVersion, setTargetVersion] = useState(suggestVersion(parentVersion));
  const [sourceDirectory, setSourceDirectory] = useState("");
  const [inspection, setInspection] = useState<SkillInspection | null>(null);
  const [status, setStatus] = useState("尚未读取 Skill 文件夹；可以先生成 Codex 升级任务。");
  const [busy, setBusy] = useState<"inspect" | "import" | null>(null);
  const [confirmedStaticOnly, setConfirmedStaticOnly] = useState(false);
  const [importResult, setImportResult] = useState<ImportResult | null>(null);
  const [showCodexTask, setShowCodexTask] = useState(false);
  const [hovering, setHovering] = useState(false);
  const dropZoneRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!family) return;
    if (!family.versions.some((item) => item.version === parentVersionId)) {
      setParentVersionId(pickParent(family));
    }
  }, [family, parentVersionId]);

  useEffect(() => {
    setTargetVersion(suggestVersion(parentVersion));
    setImportResult(null);
  }, [parentVersion?.version, parentVersion?.contentType]);

  useEffect(() => {
    if (!isTauri || !repositoryPath) return;
    let active = true;
    let dispose: (() => void) | undefined;
    getCurrentWebview().onDragDropEvent((event) => {
      if (!active) return;
      if (event.payload.type === "leave") { setHovering(false); return; }
      const inside = pointInside(event.payload.position.x, event.payload.position.y, dropZoneRef.current);
      setHovering(inside);
      if (event.payload.type === "drop") {
        setHovering(false);
        if (!inside) return;
        if (event.payload.paths.length !== 1) {
          setStatus("一次请选择一个 Skill 根文件夹；多个来源不会自动合并。");
          return;
        }
        void inspectDirectory(event.payload.paths[0]);
      }
    }).then((unlisten) => { if (active) dispose = unlisten; else unlisten(); })
      .catch((error) => setStatus(`无法监听 Skill 文件夹拖放：${normalizeError(error)}`));
    return () => { active = false; dispose?.(); };
  }, [isTauri, repositoryPath]);

  const targetValid = /^\d+\.\d+\.\d+$/.test(targetVersion);
  const safetyBlocked = Boolean(inspection?.safetyBlockers.length);
  const sourceSummary = useMemo(() => inspection ? [
    `${inspection.summary.fileCount} 个文件`,
    formatBytes(inspection.summary.totalBytes),
    `${inspection.summary.scriptCount} 个脚本（未执行）`,
  ].join(" · ") : "", [inspection]);

  async function chooseDirectory() {
    if (!isTauri) {
      const preview = previewInspection();
      setSourceDirectory("C:\\示例\\my-skill");
      setInspection(preview);
      setStatus("已载入安全示例；浏览器预览不会读取磁盘或创建工作台。");
      return;
    }
    const selected = await open({ directory: true, multiple: false, title: "选择包含 SKILL.md 的 Skill 根文件夹" });
    if (typeof selected === "string") await inspectDirectory(selected);
  }

  async function inspectDirectory(path: string) {
    if (!repositoryPath) return;
    setBusy("inspect");
    setInspection(null);
    setImportResult(null);
    setSourceDirectory(path);
    setStatus("正在进行只读静态检查；不会安装、调用或执行 Skill…");
    try {
      const result = await invoke<SkillInspection>("inspect_skill_package", { repositoryPath, sourceDirectory: path });
      setInspection(result);
      setStatus(result.safetyBlockers.length
        ? `发现 ${result.safetyBlockers.length} 项安全阻断，不能导入。`
        : result.errors.length
          ? `发现 ${result.errors.length} 项结构错误；可保存为未登记工作台交给 Codex 修复，但禁止发布。`
          : "静态检查完成；来源仍在原位，任何脚本均未执行。");
    } catch (error) {
      setStatus(`静态检查失败：${normalizeError(error)}`);
    } finally {
      setBusy(null);
    }
  }

  async function importWorkspace() {
    if (!family || !parentVersion || !inspection || !repositoryPath || !targetValid || safetyBlocked || !confirmedStaticOnly) return;
    setBusy("import");
    setStatus("正在复制到未登记、不可执行的本机工作台…");
    try {
      const request = { sourceDirectory, promptId: family.promptId, version: targetVersion, parentVersion: parentVersion.version };
      const result = isTauri
        ? await invoke<ImportResult>("import_skill_workspace", { repositoryPath, request })
        : previewImport(request, inspection);
      setImportResult(result);
      setStatus("未登记 Skill 工作台已创建；registry.json 未修改，尚未发布。");
    } catch (error) {
      setStatus(`工作台导入失败：${normalizeError(error)}`);
    } finally {
      setBusy(null);
    }
  }

  const parentReference = parentVersion && family
    ? `${family.promptId}@${parentVersion.version}#${parentVersion.contentType === "skill" ? "skill" : "zh-CN"}`
    : "未选择父版本";
  const taskRequirements = [
    parentVersion?.contentType === "skill" ? "在现有 Skill 基础上继续迭代，保持英文母版和中文审阅同步。" : "把父 Prompt 的稳定工作流封装为可复用 Skill。",
    inspection ? `已检查 Skill 文件夹：${sourceSummary}；静态状态 ${inspection.state}。` : "当前没有导入现成文件夹，请从父版本创建完整 Skill 工作台。",
    inspection?.errors.length ? `需修复的结构问题：${inspection.errors.join("；")}` : "",
    inspection?.warnings.length ? `静态警告：${inspection.warnings.join("；")}` : "",
  ].filter(Boolean).join("\n");

  return <div className="skill-intake">
    <header className="skill-intake-context">
      <div><span>Skill 静态管理</span><h2>文件夹收件与升级工作台</h2><p>确认家族、父版本和建议版本；只管理文件，不安装、不调用、不执行。</p></div>
      <div className="skill-lineage-fields">
        <label><span>Prompt 家族</span><UnifiedSelect value={family?.promptId ?? ""} onChange={(event) => setFamilyId(event.target.value)}>{families.map((item) => <option key={item.promptId} value={item.promptId}>{item.displayName || item.titleZhCn} · {item.promptId}</option>)}</UnifiedSelect></label>
        <label><span>确认父版本</span><UnifiedSelect value={parentVersion?.version ?? ""} onChange={(event) => setParentVersionId(event.target.value)}>{family?.versions.slice().reverse().map((item) => <option key={item.version} value={item.version}>{item.version} · {item.contentType === "skill" ? "Skill" : "Prompt"}</option>)}</UnifiedSelect></label>
        <label><span>建议新版本（可改）</span><input value={targetVersion} onChange={(event) => { setTargetVersion(event.target.value); setImportResult(null); }} aria-invalid={!targetValid} /></label>
      </div>
      <div className="skill-lineage-reference"><small>演进关系</small><strong>{parentReference}</strong><span>→ {family?.promptId}@{targetVersion || "待填写"}#skill</span></div>
    </header>

    <section ref={(node) => { dropZoneRef.current = node; }} className={`skill-drop-zone${hovering ? " hovering" : ""}`}>
      <FolderOpenRegular />
      <div><h3>{inspection ? "已完成静态检查" : "拖入完整 Skill 根文件夹"}</h3><p>{inspection ? sourceDirectory : "根目录应包含英文 SKILL.md；references、scripts、assets、agents 均为可选。"}</p></div>
      <Button appearance="primary" icon={<ArrowUploadRegular />} disabled={Boolean(busy)} onClick={chooseDirectory}>{isTauri ? "选择 Skill 文件夹" : "载入安全示例"}</Button>
    </section>

    {busy === "inspect" && <div className="skill-intake-loading"><Spinner size="small" label="只读检查文件清单、大小、哈希和基础结构" /></div>}
    {inspection && <section className="skill-inspection">
      <header>
        <div className={safetyBlocked ? "failed" : inspection.errors.length ? "warning" : "passed"}>{safetyBlocked ? <ErrorCircleRegular /> : <CheckmarkCircleRegular />}</div>
        <div><p>静态检查报告</p><h3>{safetyBlocked ? "安全阻断" : inspection.errors.length ? "可保存为待修草稿" : "结构检查通过"}</h3><span>{sourceSummary}</span></div>
        <strong>三项执行状态均为 FALSE</strong>
      </header>
      <div className="skill-policy-row"><span>installed: false</span><span>invoked: false</span><span>scripts_executed: false</span></div>
      {inspection.safetyBlockers.length > 0 && <Message title="安全阻断" intent="error" items={inspection.safetyBlockers} />}
      {inspection.errors.length > 0 && <Message title="结构错误" intent="warning" items={inspection.errors} />}
      {inspection.warnings.length > 0 && <Message title="静态警告" intent="warning" items={inspection.warnings} />}
      <div className="skill-file-list">
        {inspection.files.slice(0, 10).map((file) => <div key={file.path}><span>{file.classification === "script" ? <CodeRegular /> : <DocumentBulletListRegular />}</span><b>{file.path}</b><small>{file.classification === "script" ? "脚本 · 仅保存，不执行" : `${file.classification} · ${formatBytes(file.bytes)}`}</small></div>)}
        {inspection.files.length > 10 && <p>另有 {inspection.files.length - 10} 个文件，完整清单保存在静态报告中。</p>}
      </div>
    </section>}

    <section className="skill-intake-actions">
      <div><ShieldCheckmarkRegular /><span><b>导入目标是未登记工作台</b><small>不会创建正式版本，不改 registry.json，不发布，也不设为推荐版本。</small></span></div>
      <Checkbox checked={confirmedStaticOnly} onChange={(_, data) => setConfirmedStaticOnly(data.checked === true)} label="我确认只做静态管理，不安装、调用或执行 Skill" />
      <div className="skill-action-buttons">
        <Button appearance="secondary" onClick={() => setShowCodexTask(true)} disabled={!family || !parentVersion || !targetValid}>生成 Codex 升级任务</Button>
        <Button appearance="primary" disabled={!inspection || safetyBlocked || !confirmedStaticOnly || !targetValid || Boolean(busy) || Boolean(importResult)} onClick={importWorkspace}>{busy === "import" ? "正在创建工作台" : "创建未登记工作台"}</Button>
      </div>
    </section>

    <p className={status.includes("失败") || status.includes("阻断") ? "skill-intake-status error" : "skill-intake-status"}>{status}</p>

    {importResult && <section className="skill-import-result">
      <CheckmarkCircleRegular /><div><p>已安全收件</p><h3>{importResult.workspaceId}</h3><code>{importResult.workspaceRelativePath}</code></div>
      <div><span>{importResult.fileCount} 文件</span><span>{importResult.scriptCount} 脚本未执行</span><span>registry 未修改</span></div>
    </section>}

    {showCodexTask && family && parentVersion && <CodexTaskDialog
      family={family}
      version={parentVersion}
      runId={null}
      repositoryPath={repositoryPath}
      isTauri={isTauri}
      initialTaskType="upgrade_to_skill"
      initialChangeScope={parentVersion.contentType === "skill" ? "minor" : "major"}
      initialRequirements={taskRequirements}
      onClose={() => setShowCodexTask(false)}
    />}
  </div>;
}

function Message({ title, intent, items }: { title: string; intent: "error" | "warning"; items: string[] }) {
  return <div className={`skill-report-message ${intent}`}><b>{title}</b><ul>{items.map((item) => <li key={item}>{item}</li>)}</ul></div>;
}

function pointInside(x: number, y: number, element: HTMLElement | null) {
  if (!element) return false;
  for (const scale of [window.devicePixelRatio || 1, 1]) {
    const rect = element.getBoundingClientRect();
    const point = { x: x / scale, y: y / scale };
    if (point.x >= rect.left && point.x <= rect.right && point.y >= rect.top && point.y <= rect.bottom) return true;
  }
  return false;
}

function pickParent(family: FamilyIndex | undefined) {
  if (!family) return "";
  return family.latestDraft ?? family.recommendedVersion ?? family.versions[family.versions.length - 1]?.version ?? "";
}

function suggestVersion(version: VersionIndex | null | undefined) {
  if (!version) return "";
  const [major, minor] = version.version.split(".").map(Number);
  return version.contentType === "skill" ? `${major}.${minor + 1}.0` : `${major + 1}.0.0`;
}

function previewInspection(): SkillInspection {
  return {
    schemaVersion: 1,
    checkedAt: new Date().toISOString(),
    sourceDirectory: "C:\\示例\\my-skill",
    state: "passed",
    safetyBlockers: [],
    errors: [],
    warnings: ["缺少中文审阅文件 references/skill-review.zh-CN.md；可以保留草稿，但禁止发布。", "检测到 2 个脚本文件；元词谱只保存和显示，永不执行。"],
    summary: { fileCount: 5, totalBytes: 24_236, scriptCount: 2 },
    scriptsDetectedButNotExecuted: ["scripts/prepare.ps1", "scripts/check.py"],
    files: [
      { path: "SKILL.md", bytes: 2152, sha256: "preview", classification: "text" },
      { path: "references/workflow.md", bytes: 4562, sha256: "preview", classification: "text" },
      { path: "agents/openai.yaml", bytes: 270, sha256: "preview", classification: "text" },
      { path: "scripts/prepare.ps1", bytes: 12591, sha256: "preview", classification: "script" },
      { path: "scripts/check.py", bytes: 4661, sha256: "preview", classification: "script" },
    ],
    execution: { installed: false, invoked: false, scriptsExecuted: false },
  };
}

function previewImport(request: { promptId: string; version: string; parentVersion: string }, inspection: SkillInspection): ImportResult {
  return {
    workspaceId: `SKILL-IMPORT-${request.promptId}@${request.version}`,
    workspaceRelativePath: `.fr-meta-prompt/yuancipu/workspaces/skill-imports/${request.promptId}@${request.version}`,
    promptId: request.promptId,
    version: request.version,
    parentVersion: request.parentVersion,
    staticValidationState: inspection.state,
    fileCount: inspection.summary.fileCount,
    scriptCount: inspection.summary.scriptCount,
    warnings: inspection.warnings,
    registryChanged: false,
    installed: false,
    invoked: false,
    scriptsExecuted: false,
  };
}

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "未知错误";
}
