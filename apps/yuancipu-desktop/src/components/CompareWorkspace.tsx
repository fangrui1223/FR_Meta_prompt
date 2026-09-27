import { UnifiedSelect } from "./UnifiedSelect";
import { useEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Checkbox, Input, Spinner, Textarea } from "@fluentui/react-components";
import { ArrowLeftRegular, ArrowResetRegular, ArrowRightRegular, ArrowSwapRegular, CheckmarkCircleRegular, DismissRegular, ImageMultipleRegular, ShieldCheckmarkRegular, WarningRegular, ZoomInRegular, ZoomOutRegular } from "@fluentui/react-icons";
import type { FamilyIndex, RunIndex, VersionIndex } from "../App";
import { ComparisonContentDiffPanel } from "./ComparisonContentDiffPanel";

type ThumbnailData = { dataUrl: string; width?: number; height?: number };
type OriginalImageData = { dataUrl: string; width: number; height: number };
type RunShotDetail = { shots: Array<{ shot: string; image: string | null }> };
type Side = "a" | "b";
type ControlRun = {
  runId: string; promptReference: string; caseReference: string; reasoningModel: string;
  imagePlatform: string; imageModel: string; coverage: number; plannedShots: string[]; generatedShots: string[];
};
type ControlAssessment = {
  state: "controlled" | "has_risks";
  runs: { a: ControlRun; b: ControlRun };
  commonShots: string[];
  nonComparableShots: Array<{ shot: string; reason: string }>;
  risks: Array<{ code: string; message: string }>;
};
type JudgmentResult = "a_better" | "b_better" | "equal";
type ShotJudgment = { result: JudgmentResult; reason: string };
type EditableShotJudgment = { result: JudgmentResult | ""; reason: string };
type ComparisonDraft = {
  schemaVersion: number; repositoryId: string; runAId: string; runBId: string; commonShots: string[];
  riskAcknowledged: boolean; updatedAt: string | null; shotJudgments: Record<string, ShotJudgment>;
  overallNotes: string; improvementRequirements: string;
};
type FormalComparisonSummary = {
  comparisonId: string; status: string; createdAt: string; runIds: string[];
  preferredRun: string | null; riskState: string; path: string;
};
type FormalComparisonDocument = {
  comparison_id: string; status: string; created_at: string; updated_at: string;
  runs: { a: { run_id: string; prompt_reference: string }; b: { run_id: string; prompt_reference: string } };
  common_shots: string[];
  control_assessment: { state: string; acknowledged: boolean; risks: Array<{ code: string; message: string }> };
  shot_judgments: Record<string, ShotJudgment>;
  summary: { counts: { a_better: number; b_better: number; equal: number; unreviewed: number }; preferred_run: string | null; overall_notes: string; improvement_requirements: string };
};
type FormalComparisonDetail = { path: string; document: FormalComparisonDocument };

type Props = {
  families: FamilyIndex[];
  repositoryPath: string | null;
  isTauri: boolean;
  initialFamilyId: string | null;
  initialVersionId: string | null;
};

export function CompareWorkspace({ families, repositoryPath, isTauri, initialFamilyId, initialVersionId }: Props) {
  const initialFamily = families.find((item) => item.promptId === initialFamilyId) ?? families[0];
  const defaults = chooseVersionPair(initialFamily, initialVersionId);
  const [familyId, setFamilyId] = useState(initialFamily?.promptId ?? "");
  const family = families.find((item) => item.promptId === familyId) ?? families[0];
  const [versionAId, setVersionAId] = useState(defaults.a);
  const [versionBId, setVersionBId] = useState(defaults.b);
  const versionA = family?.versions.find((item) => item.version === versionAId) ?? null;
  const versionB = family?.versions.find((item) => item.version === versionBId) ?? null;
  const [runAId, setRunAId] = useState(chooseDefaultRun(versionA)?.runId ?? "");
  const [runBId, setRunBId] = useState(chooseDefaultRun(versionB)?.runId ?? "");
  const runA = versionA?.runs.find((item) => item.runId === runAId) ?? null;
  const runB = versionB?.runs.find((item) => item.runId === runBId) ?? null;
  const [previews, setPreviews] = useState<Record<Side, string | null>>({ a: null, b: null });
  const [controlAssessment, setControlAssessment] = useState<ControlAssessment | null>(null);
  const [controlBusy, setControlBusy] = useState(false);
  const [riskAcknowledged, setRiskAcknowledged] = useState(false);
  const [proceedStatus, setProceedStatus] = useState("");
  const [comparisonMode, setComparisonMode] = useState(false);
  const [selectedShot, setSelectedShot] = useState("");
  const [shotCatalog, setShotCatalog] = useState<Record<Side, Record<string, string>>>({ a: {}, b: {} });
  const [shotImages, setShotImages] = useState<Record<Side, string | null>>({ a: null, b: null });
  const [shotImageStatus, setShotImageStatus] = useState("尚未加载机位原图");
  const [shotImageBusy, setShotImageBusy] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [judgments, setJudgments] = useState<Record<string, EditableShotJudgment>>({});
  const [savedJudgments, setSavedJudgments] = useState<Record<string, ShotJudgment>>({});
  const [draftUpdatedAt, setDraftUpdatedAt] = useState<string | null>(null);
  const [draftStatus, setDraftStatus] = useState("本机草稿尚未保存");
  const [draftBusy, setDraftBusy] = useState(false);
  const [overallNotes, setOverallNotes] = useState("");
  const [savedOverallNotes, setSavedOverallNotes] = useState("");
  const [improvementRequirements, setImprovementRequirements] = useState("");
  const [savedImprovementRequirements, setSavedImprovementRequirements] = useState("");
  const [formalComparisons, setFormalComparisons] = useState<FormalComparisonSummary[]>([]);
  const [selectedComparisonId, setSelectedComparisonId] = useState("");
  const [formalDetail, setFormalDetail] = useState<FormalComparisonDetail | null>(null);
  const [formalBusy, setFormalBusy] = useState(false);
  const [formalStatus, setFormalStatus] = useState("尚未创建正式 Comparison");
  const drag = useRef<{ x: number; y: number; panX: number; panY: number } | null>(null);
  const comparisonSection = useRef<HTMLElement | null>(null);

  useEffect(() => {
    const next = chooseVersionPair(family, initialVersionId);
    setVersionAId(next.a);
    setVersionBId(next.b);
  }, [family?.promptId]);

  useEffect(() => setRunAId(chooseDefaultRun(versionA)?.runId ?? ""), [versionA?.version]);
  useEffect(() => setRunBId(chooseDefaultRun(versionB)?.runId ?? ""), [versionB?.version]);

  useEffect(() => {
    let active = true;
    async function load(side: Side, run: RunIndex | null) {
      setPreviews((current) => ({ ...current, [side]: null }));
      if (!isTauri || !repositoryPath || !run?.contactSheet) return;
      try {
        const result = await invoke<ThumbnailData>("get_or_create_thumbnail", {
          repositoryPath,
          relativeImagePath: run.contactSheet,
          maxEdge: 900,
        });
        if (active) setPreviews((current) => ({ ...current, [side]: result.dataUrl }));
      } catch {
        // The side keeps a clear nine-grid placeholder when no registered image can be read.
      }
    }
    void load("a", runA);
    void load("b", runB);
    return () => { active = false; };
  }, [isTauri, repositoryPath, runA?.contactSheet, runA?.runId, runB?.contactSheet, runB?.runId]);

  useEffect(() => {
    setControlAssessment(null);
    setRiskAcknowledged(false);
    setProceedStatus("");
    setComparisonMode(false);
    setSelectedShot("");
    setShotCatalog({ a: {}, b: {} });
    setShotImages({ a: null, b: null });
    setJudgments({});
    setSavedJudgments({});
    setDraftUpdatedAt(null);
    setDraftStatus("本机草稿尚未保存");
    setOverallNotes("");
    setSavedOverallNotes("");
    setImprovementRequirements("");
    setSavedImprovementRequirements("");
    setFormalComparisons([]);
    setSelectedComparisonId("");
    setFormalDetail(null);
    setFormalStatus("尚未创建正式 Comparison");
  }, [runA?.runId, runB?.runId]);

  useEffect(() => {
    if (!comparisonMode || !controlAssessment || !family || !versionA || !versionB || !runA || !runB) return;
    const firstShot = controlAssessment.commonShots.includes(selectedShot) ? selectedShot : (controlAssessment.commonShots[0] ?? "");
    setSelectedShot(firstShot);
    if (!isTauri) {
      setShotImageStatus("界面预览 · 两侧视图同步");
      return;
    }
    if (!repositoryPath) return;
    let active = true;
    setShotImageBusy(true);
    setShotImageStatus("正在核对两侧登记机位…");
    Promise.all([
      invoke<RunShotDetail>("read_version_run_detail", { repositoryPath, promptId: family.promptId, version: versionA.version, runId: runA.runId }),
      invoke<RunShotDetail>("read_version_run_detail", { repositoryPath, promptId: family.promptId, version: versionB.version, runId: runB.runId }),
    ]).then(([a, b]) => {
      if (!active) return;
      setShotCatalog({ a: imageCatalog(a), b: imageCatalog(b) });
      setShotImageStatus("登记机位已核对，正在加载图像…");
    }).catch((error) => {
      if (!active) return;
      setShotImageStatus(`无法读取机位登记：${String(error)}`);
      setShotImageBusy(false);
    });
    return () => { active = false; };
  }, [comparisonMode, controlAssessment, family?.promptId, versionA?.version, versionB?.version, runA?.runId, runB?.runId, isTauri, repositoryPath]);

  useEffect(() => {
    if (!comparisonMode || !selectedShot) return;
    setZoom(1);
    setPan({ x: 0, y: 0 });
    if (!isTauri) {
      setShotImages({ a: previewComparisonImage("A", selectedShot), b: previewComparisonImage("B", selectedShot) });
      setShotImageBusy(false);
      return;
    }
    if (!repositoryPath) return;
    const pathA = shotCatalog.a[selectedShot];
    const pathB = shotCatalog.b[selectedShot];
    if (!pathA || !pathB) return;
    let active = true;
    setShotImageBusy(true);
    setShotImages({ a: null, b: null });
    setShotImageStatus(`正在加载机位 ${selectedShot} 预览…`);
    const timer = window.setTimeout(() => {
      Promise.all([
        invoke<ThumbnailData>("get_or_create_thumbnail", { repositoryPath, relativeImagePath: pathA, maxEdge: 1024 }),
        invoke<ThumbnailData>("get_or_create_thumbnail", { repositoryPath, relativeImagePath: pathB, maxEdge: 1024 }),
      ]).then(([a, b]) => {
        if (!active) return;
        setShotImages({ a: a.dataUrl, b: b.dataUrl });
        setShotImageStatus(`机位 ${selectedShot} · 正在按需读取两侧原图…`);
        return Promise.allSettled([
          invoke<OriginalImageData>("get_original_image", { repositoryPath, relativeImagePath: pathA }),
          invoke<OriginalImageData>("get_original_image", { repositoryPath, relativeImagePath: pathB }),
        ]);
      }).then((results) => {
        if (!active || !results) return;
        setShotImages((current) => ({
          a: results[0].status === "fulfilled" ? results[0].value.dataUrl : current.a,
          b: results[1].status === "fulfilled" ? results[1].value.dataUrl : current.b,
        }));
        const originalCount = results.filter((item) => item.status === "fulfilled").length;
        setShotImageStatus(`机位 ${selectedShot} · ${originalCount === 2 ? "两侧原图" : "可用预览"} · 同步缩放与拖动`);
        setShotImageBusy(false);
      }).catch((error) => {
        if (!active) return;
        setShotImageStatus(`机位 ${selectedShot} 加载失败：${String(error)}`);
        setShotImageBusy(false);
      });
    }, 90);
    return () => { active = false; window.clearTimeout(timer); };
  }, [comparisonMode, selectedShot, shotCatalog, isTauri, repositoryPath]);

  useEffect(() => {
    if (!comparisonMode) return;
    const timer = window.setTimeout(() => comparisonSection.current?.scrollIntoView({ behavior: "smooth", block: "start" }), 40);
    return () => window.clearTimeout(timer);
  }, [comparisonMode]);

  useEffect(() => {
    if (!comparisonMode || !controlAssessment || !runA || !runB) return;
    let active = true;
    setDraftBusy(true);
    setDraftStatus("正在恢复本机判断草稿…");
    const load = async () => {
      if (isTauri && repositoryPath) {
        return invoke<ComparisonDraft>("load_comparison_draft", { repositoryPath, runAId: runA.runId, runBId: runB.runId });
      }
      const raw = window.localStorage.getItem(previewDraftKey(runA.runId, runB.runId));
      return raw ? JSON.parse(raw) as ComparisonDraft : previewDraft(runA.runId, runB.runId, controlAssessment.commonShots);
    };
    load().then((draft) => {
      if (!active) return;
      setJudgments(draft.shotJudgments);
      setSavedJudgments(draft.shotJudgments);
      setDraftUpdatedAt(draft.updatedAt);
      setOverallNotes(draft.overallNotes ?? "");
      setSavedOverallNotes(draft.overallNotes ?? "");
      setImprovementRequirements(draft.improvementRequirements ?? "");
      setSavedImprovementRequirements(draft.improvementRequirements ?? "");
      setDraftStatus(draft.updatedAt ? `已恢复本机草稿 · ${formatDraftTime(draft.updatedAt)}` : "本机草稿尚未保存");
    }).catch((error) => {
      if (!active) return;
      setDraftStatus(`草稿恢复失败：${String(error)}`);
    }).finally(() => { if (active) setDraftBusy(false); });
    return () => { active = false; };
  }, [comparisonMode, controlAssessment, runA?.runId, runB?.runId, isTauri, repositoryPath]);

  useEffect(() => {
    if (!comparisonMode || !runA || !runB) return;
    let active = true;
    setFormalBusy(true);
    setFormalStatus("正在查找这组 Run 的历史 Comparison…");
    const load = isTauri && repositoryPath
      ? invoke<FormalComparisonSummary[]>("list_formal_comparisons", { repositoryPath, runAId: runA.runId, runBId: runB.runId })
      : Promise.resolve([] as FormalComparisonSummary[]);
    load.then((items) => {
      if (!active) return;
      setFormalComparisons(items);
      setSelectedComparisonId((current) => items.some((item) => item.comparisonId === current) ? current : (items[0]?.comparisonId ?? ""));
      setFormalStatus(items.length ? `找到 ${items.length} 条正式记录，可选择后重新打开` : "这组 Run 尚无正式 Comparison");
    }).catch((error) => {
      if (active) setFormalStatus(`历史记录读取失败：${normalizeError(error)}`);
    }).finally(() => { if (active) setFormalBusy(false); });
    return () => { active = false; };
  }, [comparisonMode, isTauri, repositoryPath, runA?.runId, runB?.runId]);

  const issues = useMemo(() => {
    const result: string[] = [];
    if (!runA) result.push("A 侧版本没有可比较的 Run");
    if (!runB) result.push("B 侧版本没有可比较的 Run");
    if (runA && runB && runA.runId === runB.runId) result.push("两侧选择了同一个 Run");
    return result;
  }, [runA, runB]);

  function swapSides() {
    setVersionAId(versionBId); setVersionBId(versionAId);
    setRunAId(runBId); setRunBId(runAId);
    setPreviews((current) => ({ a: current.b, b: current.a }));
  }

  async function assessControls() {
    if (!runA || !runB || (isTauri && !repositoryPath)) return;
    setControlBusy(true);
    setProceedStatus("");
    try {
      const result = isTauri && repositoryPath
        ? await invoke<ControlAssessment>("assess_comparison_controls", { repositoryPath, runAId: runA.runId, runBId: runB.runId })
        : previewControlAssessment(runA, runB);
      setControlAssessment(result);
      setRiskAcknowledged(result.risks.length === 0);
    } finally {
      setControlBusy(false);
    }
  }

  const canProceed = Boolean(controlAssessment?.commonShots.length && (controlAssessment.risks.length === 0 || riskAcknowledged));

  function beginPan(event: ReactPointerEvent<HTMLDivElement>) {
    if (event.button !== 0 || zoom <= 1) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { x: event.clientX, y: event.clientY, panX: pan.x, panY: pan.y };
  }

  function movePan(event: ReactPointerEvent<HTMLDivElement>) {
    if (!drag.current) return;
    setPan({ x: drag.current.panX + event.clientX - drag.current.x, y: drag.current.panY + event.clientY - drag.current.y });
  }

  function endPan(event: ReactPointerEvent<HTMLDivElement>) {
    drag.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
  }

  function changeShot(offset: number) {
    if (!controlAssessment?.commonShots.length) return;
    const current = Math.max(0, controlAssessment.commonShots.indexOf(selectedShot));
    const next = (current + offset + controlAssessment.commonShots.length) % controlAssessment.commonShots.length;
    setSelectedShot(controlAssessment.commonShots[next]);
  }

  function updateJudgment(patch: Partial<EditableShotJudgment>) {
    if (!selectedShot) return;
    setJudgments((current) => ({ ...current, [selectedShot]: { result: current[selectedShot]?.result ?? "", reason: current[selectedShot]?.reason ?? "", ...patch } }));
    setDraftStatus("当前机位有尚未保存的修改");
  }

  async function saveCurrentJudgment() {
    if (!controlAssessment || !runA || !runB || !selectedShot) return;
    const current = judgments[selectedShot];
    if (!current?.result || !current.reason.trim()) return;
    const complete = completeJudgments(judgments);
    setDraftBusy(true);
    setDraftStatus(`正在保存机位 ${selectedShot}…`);
    try {
      let draft: ComparisonDraft;
      if (isTauri && repositoryPath) {
        draft = await invoke<ComparisonDraft>("save_comparison_draft", {
          repositoryPath, runAId: runA.runId, runBId: runB.runId,
          riskAcknowledged: controlAssessment.risks.length > 0 ? riskAcknowledged : false,
          shotJudgments: complete,
          overallNotes: savedOverallNotes,
          improvementRequirements: savedImprovementRequirements,
        });
      } else {
        draft = { ...previewDraft(runA.runId, runB.runId, controlAssessment.commonShots), riskAcknowledged, updatedAt: new Date().toISOString(), shotJudgments: complete, overallNotes: savedOverallNotes, improvementRequirements: savedImprovementRequirements };
        window.localStorage.setItem(previewDraftKey(runA.runId, runB.runId), JSON.stringify(draft));
      }
      setJudgments((editing) => ({ ...editing, ...draft.shotJudgments }));
      setSavedJudgments(draft.shotJudgments);
      setDraftUpdatedAt(draft.updatedAt);
      setDraftStatus(`机位 ${selectedShot} 已保存到本机草稿 · ${formatDraftTime(draft.updatedAt)}`);
      const currentIndex = controlAssessment.commonShots.indexOf(selectedShot);
      const ordered = [...controlAssessment.commonShots.slice(currentIndex + 1), ...controlAssessment.commonShots.slice(0, currentIndex + 1)];
      const next = ordered.find((shot) => !draft.shotJudgments[shot]);
      if (next) setSelectedShot(next);
    } catch (error) {
      setDraftStatus(`保存失败：${String(error)}`);
    } finally {
      setDraftBusy(false);
    }
  }

  async function saveGroupSummary() {
    if (!controlAssessment || !runA || !runB) return;
    const complete = completeJudgments(judgments);
    setDraftBusy(true);
    setDraftStatus("正在保存整组汇总…");
    try {
      let draft: ComparisonDraft;
      if (isTauri && repositoryPath) {
        draft = await invoke<ComparisonDraft>("save_comparison_draft", {
          repositoryPath, runAId: runA.runId, runBId: runB.runId,
          riskAcknowledged: controlAssessment.risks.length > 0 ? riskAcknowledged : false,
          shotJudgments: complete, overallNotes, improvementRequirements,
        });
      } else {
        draft = { ...previewDraft(runA.runId, runB.runId, controlAssessment.commonShots), riskAcknowledged, updatedAt: new Date().toISOString(), shotJudgments: complete, overallNotes: overallNotes.trim(), improvementRequirements: improvementRequirements.trim() };
        window.localStorage.setItem(previewDraftKey(runA.runId, runB.runId), JSON.stringify(draft));
      }
      setSavedJudgments(draft.shotJudgments);
      setOverallNotes(draft.overallNotes);
      setSavedOverallNotes(draft.overallNotes);
      setImprovementRequirements(draft.improvementRequirements);
      setSavedImprovementRequirements(draft.improvementRequirements);
      setDraftUpdatedAt(draft.updatedAt);
      setDraftStatus(`整组汇总已保存到本机草稿 · ${formatDraftTime(draft.updatedAt)}`);
    } catch (error) {
      setDraftStatus(`保存失败：${String(error)}`);
    } finally {
      setDraftBusy(false);
    }
  }

  const judgmentEditsDirty = controlAssessment ? judgmentsAreDirty(controlAssessment.commonShots, judgments, savedJudgments) : false;
  const summaryEditsDirty = overallNotes.trim() !== savedOverallNotes || improvementRequirements.trim() !== savedImprovementRequirements;
  const allCommonShotsSaved = Boolean(controlAssessment?.commonShots.length && controlAssessment.commonShots.every((shot) => savedJudgments[shot]));
  const formalReady = Boolean(controlAssessment && runA && runB && allCommonShotsSaved && !judgmentEditsDirty && !summaryEditsDirty && (controlAssessment.risks.length === 0 || riskAcknowledged));

  async function openFormalComparison() {
    if (!selectedComparisonId || (isTauri && !repositoryPath)) return;
    setFormalBusy(true);
    setFormalStatus(`正在打开 ${selectedComparisonId}…`);
    try {
      const detail = isTauri && repositoryPath
        ? await invoke<FormalComparisonDetail>("read_formal_comparison", { repositoryPath, comparisonId: selectedComparisonId })
        : previewFormalComparison(runA?.runId ?? "RUN-20260818-001", runB?.runId ?? "RUN-20260825-001", savedJudgments, savedOverallNotes, savedImprovementRequirements);
      setFormalDetail(detail);
      setFormalStatus(`已重新打开 ${detail.document.comparison_id}`);
    } catch (error) {
      setFormalStatus(`重新打开失败：${normalizeError(error)}`);
    } finally {
      setFormalBusy(false);
    }
  }

  async function saveFormalComparison() {
    if (!controlAssessment || !runA || !runB || !formalReady || (isTauri && !repositoryPath)) return;
    setFormalBusy(true);
    setFormalStatus("正在创建不可变正式 Comparison 并执行仓库校验…");
    try {
      const detail = isTauri && repositoryPath
        ? await invoke<FormalComparisonDetail>("save_formal_comparison", {
            repositoryPath,
            runAId: runA.runId,
            runBId: runB.runId,
            riskAcknowledged: controlAssessment.risks.length > 0 ? riskAcknowledged : false,
            shotJudgments: savedJudgments,
            overallNotes: savedOverallNotes,
            improvementRequirements: savedImprovementRequirements,
          })
        : previewFormalComparison(runA.runId, runB.runId, savedJudgments, savedOverallNotes, savedImprovementRequirements);
      setFormalDetail(detail);
      setSelectedComparisonId(detail.document.comparison_id);
      if (isTauri && repositoryPath) {
        const items = await invoke<FormalComparisonSummary[]>("list_formal_comparisons", { repositoryPath, runAId: runA.runId, runBId: runB.runId });
        setFormalComparisons(items);
      } else {
        setFormalComparisons([{ comparisonId: detail.document.comparison_id, status: "completed", createdAt: detail.document.created_at.slice(0, 10), runIds: [runA.runId, runB.runId], preferredRun: detail.document.summary.preferred_run, riskState: detail.document.control_assessment.state, path: detail.path.replace(/\/comparison\.json$/, "") }]);
      }
      setFormalStatus(`已创建 ${detail.document.comparison_id}；未执行 Git 暂存或提交`);
    } catch (error) {
      setFormalStatus(`正式保存失败：${normalizeError(error)}`);
    } finally {
      setFormalBusy(false);
    }
  }

  return <section className="compare-workspace" aria-label="A/B 版本和 Run 选择">
    <header className="compare-context">
      <div><span>01 · 明确两侧对象</span><h2>选择同一家族的版本与 Run</h2><p>默认优先代表 Run，否则使用该版本最近一次 Run；两侧都可以随时替换。</p></div>
      <label><span>Prompt / Skill 家族</span><UnifiedSelect value={family?.promptId ?? ""} onChange={(event) => setFamilyId(event.target.value)}>{families.map((item) => <option key={item.promptId} value={item.promptId}>{item.displayName || item.titleZhCn} · {item.promptId}</option>)}</UnifiedSelect></label>
      <Button icon={<ArrowSwapRegular />} onClick={swapSides} disabled={!versionA || !versionB}>交换 A / B</Button>
    </header>

    <div className="compare-side-grid">
      <CompareSide
        side="a" family={family} version={versionA} run={runA} preview={previews.a}
        versionId={versionAId} runId={runAId}
        onVersionChange={setVersionAId} onRunChange={setRunAId}
      />
      <CompareSide
        side="b" family={family} version={versionB} run={runB} preview={previews.b}
        versionId={versionBId} runId={runBId}
        onVersionChange={setVersionBId} onRunChange={setRunBId}
      />
    </div>

    {controlAssessment && <section className={`comparison-control-panel ${controlAssessment.risks.length ? "has-risks" : "controlled"}`} aria-label="A/B 受控性检查">
      <header><div>{controlAssessment.risks.length ? <WarningRegular /> : <ShieldCheckmarkRegular />}</div><span><p>02 · 受控性检查</p><h3>{controlAssessment.risks.length ? `发现 ${controlAssessment.risks.length} 项非受控差异` : "两组关键条件一致"}</h3><small>风险提示不代表质量评分，也不会替你决定哪一版更好。</small></span><strong>{controlAssessment.commonShots.length} 个共同机位</strong></header>
      <div className="comparison-control-matrix">
        <ControlRow label="Case" a={controlAssessment.runs.a.caseReference} b={controlAssessment.runs.b.caseReference} />
        <ControlRow label="思考模型" a={controlAssessment.runs.a.reasoningModel || "未填写"} b={controlAssessment.runs.b.reasoningModel || "未填写"} />
        <ControlRow label="生图平台" a={controlAssessment.runs.a.imagePlatform || "未填写"} b={controlAssessment.runs.b.imagePlatform || "未填写"} />
        <ControlRow label="生图模型" a={controlAssessment.runs.a.imageModel || "未填写"} b={controlAssessment.runs.b.imageModel || "未填写"} />
        <ControlRow label="覆盖率" a={`${Math.round(controlAssessment.runs.a.coverage * 100)}%`} b={`${Math.round(controlAssessment.runs.b.coverage * 100)}%`} />
      </div>
      <div className="comparison-shot-overlap"><span><b>共同机位</b>{controlAssessment.commonShots.map((shot) => <i key={shot}>{shot}</i>)}</span>{controlAssessment.nonComparableShots.length > 0 && <span className="non-comparable"><b>单侧机位</b>{controlAssessment.nonComparableShots.map((item) => <i key={item.shot} title={item.reason}>{item.shot}</i>)}</span>}</div>
      {controlAssessment.risks.length > 0 && <div className="comparison-risk-list">{controlAssessment.risks.map((risk) => <div key={risk.code}><WarningRegular /><span><b>{riskLabel(risk.code)}</b><small>{risk.message}</small></span></div>)}</div>}
      {controlAssessment.risks.length > 0 && <Checkbox checked={riskAcknowledged} onChange={(_, data) => { setRiskAcknowledged(data.checked === true); setProceedStatus(""); }} label="我已看过以上差异，仍要继续比较共同机位" />}
    </section>}

    <footer className={issues.length ? "compare-selection-status warning" : "compare-selection-status ready"}>
      <div>{issues.length ? <WarningRegular /> : <CheckmarkCircleRegular />}<span><b>{issues.length ? "还不能进入逐机位对比" : "A/B 对象已明确"}</b><small>{issues.length ? issues.join("；") : `${runA?.runId} ↔ ${runB?.runId}`}</small></span></div>
      <div className="compare-stable-pair">
        <code>{versionA && family ? stableReference(family, versionA) : "A：待选择"}</code>
        <ArrowSwapRegular />
        <code>{versionB && family ? stableReference(family, versionB) : "B：待选择"}</code>
      </div>
      <Button appearance="primary" disabled={issues.length > 0 || controlBusy || Boolean(controlAssessment && !canProceed)} onClick={() => {
        if (!controlAssessment) void assessControls();
        else { setProceedStatus("风险确认已满足；已进入逐机位大图对比。"); setComparisonMode(true); }
      }}>{controlBusy ? <><Spinner size="tiny" /> 正在检查</> : !controlAssessment ? "运行受控性检查" : !controlAssessment.commonShots.length ? "没有共同机位" : canProceed ? "进入逐机位对比" : "确认风险后继续"}</Button>
      {proceedStatus && <p className="compare-proceed-status">{proceedStatus}</p>}
    </footer>

    {!comparisonMode && family && versionA && versionB && <ComparisonContentDiffPanel family={family} versionA={versionA} versionB={versionB} repositoryPath={repositoryPath} isTauri={isTauri} />}

    {comparisonMode && controlAssessment && <section className="shot-comparison-panel" aria-label="逐机位左右大图对比" ref={comparisonSection}>
      <header>
        <div><span>03 · 逐机位大图</span><h2>机位 {selectedShot} 左右对比</h2><p>{shotImageStatus}</p></div>
        <div className="shot-comparison-tools">
          <Button appearance="subtle" icon={<ZoomOutRegular />} aria-label="同步缩小" onClick={() => setZoom((value) => Math.max(1, Math.round((value - .25) * 100) / 100))} />
          <b>{Math.round(zoom * 100)}%</b>
          <Button appearance="subtle" icon={<ArrowResetRegular />} aria-label="复位两侧视图" onClick={() => { setZoom(1); setPan({ x: 0, y: 0 }); }} />
          <Button appearance="subtle" icon={<ZoomInRegular />} aria-label="同步放大" onClick={() => setZoom((value) => Math.min(4, Math.round((value + .25) * 100) / 100))} />
          <Button appearance="subtle" icon={<DismissRegular />} aria-label="退出逐机位对比" onClick={() => setComparisonMode(false)} />
        </div>
      </header>
      <nav className="shot-switcher" aria-label="共同机位快速切换">
        <Button appearance="subtle" icon={<ArrowLeftRegular />} aria-label="上一个共同机位" onClick={() => changeShot(-1)} />
        <div>{controlAssessment.commonShots.map((shot) => <button key={shot} className={shot === selectedShot ? "active" : ""} aria-pressed={shot === selectedShot} onClick={() => setSelectedShot(shot)}>{shot}</button>)}</div>
        <Button appearance="subtle" icon={<ArrowRightRegular />} aria-label="下一个共同机位" onClick={() => changeShot(1)} />
      </nav>
      <div className={`shot-comparison-grid${zoom > 1 ? " zoomed" : ""}`}>
        <ComparisonImageSide side="A" runId={runA?.runId ?? ""} source={shotImages.a} busy={shotImageBusy} zoom={zoom} pan={pan} onPointerDown={beginPan} onPointerMove={movePan} onPointerUp={endPan} onReset={() => { setZoom(1); setPan({ x: 0, y: 0 }); }} onWheel={(delta) => setZoom((value) => Math.min(4, Math.max(1, value + (delta < 0 ? .15 : -.15))))} />
        <ComparisonImageSide side="B" runId={runB?.runId ?? ""} source={shotImages.b} busy={shotImageBusy} zoom={zoom} pan={pan} onPointerDown={beginPan} onPointerMove={movePan} onPointerUp={endPan} onReset={() => { setZoom(1); setPan({ x: 0, y: 0 }); }} onWheel={(delta) => setZoom((value) => Math.min(4, Math.max(1, value + (delta < 0 ? .15 : -.15))))} />
      </div>
      <ShotJudgmentEditor
        shot={selectedShot}
        value={judgments[selectedShot]}
        savedValue={savedJudgments[selectedShot]}
        commonShots={controlAssessment.commonShots}
        savedJudgments={savedJudgments}
        busy={draftBusy}
        status={draftStatus}
        updatedAt={draftUpdatedAt}
        onResult={(result) => updateJudgment({ result })}
        onReason={(reason) => updateJudgment({ reason })}
        onSave={() => void saveCurrentJudgment()}
      />
      <ComparisonSummaryPanel
        commonShots={controlAssessment.commonShots}
        savedJudgments={savedJudgments}
        overallNotes={overallNotes}
        improvementRequirements={improvementRequirements}
        dirty={overallNotes.trim() !== savedOverallNotes || improvementRequirements.trim() !== savedImprovementRequirements}
        busy={draftBusy}
        status={draftStatus}
        onOverallNotes={(value) => { setOverallNotes(value); setDraftStatus("整组汇总有尚未保存的修改"); }}
        onImprovementRequirements={(value) => { setImprovementRequirements(value); setDraftStatus("整组汇总有尚未保存的修改"); }}
        onSelectShot={setSelectedShot}
        onSave={() => void saveGroupSummary()}
      />
      {family && versionA && versionB && <ComparisonContentDiffPanel family={family} versionA={versionA} versionB={versionB} repositoryPath={repositoryPath} isTauri={isTauri} />}
      <FormalComparisonPanel
        commonShots={controlAssessment.commonShots}
        savedJudgments={savedJudgments}
        judgmentEditsDirty={judgmentEditsDirty}
        summaryEditsDirty={summaryEditsDirty}
        ready={formalReady}
        busy={formalBusy}
        status={formalStatus}
        items={formalComparisons}
        selectedId={selectedComparisonId}
        detail={formalDetail}
        onSelectedId={(value) => { setSelectedComparisonId(value); setFormalDetail(null); }}
        onOpen={() => void openFormalComparison()}
        onSave={() => void saveFormalComparison()}
      />
      <footer><span>滚轮或按钮同步缩放 · 放大后拖动任一侧，两侧同步平移 · 切换机位自动复位</span><strong>只展示共同机位，不把缺图当作质量差异</strong></footer>
    </section>}
  </section>;
}

function FormalComparisonPanel({ commonShots, savedJudgments, judgmentEditsDirty, summaryEditsDirty, ready, busy, status, items, selectedId, detail, onSelectedId, onOpen, onSave }: {
  commonShots: string[]; savedJudgments: Record<string, ShotJudgment>; judgmentEditsDirty: boolean; summaryEditsDirty: boolean;
  ready: boolean; busy: boolean; status: string; items: FormalComparisonSummary[]; selectedId: string; detail: FormalComparisonDetail | null;
  onSelectedId: (value: string) => void; onOpen: () => void; onSave: () => void;
}) {
  const missing = commonShots.filter((shot) => !savedJudgments[shot]);
  const blocker = missing.length ? `还有 ${missing.length} 个共同机位未保存判断` : judgmentEditsDirty ? "逐机位判断存在未保存修改" : summaryEditsDirty ? "整组备注存在未保存修改" : "证据已完整，可以创建正式记录";
  const document = detail?.document;
  return <section className="formal-comparison-panel" aria-label="正式 Comparison 保存与重新打开">
    <header><div><span>07 · 正式记录</span><h3>保存并重新打开 Comparison</h3><p>正式记录使用稳定 ID 写入仓库；保存器会校验关联 Run、风险快照和全部共同机位，不执行 Git。</p></div><strong className={ready ? "ready" : "pending"}>{ready ? "可正式保存" : "证据未就绪"}</strong></header>
    <div className="formal-comparison-actions">
      <div><b>当前证据</b><span>{commonShots.length - missing.length}/{commonShots.length} 机位已保存 · {blocker}</span></div>
      <Button appearance="primary" disabled={busy || !ready} onClick={onSave}>{busy ? <><Spinner size="tiny" /> 处理中</> : "保存为新的正式 Comparison"}</Button>
    </div>
    <div className="formal-comparison-history">
      <label><span>这组 Run 的历史记录</span><UnifiedSelect value={selectedId} disabled={!items.length || busy} onChange={(event) => onSelectedId(event.target.value)}>{items.length ? items.map((item) => <option key={item.comparisonId} value={item.comparisonId}>{item.comparisonId} · {item.status === "completed" ? "已完成" : "草稿"} · {item.createdAt}</option>) : <option value="">暂无正式记录</option>}</UnifiedSelect></label>
      <Button disabled={!selectedId || busy} onClick={onOpen}>重新打开所选记录</Button>
      <span>{status}</span>
    </div>
    {document && <div className="formal-comparison-detail">
      <header><div><span>已打开</span><h4>{document.comparison_id}</h4><code>{detail?.path}</code></div><strong>{document.control_assessment.state === "controlled" ? "受控" : "风险已确认"}</strong></header>
      <dl><div><dt>A Run</dt><dd>{document.runs.a.run_id}</dd></div><div><dt>B Run</dt><dd>{document.runs.b.run_id}</dd></div><div><dt>共同机位</dt><dd>{document.common_shots.join("、")}</dd></div><div><dt>结论计数</dt><dd>A {document.summary.counts.a_better} / B {document.summary.counts.b_better} / 相当 {document.summary.counts.equal}</dd></div></dl>
      {document.control_assessment.risks.length > 0 && <div className="formal-risk-snapshot">{document.control_assessment.risks.map((risk) => <span key={risk.code}><WarningRegular />{riskLabel(risk.code)}</span>)}</div>}
      <div className="formal-shot-results">{document.common_shots.map((shot) => <article key={shot}><b>{shot}</b><span>{judgmentLabel(document.shot_judgments[shot]?.result)}</span><p>{document.shot_judgments[shot]?.reason ?? "未登记原因"}</p></article>)}</div>
      <div className="formal-summary-text"><article><b>整组总体备注</b><p>{document.summary.overall_notes || "未填写"}</p></article><article><b>下一版改进要求</b><p>{document.summary.improvement_requirements || "未填写"}</p></article></div>
    </div>}
  </section>;
}

function ComparisonSummaryPanel({ commonShots, savedJudgments, overallNotes, improvementRequirements, dirty, busy, status, onOverallNotes, onImprovementRequirements, onSelectShot, onSave }: {
  commonShots: string[]; savedJudgments: Record<string, ShotJudgment>; overallNotes: string; improvementRequirements: string; dirty: boolean; busy: boolean; status: string;
  onOverallNotes: (value: string) => void; onImprovementRequirements: (value: string) => void; onSelectShot: (shot: string) => void; onSave: () => void;
}) {
  const counts = summaryCounts(savedJudgments);
  const reviewed = Object.keys(savedJudgments).length;
  const unreviewed = commonShots.filter((shot) => !savedJudgments[shot]);
  const evidence = reviewed === 0 ? "尚无已保存判断" : counts.a > counts.b ? `已评机位中 A 暂领先 ${counts.a} : ${counts.b}` : counts.b > counts.a ? `已评机位中 B 暂领先 ${counts.b} : ${counts.a}` : `已评机位中 A/B 计数持平 ${counts.a} : ${counts.b}`;
  return <section className="comparison-summary-panel" aria-label="整组对比汇总">
    <header><div><span>05 · 整组汇总</span><h3>{evidence}</h3><p>这里只汇总已保存证据，不自动决定推荐版本，也不自动生成下一版建议。</p></div><strong>{reviewed}/{commonShots.length} 已评</strong></header>
    <div className="summary-evidence-grid">
      <article className="a"><span>A 更好</span><b>{counts.a}</b></article><article><span>相当</span><b>{counts.equal}</b></article><article className="b"><span>B 更好</span><b>{counts.b}</b></article><article className="pending"><span>未评</span><b>{unreviewed.length}</b></article>
    </div>
    <div className="summary-coverage"><span style={{ width: `${commonShots.length ? reviewed / commonShots.length * 100 : 0}%` }} /></div>
    {unreviewed.length > 0 && <div className="summary-unreviewed"><b>未评机位</b>{unreviewed.map((shot) => <button key={shot} onClick={() => onSelectShot(shot)}>{shot}</button>)}</div>}
    <div className="summary-writing">
      <label><span>整组总体备注</span><Textarea value={overallNotes} maxLength={10000} resize="vertical" placeholder="自由记录整组视觉表现、风险背景和你的总体判断。" onChange={(_, data) => onOverallNotes(data.value)} /></label>
      <label><span>下一版改进要求</span><Textarea value={improvementRequirements} maxLength={10000} resize="vertical" placeholder="由你填写需要保留、修正或继续验证的事项；软件不会自动补写。" onChange={(_, data) => onImprovementRequirements(data.value)} /></label>
    </div>
    <footer><span className={dirty ? "dirty" : "saved"}>{status}</span><Button appearance="primary" disabled={busy || !dirty} onClick={onSave}>{busy ? <><Spinner size="tiny" /> 保存中</> : "保存整组汇总"}</Button></footer>
  </section>;
}

function ShotJudgmentEditor({ shot, value, savedValue, commonShots, savedJudgments, busy, status, updatedAt, onResult, onReason, onSave }: {
  shot: string; value?: EditableShotJudgment; savedValue?: ShotJudgment; commonShots: string[]; savedJudgments: Record<string, ShotJudgment>;
  busy: boolean; status: string; updatedAt: string | null;
  onResult: (result: JudgmentResult) => void; onReason: (reason: string) => void; onSave: () => void;
}) {
  const counts = { a: 0, b: 0, equal: 0 };
  Object.values(savedJudgments).forEach((item) => { if (item.result === "a_better") counts.a += 1; else if (item.result === "b_better") counts.b += 1; else counts.equal += 1; });
  const complete = Boolean(value?.result && value.reason.trim());
  const dirty = (value?.result ?? "") !== (savedValue?.result ?? "") || (value?.reason ?? "").trim() !== (savedValue?.reason ?? "").trim();
  return <section className="shot-judgment-editor" aria-label={`机位 ${shot} 人工判断`}>
    <div className="shot-judgment-main">
      <header><div><span>04 · 人工判断</span><h3>机位 {shot}：哪一侧更好？</h3><p>只根据当前机位的视觉证据判断，并用一句话记录原因。</p></div><b>{savedValue ? "已保存" : "未评"}</b></header>
      <div className="judgment-choice" role="group" aria-label={`机位 ${shot} 胜负`}>
        <button className={value?.result === "a_better" ? "active a" : ""} aria-pressed={value?.result === "a_better"} onClick={() => onResult("a_better")}>A 更好</button>
        <button className={value?.result === "equal" ? "active equal" : ""} aria-pressed={value?.result === "equal"} onClick={() => onResult("equal")}>相当</button>
        <button className={value?.result === "b_better" ? "active b" : ""} aria-pressed={value?.result === "b_better"} onClick={() => onResult("b_better")}>B 更好</button>
      </div>
      <label className="judgment-reason"><span>一句原因</span><Input value={value?.reason ?? ""} maxLength={2000} placeholder="例如：B 的裤型轮廓更准确，侧缝也更自然。" onChange={(_, data) => onReason(data.value)} /></label>
      <div className="judgment-save-row"><span className={dirty ? "dirty" : "saved"}>{status}</span><Button appearance="primary" disabled={busy || !complete || !dirty} onClick={onSave}>{busy ? <><Spinner size="tiny" /> 保存中</> : "保存并到下一机位"}</Button></div>
    </div>
    <aside className="judgment-progress"><span>本机草稿进度</span><strong>{Object.keys(savedJudgments).length}<small> / {commonShots.length}</small></strong><div><i className="a">A {counts.a}</i><i>相当 {counts.equal}</i><i className="b">B {counts.b}</i></div><p>{updatedAt ? `上次保存 ${formatDraftTime(updatedAt)}` : "正式 Comparison 尚未创建"}</p></aside>
  </section>;
}

function ComparisonImageSide({ side, runId, source, busy, zoom, pan, onPointerDown, onPointerMove, onPointerUp, onReset, onWheel }: {
  side: "A" | "B"; runId: string; source: string | null; busy: boolean; zoom: number; pan: { x: number; y: number };
  onPointerDown: (event: ReactPointerEvent<HTMLDivElement>) => void;
  onPointerMove: (event: ReactPointerEvent<HTMLDivElement>) => void;
  onPointerUp: (event: ReactPointerEvent<HTMLDivElement>) => void;
  onReset: () => void;
  onWheel: (delta: number) => void;
}) {
  return <article className={`shot-comparison-side ${side.toLowerCase()}`}>
    <header><strong>{side}</strong><span>{runId}</span></header>
    <div className="shot-comparison-canvas" onPointerDown={onPointerDown} onPointerMove={onPointerMove} onPointerUp={onPointerUp} onPointerCancel={onPointerUp} onDoubleClick={onReset} onWheel={(event) => { event.preventDefault(); onWheel(event.deltaY); }}>
      {source ? <img src={source} alt={`${side} 侧当前机位`} draggable={false} style={{ transform: `translate(${pan.x}px,${pan.y}px) scale(${zoom})` }} /> : <div className="shot-comparison-placeholder">{busy ? <Spinner size="small" label="读取图像" /> : <><ImageMultipleRegular /><span>该侧图像不可用</span></>}</div>}
    </div>
  </article>;
}

function ControlRow({ label, a, b }: { label: string; a: string; b: string }) {
  const same = a === b;
  return <div><b>{label}</b><span>{a}</span><i className={same ? "same" : "different"}>{same ? "相同" : "不同"}</i><span>{b}</span></div>;
}

function CompareSide({ side, family, version, run, preview, versionId, runId, onVersionChange, onRunChange }: {
  side: Side;
  family: FamilyIndex | undefined;
  version: VersionIndex | null;
  run: RunIndex | null;
  preview: string | null;
  versionId: string;
  runId: string;
  onVersionChange: (value: string) => void;
  onRunChange: (value: string) => void;
}) {
  const label = side.toUpperCase();
  return <article className={`compare-side ${side}`}>
    <header><strong>{label}</strong><div><p>{version?.contentType === "skill" ? "SKILL 版本" : "PROMPT 版本"}</p><h3>{version?.displayName ?? version?.titleZhCn ?? "选择版本"}</h3></div><span>{version?.satisfactionGrade ?? "未评级"}</span></header>
    <div className="compare-side-selects">
      <label><span>{label} 版本</span><UnifiedSelect aria-label={`${label} 版本`} value={versionId} onChange={(event) => onVersionChange(event.target.value)}>{family?.versions.slice().reverse().map((item) => <option key={item.version} value={item.version}>{item.version} · {item.displayName ?? item.titleZhCn ?? item.contentType}{item.runs.length ? ` · ${item.runs.length} Run` : " · 无 Run"}</option>)}</UnifiedSelect></label>
      <label><span>{label} Run</span><UnifiedSelect aria-label={`${label} Run`} value={runId} disabled={!version?.runs.length} onChange={(event) => onRunChange(event.target.value)}>{version?.runs.length ? version.runs.slice().reverse().map((item) => <option key={item.runId} value={item.runId}>{item.runId}{item.runId === version.representativeRun ? " · 代表结果" : ""}</option>) : <option value="">该版本没有 Run</option>}</UnifiedSelect></label>
    </div>
    <div className="compare-side-media">
      {preview ? <img src={preview} alt={`${label} 侧 ${run?.runId} 九宫格`} /> : <ComparisonNineGrid side={side} />}
      <span><ImageMultipleRegular /> {run?.contactSheet ? "九宫格组合图" : "等待九宫格"}</span>
    </div>
    <dl>
      <div><dt>版本引用</dt><dd>{version && family ? stableReference(family, version) : "未选择"}</dd></div>
      <div><dt>Run</dt><dd>{run?.runId ?? "无"}</dd></div>
      <div><dt>Case</dt><dd>{run?.caseReference ?? "未登记"}</dd></div>
      <div><dt>覆盖率</dt><dd>{typeof run?.coverage === "number" ? `${Math.round(run.coverage * 100)}%` : "待读取"}</dd></div>
    </dl>
  </article>;
}

function ComparisonNineGrid({ side }: { side: Side }) {
  return <div className={`comparison-nine-grid ${side}`} aria-hidden="true">{Array.from({ length: 9 }, (_, index) => <i key={index}><b>{String(index + 1).padStart(2, "0")}</b><span>{side.toUpperCase()}</span></i>)}</div>;
}

function chooseVersionPair(family: FamilyIndex | undefined, preferred: string | null) {
  if (!family?.versions.length) return { a: "", b: "" };
  const b = family.versions.find((item) => item.version === preferred)
    ?? family.versions.find((item) => item.version === family.latestDraft)
    ?? [...family.versions].reverse().find((item) => item.runs.length)
    ?? family.versions[family.versions.length - 1];
  const parent = b.parentVersion ? family.versions.find((item) => item.version === b.parentVersion && item.runs.length) : null;
  const earlier = [...family.versions].reverse().find((item) => item.version !== b.version && item.runs.length);
  const a = parent ?? earlier ?? family.versions.find((item) => item.version !== b.version) ?? b;
  return { a: a.version, b: b.version };
}

function chooseDefaultRun(version: VersionIndex | null | undefined) {
  if (!version?.runs.length) return null;
  const representative = version.representativeRun ? version.runs.find((item) => item.runId === version.representativeRun) : null;
  if (representative) return representative;
  const sorted = [...version.runs].sort((left, right) => left.createdAt.localeCompare(right.createdAt) || left.runId.localeCompare(right.runId));
  return sorted[sorted.length - 1] ?? null;
}

function imageCatalog(detail: RunShotDetail) {
  return Object.fromEntries(detail.shots.filter((item): item is { shot: string; image: string } => Boolean(item.image)).map((item) => [item.shot, item.image]));
}

function previewComparisonImage(side: "A" | "B", shot: string) {
  const accent = side === "A" ? "#7469ef" : "#2a9d8f";
  const cloth = side === "A" ? "#242a38" : "#24394a";
  const shift = Number(shot) * 9;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="900" height="1200" viewBox="0 0 900 1200"><defs><linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#f2f1ed"/><stop offset="1" stop-color="#d9d9d4"/></linearGradient></defs><rect width="900" height="1200" fill="url(#bg)"/><ellipse cx="450" cy="1110" rx="250" ry="40" fill="#1d2230" opacity=".12"/><circle cx="${450 + shift / 3}" cy="235" r="92" fill="#d8af94"/><path d="M340 340 Q450 292 560 340 L610 650 Q535 710 450 700 Q365 710 290 650Z" fill="#e9e6dd"/><path d="M315 625 Q450 675 585 625 L655 1080 L505 1080 L450 760 L395 1080 L245 1080Z" fill="${cloth}"/><path d="M328 350 L230 650 M572 350 L670 650" stroke="#d8af94" stroke-width="55" stroke-linecap="round"/><circle cx="785" cy="92" r="50" fill="${accent}"/><text x="785" y="109" text-anchor="middle" fill="white" font-family="Segoe UI,Arial" font-size="46" font-weight="700">${side}</text><text x="52" y="108" fill="#303445" font-family="Segoe UI,Arial" font-size="42" font-weight="700">机位 ${shot}</text><text x="52" y="155" fill="#74798a" font-family="Segoe UI,Arial" font-size="24">界面流程预览</text></svg>`;
  return `data:image/svg+xml;charset=UTF-8,${encodeURIComponent(svg)}`;
}

function previewDraft(runAId: string, runBId: string, commonShots: string[]): ComparisonDraft {
  return { schemaVersion: 1, repositoryId: "FR-META-PROMPT", runAId, runBId, commonShots, riskAcknowledged: false, updatedAt: null, shotJudgments: {}, overallNotes: "", improvementRequirements: "" };
}

function completeJudgments(judgments: Record<string, EditableShotJudgment>) {
  const complete: Record<string, ShotJudgment> = {};
  Object.entries(judgments).forEach(([shot, item]) => {
    if (item.result && item.reason.trim()) complete[shot] = { result: item.result, reason: item.reason.trim() };
  });
  return complete;
}

function summaryCounts(judgments: Record<string, ShotJudgment>) {
  const counts = { a: 0, b: 0, equal: 0 };
  Object.values(judgments).forEach((item) => { if (item.result === "a_better") counts.a += 1; else if (item.result === "b_better") counts.b += 1; else counts.equal += 1; });
  return counts;
}

function judgmentsAreDirty(commonShots: string[], editing: Record<string, EditableShotJudgment>, saved: Record<string, ShotJudgment>) {
  return commonShots.some((shot) => (editing[shot]?.result ?? "") !== (saved[shot]?.result ?? "") || (editing[shot]?.reason ?? "").trim() !== (saved[shot]?.reason ?? "").trim());
}

function previewDraftKey(runAId: string, runBId: string) {
  return `yuancipu-comparison-draft:${runAId}:${runBId}`;
}

function previewFormalComparison(runAId: string, runBId: string, judgments: Record<string, ShotJudgment>, overallNotes: string, improvementRequirements: string): FormalComparisonDetail {
  const now = new Date().toISOString();
  const counts = summaryCounts(judgments);
  const id = `CMP-${now.slice(0, 10).replace(/-/g, "")}-001`;
  const preferred = counts.a > counts.b ? runAId : counts.b > counts.a ? runBId : null;
  return {
    path: `evaluations/comparisons/${id}/comparison.json`,
    document: {
      comparison_id: id,
      status: "completed",
      created_at: now,
      updated_at: now,
      runs: { a: { run_id: runAId, prompt_reference: "MP-PREVIEW@1.0.0#zh-CN" }, b: { run_id: runBId, prompt_reference: "MP-PREVIEW@2.0.0#zh-CN" } },
      common_shots: Object.keys(judgments).sort(),
      control_assessment: { state: "risk_acknowledged", acknowledged: true, risks: [{ code: "different_case", message: "浏览器流程预览" }] },
      shot_judgments: judgments,
      summary: { counts: { a_better: counts.a, b_better: counts.b, equal: counts.equal, unreviewed: 0 }, preferred_run: preferred, overall_notes: overallNotes, improvement_requirements: improvementRequirements },
    },
  };
}

function formatDraftTime(value: string | null) {
  if (!value) return "尚未保存";
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString("zh-CN", { month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit" });
}

function stableReference(family: FamilyIndex, version: VersionIndex) {
  return `${family.promptId}@${version.version}#${version.contentType === "skill" ? "skill" : "zh-CN"}`;
}

function previewControlAssessment(runA: RunIndex, runB: RunIndex): ControlAssessment {
  const commonShots = ["01", "02", "03", "04"];
  const nonComparableShots = ["05", "06", "07", "08", "09"].map((shot) => ({ shot, reason: `${shot} 仅 B 侧已生成，A 侧缺失` }));
  return {
    state: "has_risks",
    runs: {
      a: { runId: runA.runId, promptReference: runA.promptReference ?? "", caseReference: runA.caseReference ?? "CASE-ECOM-TROUSERS-001@1.0.0", reasoningModel: "gpt5.5", imagePlatform: "runninghub.cn", imageModel: "gpt image 1", coverage: .4444, plannedShots: ["01", "02", "03", "04", "05", "06", "07", "08", "09"], generatedShots: commonShots },
      b: { runId: runB.runId, promptReference: runB.promptReference ?? "", caseReference: runB.caseReference ?? "CASE-ECOM-TROUSERS-005@1.0.0", reasoningModel: "gpt5.5", imagePlatform: "runninghub.cn", imageModel: "gpt image 2", coverage: 1, plannedShots: ["01", "02", "03", "04", "05", "06", "07", "08", "09"], generatedShots: [...commonShots, "05", "06", "07", "08", "09"] },
    },
    commonShots,
    nonComparableShots,
    risks: [
      { code: "different_case", message: "Case 不同：A CASE-ECOM-TROUSERS-001@1.0.0 / B CASE-ECOM-TROUSERS-005@1.0.0" },
      { code: "different_image_model", message: "生图模型不同：A gpt image 1 / B gpt image 2" },
      { code: "different_coverage", message: "覆盖率不同：A 44% / B 100%" },
      { code: "partial_overlap", message: "机位仅部分重合：4 个共同机位，5 个单侧机位" },
    ],
  };
}

function riskLabel(code: string) {
  const labels: Record<string, string> = {
    different_prompt_family: "家族不同",
    different_case: "参考 Case 不同",
    different_reasoning_model: "思考模型不同",
    different_image_platform: "生图平台不同",
    different_image_model: "生图模型不同",
    different_coverage: "覆盖率不同",
    partial_overlap: "机位仅部分重合",
  };
  return labels[code] ?? code;
}

function judgmentLabel(result: JudgmentResult | undefined) {
  return result === "a_better" ? "A 更好" : result === "b_better" ? "B 更好" : result === "equal" ? "相当" : "未评";
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "未知错误";
}
