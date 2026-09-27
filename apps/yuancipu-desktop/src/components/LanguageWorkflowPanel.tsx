import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Checkbox, Spinner } from "@fluentui/react-components";
import {
  ArrowSyncRegular,
  CheckmarkCircleRegular,
  DismissCircleRegular,
  ShieldCheckmarkRegular,
  WarningRegular,
} from "@fluentui/react-icons";
import type { FamilyIndex, VersionIndex } from "../App";

type Props = {
  family: FamilyIndex;
  version: VersionIndex;
  repositoryPath: string | null;
  isTauri: boolean;
};

export type LanguageWorkflow = {
  promptId: string;
  version: string;
  stableReference: string;
  contentType: "prompt" | "skill";
  lifecycleStatus: string;
  masterLanguage: "zh-CN" | "en-US";
  secondaryLanguage: "zh-CN" | "en-US";
  secondaryState: "synced" | "pending_sync" | "pending_semantic_review" | "not_applicable";
  semanticReview: "not_required" | "pending" | "passed" | "failed";
  publishBlocked: boolean;
  blockers: string[];
  canChange: boolean;
  manifestSha256: string;
  managementSha256: string | null;
  managementUpdatedAt: string | null;
};

type WorkflowAction = "pending_review" | "passed" | "failed";

export function LanguageWorkflowPanel({ family, version, repositoryPath, isTauri }: Props) {
  const [workflow, setWorkflow] = useState<LanguageWorkflow | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [busy, setBusy] = useState<WorkflowAction | "load" | null>("load");
  const [message, setMessage] = useState<string | null>(null);

  const load = async () => {
    setBusy("load");
    setMessage(null);
    try {
      setWorkflow(isTauri && repositoryPath
        ? await invoke<LanguageWorkflow>("read_version_language_workflow", {
            repositoryPath,
            promptId: family.promptId,
            version: version.version,
          })
        : createPreviewWorkflow(family.promptId, version));
    } catch (reason) {
      setMessage(normalizeError(reason));
    } finally {
      setBusy(null);
    }
  };

  useEffect(() => {
    setConfirmed(false);
    void load();
  // The repository watcher remounts this detail when indexed version metadata changes.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [family.promptId, isTauri, repositoryPath, version.version]);

  const change = async (action: WorkflowAction) => {
    if (!workflow || busy || (action === "passed" && !confirmed)) return;
    setBusy(action);
    setMessage(null);
    try {
      const result = isTauri && repositoryPath
        ? await invoke<LanguageWorkflow>("set_version_language_workflow", {
            repositoryPath,
            promptId: family.promptId,
            version: version.version,
            action,
            confirmSemanticEquivalence: action === "passed" && confirmed,
            expectedManifestSha256: workflow.manifestSha256,
            expectedManagementSha256: workflow.managementSha256,
          })
        : previewTransition(workflow, action);
      setWorkflow(result);
      setConfirmed(false);
      setMessage(action === "passed" ? "已确认双语同步且语义复核通过；未发布版本。" : action === "failed" ? "已记录复核未通过；发布继续受阻。" : "已标记为待语义复核。");
    } catch (reason) {
      setMessage(normalizeError(reason));
    } finally {
      setBusy(null);
    }
  };

  if (busy === "load" && !workflow) {
    return <section className="language-workflow-panel loading"><Spinner size="tiny" label="正在核对双语状态…" /></section>;
  }
  if (!workflow) {
    return <section className="language-workflow-panel error"><WarningRegular /><div><b>双语状态读取失败</b><p>{message ?? "未知错误"}</p></div><Button size="small" onClick={() => void load()}>重试</Button></section>;
  }

  const isSkill = workflow.contentType === "skill";
  const changing = Boolean(busy);
  return <section className="language-workflow-panel" aria-label="双语同步与语义复核">
    <header>
      <div><span><ShieldCheckmarkRegular /> {isSkill ? "Skill 双语权威" : "Prompt 双语同步"}</span><h4>{workflow.stableReference}</h4></div>
      <span className={workflow.publishBlocked ? "blocked" : "ready"}>{workflow.publishBlocked ? "发布受阻" : "语言门槛已通过"}</span>
    </header>
    <div className="language-state-grid">
      <LanguageState label="母版" value={languageName(workflow.masterLanguage, isSkill, true)} state="master" />
      <i>→</i>
      <LanguageState label={isSkill ? "审阅版" : "同步版"} value={languageName(workflow.secondaryLanguage, isSkill, false)} state={workflow.secondaryState} />
      <LanguageState label="语义复核" value={reviewName(workflow.semanticReview)} state={workflow.semanticReview} />
    </div>
    {workflow.blockers.length > 0 && <div className="language-blockers"><b><WarningRegular /> 当前阻止发布</b><ul>{workflow.blockers.map((blocker) => <li key={blocker}>{blocker}</li>)}</ul></div>}
    {workflow.canChange ? <div className="language-actions">
      <div>
        <Button size="small" icon={busy === "pending_review" ? <Spinner size="tiny" /> : <ArrowSyncRegular />} disabled={changing} onClick={() => void change("pending_review")}>标记待复核</Button>
        <Button size="small" icon={busy === "failed" ? <Spinner size="tiny" /> : <DismissCircleRegular />} disabled={changing} onClick={() => void change("failed")}>记录未通过</Button>
      </div>
      <Checkbox checked={confirmed} disabled={changing} onChange={(_, data) => setConfirmed(data.checked === true)} label={isSkill ? "我已人工核对英文 SKILL.md 与中文审阅版语义等价" : "我已人工核对中文母版与英文同步版语义等价"} />
      <Button appearance="primary" size="small" icon={busy === "passed" ? <Spinner size="tiny" /> : <CheckmarkCircleRegular />} disabled={changing || !confirmed} onClick={() => void change("passed")}>确认同步并通过复核</Button>
    </div> : <p className="language-readonly">当前生命周期为 {workflow.lifecycleStatus}，语言状态只读；已发布内容不能原地修改。</p>}
    <footer><span>{message ?? "只更新语言状态与发布门槛，不自动判断语义、不发布版本。"}</span>{workflow.managementUpdatedAt && <small>管理状态 {formatTime(workflow.managementUpdatedAt)}</small>}</footer>
  </section>;
}

function LanguageState({ label, value, state }: { label: string; value: string; state: string }) {
  return <div className={"language-state " + state}><span>{label}</span><b>{value}</b></div>;
}

function languageName(language: string, isSkill: boolean, master: boolean) {
  if (isSkill && master) return "英文 · SKILL.md";
  if (isSkill) return "中文 · 审阅版";
  return language === "zh-CN" ? "中文 · 母版" : "英文 · 同步版";
}

function reviewName(state: string) {
  return ({ pending: "待人工复核", passed: "已人工通过", failed: "复核未通过", not_required: "无需复核" } as Record<string, string>)[state] ?? state;
}

function createPreviewWorkflow(promptId: string, version: VersionIndex): LanguageWorkflow {
  const isSkill = version.contentType === "skill";
  return {
    promptId,
    version: version.version,
    stableReference: promptId + "@" + version.version + "#" + (isSkill ? "skill" : "zh-CN"),
    contentType: isSkill ? "skill" : "prompt",
    lifecycleStatus: version.status,
    masterLanguage: isSkill ? "en-US" : "zh-CN",
    secondaryLanguage: isSkill ? "zh-CN" : "en-US",
    secondaryState: "pending_semantic_review",
    semanticReview: "pending",
    publishBlocked: true,
    blockers: ["双语语义复核尚未通过", (isSkill ? "zh-CN" : "en-US") + " 尚未确认同步"],
    canChange: version.status === "draft" || version.status === "release-candidate",
    manifestSha256: "a".repeat(64),
    managementSha256: null,
    managementUpdatedAt: null,
  };
}

function previewTransition(current: LanguageWorkflow, action: WorkflowAction): LanguageWorkflow {
  const passed = action === "passed";
  const failed = action === "failed";
  return {
    ...current,
    secondaryState: passed ? "synced" : failed && current.contentType === "prompt" ? "pending_sync" : "pending_semantic_review",
    semanticReview: passed ? "passed" : failed ? "failed" : "pending",
    publishBlocked: !passed,
    blockers: passed ? [] : [failed ? "双语语义复核未通过" : "双语语义复核尚未通过", current.secondaryLanguage + " 尚未确认同步"],
    manifestSha256: action.repeat(64).slice(0, 64),
    managementSha256: "b".repeat(64),
    managementUpdatedAt: new Date().toISOString(),
  };
}

function formatTime(value: string) {
  const parsed = new Date(value);
  return Number.isNaN(parsed.valueOf()) ? value : parsed.toLocaleString("zh-CN", { hour12: false });
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "未知错误";
}
