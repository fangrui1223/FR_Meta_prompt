import { UnifiedSelect } from "./UnifiedSelect";
import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { Button } from "@fluentui/react-components";
import { CopyRegular, EditRegular, ImageMultipleRegular, OpenRegular } from "@fluentui/react-icons";
import type { FamilyIndex, RunIndex, VersionIndex } from "../App";
import { CodexTaskDialog } from "./CodexTaskDialog";
import { RecommendationDialog, type RecommendationResult } from "./RecommendationDialog";
import { PublicationDialog, type PublicationResult } from "./PublicationDialog";
import { VersionUsageGuide } from "./VersionUsageGuide";

type Props = {
  family: FamilyIndex;
  version: VersionIndex;
  repositoryPath: string | null;
  isTauri: boolean;
  promptLanguage: "zh-CN" | "en-US";
  onPromptLanguageChange: (language: "zh-CN" | "en-US") => void;
  onOpenDetails: (runId: string | null) => void;
  onEditManagement: () => void;
  onContinueExperiment?: () => void;
  onSetRepresentative: (runId: string | null) => Promise<void>;
  onSetFamilyCover: (runId: string | null) => Promise<void>;
  onSetVisibility: (visibility: "visible" | "hidden" | "archived") => Promise<void>;
  onRecommendationApplied: (result: RecommendationResult) => void;
  onPublicationApplied: (result: PublicationResult) => void;
};

type ThumbnailData = { dataUrl: string };
type VersionContent = { stableReference: string; body: string };

export function VersionQuickView({ family, version, repositoryPath, isTauri, promptLanguage, onPromptLanguageChange, onOpenDetails, onEditManagement, onContinueExperiment, onSetRepresentative, onSetFamilyCover, onSetVisibility, onRecommendationApplied, onPublicationApplied }: Props) {
  const defaultRun = useMemo(() => chooseDefaultRun(version), [version]);
  const [runId, setRunId] = useState<string | null>(defaultRun?.runId ?? null);
  const [preview, setPreview] = useState<string | null>(null);
  const [copyStatus, setCopyStatus] = useState<string | null>(null);
  const [lastLanguage, setLastLanguage] = useState(promptLanguage);
  const [managementStatus, setManagementStatus] = useState<string | null>(null);
  const [managementBusy, setManagementBusy] = useState<string | null>(null);
  const [visibilityStatus, setVisibilityStatus] = useState<string | null>(null);
  const [visibilityBusy, setVisibilityBusy] = useState(false);
  const [taskOpen, setTaskOpen] = useState(false);
  const [recommendationOpen, setRecommendationOpen] = useState(false);
  const [publicationOpen, setPublicationOpen] = useState(false);
  const selectedRun = version.runs.find((run) => run.runId === runId) ?? defaultRun;

  useEffect(() => {
    const next = chooseDefaultRun(version);
    setRunId(next?.runId ?? null);
    setCopyStatus(null);
    setManagementStatus(null);
    setManagementBusy(null);
    setVisibilityStatus(null);
    setVisibilityBusy(false);
    setTaskOpen(false);
    setRecommendationOpen(false);
    setPublicationOpen(false);
  }, [family.promptId, version.version]);

  useEffect(() => setLastLanguage(promptLanguage), [promptLanguage]);

  useEffect(() => {
    let active = true;
    setPreview(null);
    if (!isTauri || !repositoryPath || !selectedRun?.contactSheet) return;
    invoke<ThumbnailData>("get_or_create_thumbnail", {
      repositoryPath,
      relativeImagePath: selectedRun.contactSheet,
      maxEdge: 760,
    }).then((result) => { if (active) setPreview(result.dataUrl); }).catch(() => undefined);
    return () => { active = false; };
  }, [isTauri, repositoryPath, selectedRun?.contactSheet]);

  async function copyContent(selector: string, label: string) {
    try {
      const result = isTauri && repositoryPath
        ? await invoke<VersionContent>("read_version_content", {
            repositoryPath,
            promptId: family.promptId,
            version: version.version,
            selector,
          })
        : { stableReference: stableReference(family.promptId, version.version, selector), body: `[界面预览] ${stableReference(family.promptId, version.version, selector)}` };
      await copyText(result.body);
      if (selector === "zh-CN" || selector === "en-US") {
        setLastLanguage(selector);
        onPromptLanguageChange(selector);
      }
      setCopyStatus(`已复制${label}`);
    } catch (error) {
      setCopyStatus(`复制失败：${normalizeError(error)}`);
    }
  }

  async function copyReference() {
    const selector = version.contentType === "skill" ? "skill" : lastLanguage;
    try {
      await copyText(stableReference(family.promptId, version.version, selector));
      setCopyStatus("已复制精确版本引用");
    } catch (error) {
      setCopyStatus(`复制失败：${normalizeError(error)}`);
    }
  }

  async function manage(action: () => Promise<void>, busy: string, success: string) {
    setManagementBusy(busy);
    setManagementStatus(null);
    try {
      await action();
      setManagementStatus(success);
    } catch (error) {
      setManagementStatus(`保存失败：${normalizeError(error)}`);
    } finally {
      setManagementBusy(null);
    }
  }

  async function copyText(value: string) {
    if (isTauri) return writeText(value);
    return navigator.clipboard.writeText(value);
  }

  async function changeVisibility(visibility: "visible" | "hidden" | "archived") {
    setVisibilityBusy(true);
    setVisibilityStatus(null);
    try {
      await onSetVisibility(visibility);
      setVisibilityStatus(visibility === "visible" ? "已恢复正常显示" : visibility === "hidden" ? "已从默认版本树隐藏，可随时恢复" : "已归档，可随时恢复");
    } catch (error) {
      setVisibilityStatus(`保存失败：${normalizeError(error)}`);
    } finally {
      setVisibilityBusy(false);
    }
  }

  const summary = version.iterationSummary;
  const summaryStatus = !summary
    ? "待补充"
    : version.iterationSummarySource === "manifest"
      ? "Codex 自动记录"
      : "已记录，可修改";
  const statusLabel = version.status === "released" ? "正式版" : "草稿";
  const visibility = version.visibility ?? "visible";
  const visibilityLabel = visibility === "hidden" ? "已隐藏" : visibility === "archived" ? "已归档" : "正常显示";
  const protectedReason = visibility === "visible" ? getVisibilityProtection(family, version) : null;
  return (<>
    <aside className="version-quick-view" aria-label={`${version.version} 版本速览`}>
      <div className="quick-head">
        <div><p>{version.contentType === "skill" ? "SKILL 版本" : "PROMPT 版本"}</p><h2>{version.version}</h2></div>
        <span className={version.status === "released" ? "released" : "draft"}>{version.experimentId ? "已保留 · " : ""}{statusLabel}</span>
      </div>
      <p className="quick-title">{version.displayName ?? version.titleZhCn ?? version.changeSummary ?? "尚未填写版本名称"}</p>

      <div className="quick-media">
        {preview ? <img src={preview} alt={`${selectedRun?.runId ?? version.version} 九宫格代表结果`} /> : <NineGridPlaceholder />}
        <span><ImageMultipleRegular /> {selectedRun?.contactSheet ? "九宫格组合图" : "等待九宫格组合图"}</span>
      </div>
      {version.runs.length > 0 ? (
        <label className="quick-run-select"><span>显示 Run</span><UnifiedSelect value={selectedRun?.runId ?? ""} onChange={(event) => setRunId(event.target.value)}>{[...version.runs].reverse().map((run) => <option key={run.runId} value={run.runId}>{run.runId}{run.runId === version.representativeRun ? " · 代表结果" : ""}</option>)}</UnifiedSelect></label>
      ) : <p className="quick-empty-run">该版本还没有 Run，可在“收件”中关联导入。</p>}
      {selectedRun && <section className="quick-run-management" aria-label="代表结果与家族封面">
        <div><span><b>代表结果</b>{version.representativeRun === selectedRun.runId ? "当前 Run" : "自动选择"}</span><Button size="small" disabled={Boolean(managementBusy) || version.representativeRun === selectedRun.runId} onClick={() => manage(() => onSetRepresentative(selectedRun.runId), "representative", "已设为本版本代表结果")}>设为代表</Button><Button size="small" appearance="subtle" disabled={Boolean(managementBusy) || !version.representativeRun} onClick={() => manage(() => onSetRepresentative(null), "representative", "已恢复自动选择代表结果")}>自动</Button></div>
        <div><span><b>家族封面</b>{family.coverMode === "manual" ? "人工九宫格" : "自动规则"}</span><Button size="small" disabled={Boolean(managementBusy) || !selectedRun.contactSheet || family.coverRunId === selectedRun.runId} onClick={() => manage(() => onSetFamilyCover(selectedRun.runId), "cover", "已将此 Run 九宫格设为家族封面")}>用此九宫格</Button><Button size="small" appearance="subtle" disabled={Boolean(managementBusy) || family.coverMode !== "manual"} onClick={() => manage(() => onSetFamilyCover(null), "cover", "已恢复自动封面")}>自动</Button></div>
        <p className={managementStatus?.startsWith("保存失败") ? "error" : ""}>{managementBusy ? "正在校验并保存…" : managementStatus ?? "选择只写管理引用，不改动 Run 或图片"}</p>
      </section>}

      <dl className="quick-facts">
        <div><dt>名称</dt><dd>{version.displayName ?? version.titleZhCn ?? "未命名"}</dd></div>
        <div><dt>父版本</dt><dd>{version.parentVersion ?? "首版"}</dd></div>
        <div><dt>创建</dt><dd>{version.createdAt}</dd></div>
        <div><dt>Case</dt><dd>{selectedRun?.caseReference ?? "暂无 Run"}</dd></div>
        <div><dt>{version.experimentId ? "本稿独立评级" : "满意度"}</dt><dd>{version.satisfactionGrade ?? "未评级"}</dd></div>
      </dl>

      <VersionUsageGuide version={version} isTauri={isTauri} onEdit={onEditManagement} />

      <section className="iteration-summary" aria-label="版本迭代总结">
        <div><h3>版本迭代总结</h3><span>{summaryStatus}</span></div>
        <p>{summary?.reason || version.changeSummary || "尚未填写本次迭代原因。"}</p>
        {summary?.solvedIssues?.length ? <ul>{summary.solvedIssues.slice(0, 3).map((issue) => <li key={issue}>{issue}</li>)}</ul> : <small>尚未记录已解决的问题</small>}
      </section>

      <div className="quick-primary-actions">{onContinueExperiment && <Button appearance="primary" icon={<EditRegular />} aria-label="继续优化" onClick={onContinueExperiment}>继续优化</Button>}<Button icon={<OpenRegular />} aria-label="查看完整详情" onClick={() => onOpenDetails(selectedRun?.runId ?? null)}>查看完整详情</Button><Button icon={<EditRegular />} aria-label="编辑管理信息" onClick={onEditManagement}>编辑管理信息</Button><Button className="codex-task-action" appearance="subtle" onClick={() => setTaskOpen(true)}>生成 Codex 任务</Button></div>
      <div className="quick-copy" aria-label="复制版本内容">
        {version.contentType === "skill" ? <>
          <Button icon={<CopyRegular />} aria-label="复制 Skill 正文" onClick={() => copyContent("skill", " Skill 正文")}>复制 Skill 正文</Button>
          <Button icon={<CopyRegular />} aria-label="复制中文审阅版" onClick={() => copyContent("skill-review-zh-CN", "中文审阅版")}>复制中文审阅版</Button>
        </> : <>
          <Button icon={<CopyRegular />} aria-label="复制中文元提示词" onClick={() => copyContent("zh-CN", "中文元提示词")}>复制中文元提示词</Button>
          <Button icon={<CopyRegular />} aria-label="复制英文元提示词" onClick={() => copyContent("en-US", "英文元提示词")}>复制英文元提示词</Button>
        </>}
        <Button className="copy-reference" appearance="subtle" aria-label="复制精确版本引用" onClick={copyReference}>复制精确版本引用</Button>
      </div>
      <div className={`copy-feedback${copyStatus?.startsWith("复制失败") ? " error" : ""}`} aria-live="polite">{copyStatus ?? "复制操作只写入剪贴板，不修改仓库"}</div>

      <section className={`quick-recommendation${family.recommendedVersion === version.version ? " current" : ""}`} aria-label="推荐版本">
        <div><h3>推荐版本</h3><span>{family.recommendedVersion === version.version ? "当前推荐" : "人工决定"}</span></div>
        <p>{family.recommendedVersion === version.version ? "该家族默认展示和封面优先使用此版本。" : version.status === "released" ? "设置后同步更新注册表与管理镜像。" : "该版本尚未发布；仍允许设为推荐，但会明确显示风险。"}</p>
        <Button size="small" appearance={family.recommendedVersion === version.version ? "subtle" : "primary"} disabled={family.recommendedVersion === version.version} onClick={() => setRecommendationOpen(true)}>{family.recommendedVersion === version.version ? "已是推荐版本" : "设为推荐版本"}</Button>
      </section>

      <section className={`quick-publication ${version.status}`} aria-label="版本发布">
        <div><h3>版本发布</h3><span>{version.status === "released" ? "不可变" : "需预检"}</span></div>
        <p>{version.status === "released" ? "此版本已经发布；正文和 Manifest 生命周期内容不能原地编辑。" : "发布前检查双语、哈希、迭代总结、Changelog、证据和 Skill 静态安全。"}</p>
        <Button size="small" appearance={version.status === "released" ? "subtle" : "primary"} disabled={version.status === "released"} onClick={() => setPublicationOpen(true)}>{version.status === "released" ? "已发布" : "检查并发布"}</Button>
      </section>

      <section className={`quick-visibility ${visibility}`} aria-label="版本显示与归档">
        <div><h3>显示与归档</h3><span>{visibilityLabel}</span></div>
        <p>{protectedReason ?? (visibility === "hidden" ? "暂时从默认版本树收起，内容和状态保持不变。" : visibility === "archived" ? "退出日常工作视图，但所有历史和图片完整保留。" : "隐藏适合临时整理，归档适合不再日常使用的版本。")}</p>
        <div>
          {visibility === "visible" ? <>
            <Button size="small" disabled={visibilityBusy || Boolean(protectedReason)} onClick={() => changeVisibility("hidden")}>隐藏</Button>
            <Button size="small" appearance="subtle" disabled={visibilityBusy || Boolean(protectedReason)} onClick={() => changeVisibility("archived")}>归档</Button>
          </> : <>
            <Button size="small" appearance="primary" disabled={visibilityBusy} onClick={() => changeVisibility("visible")}>恢复显示</Button>
            <Button size="small" appearance="subtle" disabled={visibilityBusy} onClick={() => changeVisibility(visibility === "hidden" ? "archived" : "hidden")}>{visibility === "hidden" ? "改为归档" : "改为隐藏"}</Button>
          </>}
        </div>
        <small className={visibilityStatus?.startsWith("保存失败") ? "error" : ""}>{visibilityBusy ? "正在校验并保存…" : visibilityStatus ?? "不会删除 Prompt、Skill、Run、Case 或图片"}</small>
      </section>
    </aside>
    {taskOpen && <CodexTaskDialog family={family} version={version} runId={selectedRun?.runId ?? null} repositoryPath={repositoryPath} isTauri={isTauri} onClose={() => setTaskOpen(false)} />}
    {recommendationOpen && <RecommendationDialog family={family} version={version} repositoryPath={repositoryPath} isTauri={isTauri} onApplied={onRecommendationApplied} onClose={() => setRecommendationOpen(false)} />}
    {publicationOpen && <PublicationDialog family={family} version={version} repositoryPath={repositoryPath} isTauri={isTauri} onPublished={onPublicationApplied} onClose={() => setPublicationOpen(false)} />}
  </>);
}

function chooseDefaultRun(version: VersionIndex): RunIndex | undefined {
  if (version.representativeRun) {
    const representative = version.runs.find((run) => run.runId === version.representativeRun);
    if (representative) return representative;
  }
  const sorted = [...version.runs].sort((left, right) => left.createdAt.localeCompare(right.createdAt) || left.runId.localeCompare(right.runId));
  return sorted[sorted.length - 1];
}

function stableReference(promptId: string, version: string, selector: string) {
  return `${promptId}@${version}#${selector}`;
}

function getVisibilityProtection(family: FamilyIndex, version: VersionIndex) {
  if (family.recommendedVersion === version.version) return "这是推荐版本；请先更改推荐版本后再隐藏或归档。";
  if (family.latestRelease === version.version) return "这是最新正式版；请先发布或调整到其他版本后再隐藏或归档。";
  if (family.latestDraft === version.version) return "这是当前草稿；请先把当前工作指针调整到其他版本。";
  return null;
}

function NineGridPlaceholder() {
  return <div className="nine-grid-placeholder" aria-hidden="true">{Array.from({ length: 9 }, (_, index) => <i key={index}>{String(index + 1).padStart(2, "0")}</i>)}</div>;
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "未知错误";
}
