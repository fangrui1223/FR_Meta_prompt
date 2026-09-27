import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Checkbox, Spinner } from "@fluentui/react-components";
import { CheckmarkCircleRegular, DismissRegular, ShieldCheckmarkRegular, WarningRegular } from "@fluentui/react-icons";
import type { FamilyIndex, VersionIndex } from "../App";

type LocalHistoryPreflight = {
  ready: boolean;
  head: string | null;
  branch: string | null;
  targetFiles: string[];
  unrelatedChangesPresent: boolean;
  unrelatedChangeCount: number;
  blockers: string[];
};

type PublicationCheck = { id: string; label: string; state: "passed" | "blocked" | "risk"; detail: string };
type PublicationPreflight = {
  promptId: string;
  version: string;
  stableReference: string;
  contentType: string;
  lifecycleStatus: string;
  alreadyReleased: boolean;
  canPublish: boolean;
  requiresEvidenceConfirmation: boolean;
  registeredRunCount: number;
  blockers: string[];
  warnings: string[];
  checks: PublicationCheck[];
  changedFiles: string[];
  currentRecommendedVersion: string | null;
  nextLatestRelease: string | null;
  nextLatestDraft: string | null;
  registrySha256: string;
  manifestSha256: string;
  managementSha256: string | null;
  localHistory: LocalHistoryPreflight;
};

export type PublicationResult = {
  promptId: string;
  version: string;
  stableReference: string;
  contentType: string;
  previousStatus: string;
  latestRelease: string | null;
  latestDraft: string | null;
  recommendedVersion: string | null;
  evidenceOverrideUsed: boolean;
  changedFiles: string[];
  historyCommit: string;
  historyFiles: string[];
};

type Props = {
  family: FamilyIndex;
  version: VersionIndex;
  repositoryPath: string | null;
  isTauri: boolean;
  onPublished: (result: PublicationResult) => void;
  onClose: () => void;
};

export function PublicationDialog({ family, version, repositoryPath, isTauri, onPublished, onClose }: Props) {
  const [preflight, setPreflight] = useState<PublicationPreflight | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [evidenceConfirmed, setEvidenceConfirmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState(false);
  const [historyCommit, setHistoryCommit] = useState<string | null>(null);
  const [status, setStatus] = useState("正在执行发布前只读检查…");

  useEffect(() => {
    if (done) return;
    let active = true;
    const load = isTauri && repositoryPath
      ? invoke<PublicationPreflight>("read_publication_preflight", {
          repositoryPath,
          promptId: family.promptId,
          version: version.version,
        })
      : Promise.resolve(previewPreflight(family, version));
    load.then((result) => {
      if (!active) return;
      setPreflight(result);
      setStatus(result.canPublish ? result.requiresEvidenceConfirmation ? "硬门槛已通过；必须单独确认评估证据不足风险。" : "全部发布门槛已通过；请核对影响并确认。" : result.alreadyReleased ? "该版本已经发布，正文保持只读。" : "存在不可覆盖的发布阻断。");
    }).catch((error) => {
      if (!active) return;
      setStatus("预检失败：" + normalizeError(error));
    });
    return () => { active = false; };
  }, [done, family, isTauri, repositoryPath, version]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => { if (event.key === "Escape" && !busy) onClose(); };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, onClose]);

  async function publish() {
    if (!preflight?.canPublish || !preflight.managementSha256 || !preflight.localHistory.head || !confirmed || (preflight.requiresEvidenceConfirmation && !evidenceConfirmed) || busy) return;
    setBusy(true);
    setStatus("正在重新核对三份指纹并执行可回滚发布事务…");
    try {
      const result = isTauri && repositoryPath
        ? await invoke<PublicationResult>("publish_version", {
            repositoryPath,
            promptId: family.promptId,
            version: version.version,
            expectedRegistrySha256: preflight.registrySha256,
            expectedManifestSha256: preflight.manifestSha256,
            expectedManagementSha256: preflight.managementSha256,
            expectedGitHead: preflight.localHistory.head,
            confirmed,
            allowInsufficientEvidence: evidenceConfirmed,
          })
        : previewResult(preflight);
      setDone(true);
      setHistoryCommit(result.historyCommit);
      setStatus("发布完成：生命周期已写后重读，并建立仅含两个目标文件的本地历史。");
      onPublished(result);
    } catch (error) {
      setConfirmed(false);
      setEvidenceConfirmed(false);
      setStatus("发布失败：" + normalizeError(error));
    } finally {
      setBusy(false);
    }
  }

  const ready = Boolean(preflight?.canPublish && confirmed && (!preflight.requiresEvidenceConfirmation || evidenceConfirmed));
  return <div className="publication-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget && !busy) onClose(); }}>
    <section className="publication-dialog" role="dialog" aria-modal="true" aria-label={"发布 " + family.promptId + "@" + version.version}>
      <header>
        <div><p>不可变生命周期 · 发布前检查</p><h2><ShieldCheckmarkRegular /> 发布 {version.contentType === "skill" ? "Skill" : "Prompt"} {version.version}</h2><span>{family.promptId}</span></div>
        <Button appearance="subtle" icon={<DismissRegular />} aria-label="关闭发布对话框" disabled={busy} onClick={onClose} />
      </header>
      {!preflight ? <div className="publication-loading"><Spinner size="small" /><span>{status}</span></div> : <div className="publication-body">
        <section className="publication-lifecycle"><div><span>生命周期</span><strong>{preflight.lifecycleStatus}</strong></div><i>→</i><div><span>发布后</span><strong>released</strong></div><div><span>推荐版本</span><b>{preflight.currentRecommendedVersion ?? "未设置"} · 保持不变</b></div></section>
        <code className="publication-reference">{preflight.stableReference}</code>
        <section className="publication-checks" aria-label="发布门槛">
          {preflight.checks.map((check) => <article key={check.id} className={check.state}><span>{check.state === "passed" ? <CheckmarkCircleRegular /> : <WarningRegular />}</span><div><strong>{check.label}</strong><p>{check.detail}</p></div><em>{check.state === "passed" ? "通过" : check.state === "risk" ? "需确认" : "阻断"}</em></article>)}
        </section>
        <section className="publication-pointers"><div><span>latest_release</span><code>{preflight.nextLatestRelease ?? "null"}</code></div><div><span>latest_draft</span><code>{preflight.nextLatestDraft ?? "null"}</code></div></section>
        {preflight.blockers.length > 0 && <section className="publication-blockers"><h3>不可覆盖的发布阻断</h3>{preflight.blockers.map((item) => <p key={item}>{item}</p>)}</section>}
        {preflight.requiresEvidenceConfirmation && <section className="publication-risk"><h3><WarningRegular /> 评估证据不足</h3><p>这是唯一允许人工确认后继续的风险；确认不会使视觉证据变得充分。</p>{!done && <Checkbox checked={evidenceConfirmed} onChange={(_, data) => setEvidenceConfirmed(data.checked === true)} label="我已理解该版本没有登记 Run，仍明确授权本次发布。" />}</section>}
        <section className={"critical-history " + (preflight.localHistory.ready ? "ready" : "blocked")}><h3>本地 Git 历史</h3><p>{preflight.localHistory.ready ? `将在 ${preflight.localHistory.branch ?? "当前分支"} 建立仅含两个目标文件的提交。` : "目标文件或 Git 状态不满足精确提交条件。"}</p>{preflight.localHistory.head && <code>HEAD {preflight.localHistory.head.slice(0, 12)}</code>}{preflight.localHistory.unrelatedChangesPresent && <p className="history-unrelated">检测到 {preflight.localHistory.unrelatedChangeCount} 项无关改动；不会纳入、覆盖或取消暂存。</p>}{historyCommit && <code className="history-commit">已创建 {historyCommit}</code>}</section>
        <section className="publication-files"><h3>本次状态与历史只包含</h3>{preflight.changedFiles.map((file) => <code key={file}>{file}</code>)}<p>不改 Prompt/Skill 正文、管理注释、推荐版本、Run 或图片；既有无关暂存区保持不变。</p></section>
        {!done && preflight.canPublish && <Checkbox checked={confirmed} onChange={(_, data) => setConfirmed(data.checked === true)} label={"我确认发布 " + preflight.stableReference + "；发布后该版本内容不可原地编辑。"} />}
      </div>}
      <footer>
        <span className={status.startsWith("发布失败") || status.startsWith("预检失败") ? "error" : ""}>{status}</span>
        <div><Button appearance="subtle" disabled={busy} onClick={onClose}>{done ? "完成" : "取消"}</Button>{preflight?.canPublish && !done && <Button appearance="primary" aria-label={busy ? "正在发布版本" : "确认发布版本"} icon={busy ? <Spinner size="tiny" /> : <ShieldCheckmarkRegular />} disabled={!ready || busy} onClick={publish}>{busy ? "正在发布…" : "确认发布版本"}</Button>}</div>
      </footer>
    </section>
  </div>;
}

function previewPreflight(family: FamilyIndex, version: VersionIndex): PublicationPreflight {
  const alreadyReleased = version.status === "released";
  const managementPresent = family.managementPresent !== false;
  const skillGateBlocked = version.contentType === "skill"
    && new URLSearchParams(window.location.search).has("skill-gate-blocked-preview");
  const blockers = [
    managementPresent ? "" : "发布前必须先保存 management.json。",
    version.contentComplete ? "" : "版本内容不完整。",
    skillGateBlocked ? "Skill 静态检查尚未通过；请修复 SKILL.md 结构并重新检查。" : "",
    skillGateBlocked ? "Skill 中文语义审阅尚未通过。" : "",
  ].filter(Boolean);
  const requiresEvidenceConfirmation = version.runs.length === 0;
  const commonChecks: PublicationCheck[] = [
    { id: "identity", label: "登记身份与生命周期", state: "passed", detail: "已通过" },
    { id: "management", label: "管理镜像", state: managementPresent ? "passed" : "blocked", detail: managementPresent ? "已通过" : "缺少 management.json" },
    { id: "iteration_summary", label: "迭代总结", state: "passed", detail: "已通过" },
    { id: "semantic_review", label: "双语语义复核", state: skillGateBlocked ? "blocked" : "passed", detail: skillGateBlocked ? "中文语义审阅待人工确认" : "已通过" },
    { id: "changelog", label: "Changelog", state: "passed", detail: "已通过" },
    { id: version.contentType === "skill" ? "skill_static_gate" : "prompt_content", label: version.contentType === "skill" ? "Skill 静态安全与文件包" : "Prompt 双语文件与内容哈希", state: version.contentComplete && !skillGateBlocked ? "passed" : "blocked", detail: skillGateBlocked ? "SKILL.md front matter 或静态检查待修复" : version.contentComplete ? "已通过" : "内容不完整" },
    { id: "evaluation_evidence", label: "评估证据", state: requiresEvidenceConfirmation ? "risk" : "passed", detail: requiresEvidenceConfirmation ? "评估证据不足：目标版本没有已登记 Run。" : "已登记 " + version.runs.length + " 个 Run。" },
  ];
  const next = previewPointers(family, version.version);
  return {
    promptId: family.promptId,
    version: version.version,
    stableReference: family.promptId + "@" + version.version + "#" + (version.contentType === "skill" ? "skill" : "zh-CN"),
    contentType: version.contentType,
    lifecycleStatus: version.status,
    alreadyReleased,
    canPublish: blockers.length === 0 && !alreadyReleased,
    requiresEvidenceConfirmation,
    registeredRunCount: version.runs.length,
    blockers,
    warnings: requiresEvidenceConfirmation ? ["评估证据不足"] : [],
    checks: commonChecks,
    changedFiles: ["registry.json", family.path + "/versions/" + version.version + "/manifest.json"],
    currentRecommendedVersion: family.recommendedVersion,
    nextLatestRelease: next.latestRelease,
    nextLatestDraft: next.latestDraft,
    registrySha256: "a".repeat(64),
    manifestSha256: "b".repeat(64),
    managementSha256: managementPresent ? "c".repeat(64) : null,
    localHistory: { ready: true, head: "d".repeat(40), branch: "refs/heads/main", targetFiles: ["registry.json", family.path + "/versions/" + version.version + "/manifest.json"], unrelatedChangesPresent: true, unrelatedChangeCount: 3, blockers: [] },
  };
}

function previewPointers(family: FamilyIndex, targetVersion: string) {
  const released = family.versions.filter((item) => item.status === "released" || item.version === targetVersion).map((item) => item.version).sort(compareVersions);
  const drafts = family.versions.filter((item) => item.version !== targetVersion && (item.status === "draft" || item.status === "release-candidate")).map((item) => item.version).sort(compareVersions);
  return {
    latestRelease: released.length > 0 ? released[released.length - 1] : null,
    latestDraft: drafts.length > 0 ? drafts[drafts.length - 1] : null,
  };
}

function compareVersions(left: string, right: string) {
  const a = left.split(".").map(Number);
  const b = right.split(".").map(Number);
  return a[0] - b[0] || a[1] - b[1] || a[2] - b[2];
}

function previewResult(preflight: PublicationPreflight): PublicationResult {
  return {
    promptId: preflight.promptId,
    version: preflight.version,
    stableReference: preflight.stableReference,
    contentType: preflight.contentType,
    previousStatus: preflight.lifecycleStatus,
    latestRelease: preflight.nextLatestRelease,
    latestDraft: preflight.nextLatestDraft,
    recommendedVersion: preflight.currentRecommendedVersion,
    evidenceOverrideUsed: preflight.requiresEvidenceConfirmation,
    changedFiles: preflight.changedFiles,
    historyCommit: "e".repeat(40),
    historyFiles: preflight.changedFiles,
  };
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "未知错误";
}
