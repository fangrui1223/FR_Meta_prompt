import { UnifiedSelect } from "./UnifiedSelect";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { Button, Checkbox, Spinner } from "@fluentui/react-components";
import { CopyRegular, DismissRegular } from "@fluentui/react-icons";
import type { FamilyIndex, VersionIndex } from "../App";

export type TaskType = "evaluate_run" | "create_next_version" | "upgrade_to_skill" | "repair_repository";
type Result = {
  taskType: TaskType;
  title: string;
  body: string;
  stableReferences: string[];
  suggestedVersion: string | null;
  warnings: string[];
};
type VersionComparisonOption = { comparisonId: string; status: string; createdAt: string; runIds: string[]; preferredRun: string | null; riskState: string };

type Props = {
  family: FamilyIndex;
  version: VersionIndex;
  runId: string | null;
  repositoryPath: string | null;
  isTauri: boolean;
  initialTaskType?: TaskType;
  initialRequirements?: string;
  initialChangeScope?: string;
  onClose: () => void;
};

export function CodexTaskDialog({ family, version, runId, repositoryPath, isTauri, initialTaskType, initialRequirements = "", initialChangeScope, onClose }: Props) {
  const [taskType, setTaskType] = useState<TaskType>(initialTaskType ?? (runId ? "evaluate_run" : "create_next_version"));
  const [changeScope, setChangeScope] = useState(initialChangeScope ?? (initialTaskType === "upgrade_to_skill" ? "major" : "minor"));
  const [requirements, setRequirements] = useState(initialRequirements);
  const [result, setResult] = useState<Result | null>(null);
  const [versionConfirmed, setVersionConfirmed] = useState(false);
  const [comparisonOptions, setComparisonOptions] = useState<VersionComparisonOption[]>([]);
  const [comparisonId, setComparisonId] = useState("");
  const [comparisonState, setComparisonState] = useState<"idle" | "loading" | "ready" | "error">("idle");
  const [status, setStatus] = useState("任务只在界面生成，必须由你复制后手动提交给 Codex。");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => { if (event.key === "Escape") onClose(); };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  useEffect(() => {
    if (taskType !== "create_next_version" || !repositoryPath && isTauri) {
      setComparisonOptions([]);
      setComparisonId("");
      return;
    }
    let active = true;
    setComparisonState("loading");
    const load = isTauri && repositoryPath
      ? invoke<VersionComparisonOption[]>("list_version_comparisons", { repositoryPath, promptId: family.promptId, version: version.version })
      : Promise.resolve(previewComparisons(version));
    load.then((items) => {
      if (!active) return;
      setComparisonOptions(items);
      setComparisonId((current) => items.some((item) => item.comparisonId === current) ? current : "");
      setComparisonState("ready");
    }).catch(() => {
      if (!active) return;
      setComparisonOptions([]);
      setComparisonId("");
      setComparisonState("error");
    });
    return () => { active = false; };
  }, [family.promptId, isTauri, repositoryPath, taskType, version]);

  async function generate() {
    if (isTauri && !repositoryPath) return;
    setBusy(true);
    setStatus("正在重新核对注册对象并编译任务上下文…");
    try {
      const request = { taskType, promptId: family.promptId, version: version.version, runId, changeScope, requirements, targetVersion: isVersionTask ? suggestedVersion : null, comparisonId: taskType === "create_next_version" && comparisonId ? comparisonId : null, versionConfirmed: isVersionTask ? versionConfirmed : false };
      const next = isTauri && repositoryPath
        ? await invoke<Result>("build_codex_task", { repositoryPath, request })
        : previewTask(request, family, version);
      setResult(next);
      setStatus("任务已生成，但尚未发送。请检查后复制到 Codex。");
    } catch (reason) {
      setResult(null);
      setStatus(`生成失败：${normalizeError(reason)}`);
    } finally {
      setBusy(false);
    }
  }

  async function copyTask() {
    if (!result) return;
    try {
      if (isTauri) await writeText(result.body); else await navigator.clipboard.writeText(result.body);
      setStatus("已复制任务正文；软件没有自动发送或执行。");
    } catch (reason) {
      setStatus(`复制失败：${normalizeError(reason)}`);
    }
  }

  const needsRequirements = taskType !== "evaluate_run";
  const isVersionTask = taskType === "create_next_version" || taskType === "upgrade_to_skill";
  const suggestedVersion = bump(version.version, changeScope);
  const canGenerate = !busy && (taskType !== "evaluate_run" || Boolean(runId)) && (!needsRequirements || Boolean(requirements.trim())) && (!isVersionTask || versionConfirmed);
  return <div className="codex-task-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
    <section className="codex-task-dialog" role="dialog" aria-modal="true" aria-label="生成 Codex 任务">
      <header>
        <div><p>只生成 · 只复制 · 不自动提交</p><h2>生成 Codex 任务</h2><span>{family.promptId}@{version.version}{runId ? ` · ${runId}` : ""}</span></div>
        <Button appearance="subtle" icon={<DismissRegular />} aria-label="关闭 Codex 任务" onClick={onClose} />
      </header>
      <div className="codex-task-body">
        <section className="task-controls">
          <fieldset>
            <legend>任务类型</legend>
            <div className="task-type-options">
              <Button appearance={taskType === "evaluate_run" ? "primary" : "subtle"} disabled={!runId} onClick={() => { setTaskType("evaluate_run"); setResult(null); }}>评估当前 Run</Button>
              <Button appearance={taskType === "create_next_version" ? "primary" : "subtle"} onClick={() => { setTaskType("create_next_version"); setVersionConfirmed(false); setResult(null); }}>创建下一版</Button>
              <Button appearance={taskType === "upgrade_to_skill" ? "primary" : "subtle"} onClick={() => { setTaskType("upgrade_to_skill"); setChangeScope(version.contentType === "skill" ? "minor" : "major"); setVersionConfirmed(false); setResult(null); }}>升级为 Skill</Button>
              <Button appearance={taskType === "repair_repository" ? "primary" : "subtle"} onClick={() => { setTaskType("repair_repository"); setResult(null); }}>诊断修复</Button>
            </div>
          </fieldset>
          {isVersionTask && <section className="semantic-version-suggestion" aria-label="语义化版本号建议">
            <div className="semantic-version-heading"><div><span>父版本</span><code>{version.version}</code></div><i>→</i><div><span>软件建议</span><strong>{suggestedVersion}</strong></div></div>
            <label><span>改动范围</span><UnifiedSelect aria-label="下一版改动范围" value={changeScope} onChange={(event) => { setChangeScope(event.target.value); setVersionConfirmed(false); setResult(null); }}><option value="patch">补丁修正 · {bump(version.version, "patch")}</option><option value="minor">功能升级 · {bump(version.version, "minor")}</option><option value="major">重大升级 · {bump(version.version, "major")}</option></UnifiedSelect></label>
            <div className="semantic-version-rationale">
              <strong>{scopeTitle(changeScope)}</strong>
              <p>{scopeRationale(changeScope, taskType, version.contentType)}</p>
              <small>这只是依据改动范围计算的建议；软件不会仅凭文字猜测实际兼容性，也不会创建目录。</small>
            </div>
            <Checkbox checked={versionConfirmed} onChange={(_, data) => setVersionConfirmed(data.checked === true)} label={`我确认以 ${version.version} 为父版本，并采用 ${suggestedVersion} 作为目标版本。`} />
          </section>}
          {taskType === "create_next_version" && <label className="task-comparison-select"><span>关联 Comparison（可选）</span><UnifiedSelect aria-label="创建下一版关联 Comparison" value={comparisonId} disabled={comparisonState === "loading"} onChange={(event) => { setComparisonId(event.target.value); setResult(null); }}><option value="">{comparisonState === "loading" ? "正在读取…" : comparisonState === "error" ? "读取失败；可不关联继续" : comparisonOptions.length ? "不关联 Comparison" : "当前父版本暂无正式 Comparison"}</option>{comparisonOptions.map((item) => <option key={item.comparisonId} value={item.comparisonId}>{item.comparisonId} · {item.riskState === "controlled" ? "受控" : "风险已确认"} · {item.createdAt.slice(0, 10)}</option>)}</UnifiedSelect><small>{comparisonId ? "任务会固定引用该 Comparison；Codex 仍需核对逐机位证据和总体备注。" : "不选择时仅使用父版本与手写改进要求。"}</small></label>}
          <label className="task-requirements">
            <span>{taskType === "evaluate_run" ? "补充关注点（可空）" : taskType === "create_next_version" ? "下一版改进要求" : taskType === "upgrade_to_skill" ? "Skill 目标能力与改进要求" : "软件诊断与复现信息"}</span>
            <small>{requirements.length}/10000</small>
            <textarea
              aria-label="Codex 任务补充要求"
              value={requirements}
              placeholder={taskType === "evaluate_run" ? "例如：重点检查侧面身份漂移和灯光一致性" : taskType === "create_next_version" ? "写清要解决的问题、预期行为和不能退化的能力" : taskType === "upgrade_to_skill" ? "写清要封装的流程、触发边界、输入输出和不能执行的动作" : "粘贴诊断错误、受影响对象、复现步骤和预期结果"}
              onChange={(event) => { setRequirements(event.target.value); setResult(null); }}
            />
          </label>
          <div className="task-safety"><b>安全边界</b><span>不发送到 Codex</span><span>不创建版本</span><span>不执行 Git</span><span>不修改仓库</span></div>
          <Button appearance="primary" disabled={!canGenerate || requirements.length > 10_000} onClick={generate}>{busy ? <><Spinner size="tiny" /> 正在生成</> : isVersionTask && !versionConfirmed ? "先确认目标版本" : "生成任务文字"}</Button>
        </section>
        <section className="task-output">
          {result ? <>
            <div className="task-output-head"><div><span>{label(result.taskType)}</span><h3>{result.title}</h3></div>{result.suggestedVersion && <b>建议 {result.suggestedVersion}</b>}</div>
            <textarea aria-label="Codex 任务正文" readOnly value={result.body} />
            <div className="task-reference-list">{result.stableReferences.map((reference) => <code key={reference}>{reference}</code>)}</div>
            {result.warnings.map((warning) => <p key={warning}>{warning}</p>)}
            <Button appearance="primary" icon={<CopyRegular />} onClick={copyTask}>复制任务正文</Button>
          </> : <div className="task-output-empty"><b>尚未生成任务</b><span>选择类型并补齐必要信息后，软件会重新核对稳定引用。</span></div>}
        </section>
      </div>
      <footer><span className={status.startsWith("生成失败") || status.startsWith("复制失败") ? "error" : ""}>{status}</span><Button appearance="subtle" onClick={onClose}>关闭</Button></footer>
    </section>
  </div>;
}

function previewTask(request: { taskType: TaskType; promptId: string; version: string; runId: string | null; changeScope: string; requirements: string; targetVersion?: string | null; comparisonId?: string | null; versionConfirmed?: boolean }, family: FamilyIndex, version: VersionIndex): Result {
  const next = request.targetVersion ?? bump(request.version, request.changeScope);
  const reference = `${request.promptId}@${request.version}#${version.contentType === "skill" ? "skill" : "zh-CN"}`;
  const effectiveRun = request.taskType === "evaluate_run" ? request.runId : null;
  const title = request.taskType === "evaluate_run" ? `评估 ${request.runId}` : request.taskType === "create_next_version" ? `从 ${request.version} 创建 ${next}` : request.taskType === "upgrade_to_skill" ? `从 ${request.version} 准备 Skill ${next}` : "诊断并修复仓库问题";
  const guard = request.taskType === "evaluate_run"
    ? "AI 结论不得覆盖 human-score.json 中的人工初评或最终结论。"
    : request.taskType === "create_next_version"
      ? "新版本只保持草稿，不自动发布、不自动设为推荐版本。"
      : request.taskType === "upgrade_to_skill"
        ? "只创建未登记 Skill 工作台；不得安装、调用或执行 Skill，不直接更新 registry.json。"
      : "先复现并定位根因，不根据不完整信息猜测修复，不删除任何事实对象。";
  const body = `请在当前 FR_Meta_prompt 仓库中执行“${title}”。\n\n- 父版本：${reference}\n- 已确认目标版本：${next}\n${effectiveRun ? `- Run：${effectiveRun}\n` : ""}${request.comparisonId ? `- 关联 Comparison：${request.comparisonId}\n` : ""}- 家族：${family.displayName || family.titleZhCn}\n\n补充要求：\n${request.requirements.trim() || "无；请按项目规则完整评估。"}\n\n请先读取 AGENTS.md，保持已发布版本不可变。\n${guard}\n运行项目校验并报告完整稳定引用。软件只生成了这段任务文字，没有预建版本或自动发送。`;
  return { taskType: request.taskType, title, body, stableReferences: [reference, ...(effectiveRun ? [effectiveRun] : []), ...(request.comparisonId ? [request.comparisonId] : [])], suggestedVersion: request.taskType === "create_next_version" || request.taskType === "upgrade_to_skill" ? next : null, warnings: ["浏览器界面预览；桌面版会从真实仓库重新核对完整上下文。"] };
}

function previewComparisons(version: VersionIndex): VersionComparisonOption[] {
  if (!version.runs.length) return [];
  return [{ comparisonId: "CMP-20260828-001", status: "completed", createdAt: "2026-08-28T08:00:00Z", runIds: [version.runs[0].runId, "RUN-20260824-001"], preferredRun: version.runs[0].runId, riskState: "risk_acknowledged" }];
}

function bump(version: string, scope: string) {
  const [major, minor, patch] = version.split(".").map(Number);
  return scope === "patch" ? `${major}.${minor}.${patch + 1}` : scope === "major" ? `${major + 1}.0.0` : `${major}.${minor + 1}.0`;
}

function scopeTitle(scope: string) {
  return scope === "patch" ? "建议补丁版本" : scope === "major" ? "建议主版本" : "建议次版本";
}

function scopeRationale(scope: string, taskType: TaskType, contentType: string) {
  if (taskType === "upgrade_to_skill" && contentType !== "skill") {
    return "Prompt 升级为 Skill 会改变内容类型、权威文件和使用契约，默认属于不兼容的主版本升级。";
  }
  if (scope === "patch") {
    return "适合兼容性修正：澄清文字、修复错误或收紧既有规则，不新增输入职责，也不改变输出契约。";
  }
  if (scope === "major") {
    return "适合不兼容变化：重做输入/输出契约、改变优先级或权威内容，旧用法可能需要迁移。";
  }
  return "适合向后兼容的能力扩展：增加可选规则、职责、模板或模块，同时保留既有输入输出可用。";
}

function label(type: TaskType) {
  return type === "evaluate_run" ? "RUN 评估" : type === "create_next_version" ? "版本迭代" : type === "upgrade_to_skill" ? "Skill 升级" : "诊断修复";
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "未知错误";
}
