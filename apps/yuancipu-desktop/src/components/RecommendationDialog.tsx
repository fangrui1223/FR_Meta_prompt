import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Checkbox, Spinner } from "@fluentui/react-components";
import { DismissRegular, StarRegular, WarningRegular } from "@fluentui/react-icons";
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

type RecommendationPreflight = {
  promptId: string;
  version: string;
  stableReference: string;
  contentType: string;
  lifecycleStatus: string;
  previousRecommendedVersion: string | null;
  alreadyRecommended: boolean;
  canExecute: boolean;
  blockers: string[];
  warnings: string[];
  changedFiles: string[];
  registrySha256: string;
  managementSha256: string | null;
  managementUpdatedAt: string | null;
  localHistory: LocalHistoryPreflight;
};

export type RecommendationResult = {
  promptId: string;
  version: string;
  previousRecommendedVersion: string | null;
  lifecycleStatus: string;
  warnings: string[];
  changedFiles: string[];
  managementUpdatedAt: string;
  historyCommit: string;
  historyFiles: string[];
};

type Props = {
  family: FamilyIndex;
  version: VersionIndex;
  repositoryPath: string | null;
  isTauri: boolean;
  onApplied: (result: RecommendationResult) => void;
  onClose: () => void;
};

export function RecommendationDialog({ family, version, repositoryPath, isTauri, onApplied, onClose }: Props) {
  const [preflight, setPreflight] = useState<RecommendationPreflight | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState(false);
  const [historyCommit, setHistoryCommit] = useState<string | null>(null);
  const [status, setStatus] = useState("正在重读 registry、Manifest 与管理镜像…");

  useEffect(() => {
    if (done) return;
    let active = true;
    const load = isTauri && repositoryPath
      ? invoke<RecommendationPreflight>("read_recommendation_preflight", {
          repositoryPath,
          promptId: family.promptId,
          version: version.version,
        })
      : Promise.resolve(previewPreflight(family, version));
    load.then((result) => {
      if (!active) return;
      setPreflight(result);
      setStatus(result.canExecute ? "预检通过；请核对影响并明确确认。" : result.alreadyRecommended ? "该版本已经是推荐版本。" : "预检发现阻断，请按提示处理后刷新。");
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

  async function apply() {
    if (!preflight?.canExecute || !preflight.managementSha256 || !preflight.localHistory.head || !confirmed || busy) return;
    setBusy(true);
    setStatus("正在原子更新两个推荐指针并运行仓库校验…");
    try {
      const result = isTauri && repositoryPath
        ? await invoke<RecommendationResult>("set_recommended_version", {
            repositoryPath,
            promptId: family.promptId,
            version: version.version,
            expectedRegistrySha256: preflight.registrySha256,
            expectedManagementSha256: preflight.managementSha256,
            expectedGitHead: preflight.localHistory.head,
            confirmed,
          })
        : previewResult(preflight);
      setDone(true);
      setHistoryCommit(result.historyCommit);
      setStatus("推荐版本已更新；两个文件已写后重读一致，并建立精确本地历史。");
      onApplied(result);
    } catch (error) {
      setConfirmed(false);
      setStatus("保存失败：" + normalizeError(error));
    } finally {
      setBusy(false);
    }
  }

  const oldVersion = preflight?.previousRecommendedVersion ?? "未设置";
  return <div className="recommendation-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget && !busy) onClose(); }}>
    <section className="recommendation-dialog" role="dialog" aria-modal="true" aria-label={"设置 " + version.version + " 为推荐版本"}>
      <header>
        <div><p>关键状态 · 显式确认</p><h2><StarRegular /> 设置推荐版本</h2><span>{family.promptId}</span></div>
        <Button appearance="subtle" icon={<DismissRegular />} aria-label="关闭推荐版本设置" disabled={busy} onClick={onClose} />
      </header>
      {!preflight ? <div className="recommendation-loading"><Spinner size="small" /><span>{status}</span></div> : <div className="recommendation-body">
        <section className="recommendation-change" aria-label="推荐版本变化">
          <div><span>当前推荐</span><strong>{oldVersion}</strong></div><i>→</i><div><span>目标版本</span><strong>{preflight.version}</strong><small>{preflight.lifecycleStatus === "released" ? "已发布" : "未发布"}</small></div>
        </section>
        <code className="recommendation-reference">{preflight.stableReference}</code>
        {preflight.warnings.length > 0 && <section className="recommendation-warnings"><h3><WarningRegular /> 需要知情确认</h3>{preflight.warnings.map((item) => <p key={item}>{item}</p>)}</section>}
        {preflight.blockers.length > 0 && <section className="recommendation-blockers"><h3>当前不能执行</h3>{preflight.blockers.map((item) => <p key={item}>{item}</p>)}</section>}
        <section className={"critical-history " + (preflight.localHistory.ready ? "ready" : "blocked")}><h3>本地 Git 历史</h3><p>{preflight.localHistory.ready ? `将在 ${preflight.localHistory.branch ?? "当前分支"} 建立仅含两个目标文件的提交。` : "目标文件或 Git 状态不满足精确提交条件。"}</p>{preflight.localHistory.head && <code>HEAD {preflight.localHistory.head.slice(0, 12)}</code>}{preflight.localHistory.unrelatedChangesPresent && <p className="history-unrelated">检测到 {preflight.localHistory.unrelatedChangeCount} 项无关改动；不会纳入、覆盖或取消暂存。</p>}{historyCommit && <code className="history-commit">已创建 {historyCommit}</code>}</section>
        <section className="recommendation-files"><h3>本次状态与历史只包含</h3>{preflight.changedFiles.map((file) => <code key={file}>{file}</code>)}<p>不改正文、Manifest、latest_release、latest_draft、Run 或图片；既有无关暂存区保持不变。</p></section>
        {!done && preflight.canExecute && <Checkbox checked={confirmed} onChange={(_, data) => setConfirmed(data.checked === true)} label={"我确认把推荐版本从 " + oldVersion + " 改为 " + preflight.version + "；此操作不会发布版本。"} />}
      </div>}
      <footer>
        <span className={status.startsWith("保存失败") || status.startsWith("预检失败") ? "error" : ""}>{status}</span>
        <div><Button appearance="subtle" disabled={busy} onClick={onClose}>{done ? "完成" : "取消"}</Button>{preflight?.canExecute && !done && <Button appearance="primary" aria-label={busy ? "正在校验并保存推荐版本" : "确认设为推荐版本"} icon={busy ? <Spinner size="tiny" /> : <StarRegular />} disabled={!confirmed || busy} onClick={apply}>{busy ? "正在校验并保存…" : "确认设为推荐版本"}</Button>}</div>
      </footer>
    </section>
  </div>;
}

function previewPreflight(family: FamilyIndex, version: VersionIndex): RecommendationPreflight {
  const alreadyRecommended = family.recommendedVersion === version.version;
  const managementPresent = family.managementPresent !== false;
  const blockers = managementPresent ? [] : ["该家族尚无 management.json；请先在“编辑管理信息”中保存一次，再设置推荐版本。"];
  return {
    promptId: family.promptId,
    version: version.version,
    stableReference: family.promptId + "@" + version.version + "#" + (version.contentType === "skill" ? "skill" : "zh-CN"),
    contentType: version.contentType,
    lifecycleStatus: version.status,
    previousRecommendedVersion: family.recommendedVersion,
    alreadyRecommended,
    canExecute: blockers.length === 0 && !alreadyRecommended,
    blockers,
    warnings: alreadyRecommended ? ["该版本已经是当前推荐版本，无需重复写入。"] : version.status === "released" ? [] : ["目标版本当前为 " + version.status + "；确认后会显示为“未发布推荐版本”，但不会自动发布。"],
    changedFiles: ["registry.json", family.path + "/management.json"],
    registrySha256: "a".repeat(64),
    managementSha256: managementPresent ? "b".repeat(64) : null,
    managementUpdatedAt: family.managementUpdatedAt ?? null,
    localHistory: { ready: true, head: "d".repeat(40), branch: "refs/heads/main", targetFiles: ["registry.json", family.path + "/management.json"], unrelatedChangesPresent: true, unrelatedChangeCount: 3, blockers: [] },
  };
}

function previewResult(preflight: RecommendationPreflight): RecommendationResult {
  return {
    promptId: preflight.promptId,
    version: preflight.version,
    previousRecommendedVersion: preflight.previousRecommendedVersion,
    lifecycleStatus: preflight.lifecycleStatus,
    warnings: preflight.warnings,
    changedFiles: preflight.changedFiles,
    managementUpdatedAt: new Date().toISOString(),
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
