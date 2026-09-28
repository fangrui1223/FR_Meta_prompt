import { UnifiedSelect } from "./UnifiedSelect";
import { useEffect, useMemo, useRef, useState, type ChangeEvent, type DragEvent as ReactDragEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { Button } from "@fluentui/react-components";
import { ArrowDownRegular, ArrowUpRegular, CheckmarkCircleRegular, DocumentArrowUpRegular, DismissRegular, FolderOpenRegular, ShieldCheckmarkRegular, WarningRegular } from "@fluentui/react-icons";
import type { FamilyIndex } from "../App";
import type { IntakeSourceItem } from "./IntakeWorkspace";
import { explicitIntakeShot, initialIntakeTotal, intakeShotProblems, intakeShots, reconcileIntakeAssignments, reconcileIntakePlan } from "../intakePlan";

export type IntakeDefaults = { reasoningModel: string; imagePlatform: string; imageModel: string };
type RoleAssignment = { roleId: string; displayName: string; saveAsDefault: boolean };
type IntakePromptItem = { id: string; name: string; sourcePath: string; content: string; suggestedShot: string | null; shot?: string };
type IntakeRejectedItem = { name: string; sourcePath: string; reason: string };
type IntakePromptResult = { items: IntakePromptItem[]; rejected: IntakeRejectedItem[]; truncated: boolean };
type IntakePromptConflict = { id: string; existingId: string; incoming: IntakePromptItem };
type BrowserPromptSource = { file: File; relativePath: string };
type ExactCaseMatch = { caseReference: string; title: string; status: string; referenceCount: number; referenceBoard: string | null; signatureVersion: number; signature: string };
type CaseMatchResult = { exactMatches: ExactCaseMatch[]; checkedCases: number; candidateSignatureV1: string; candidateSignatureV2: string };
type VisualRoleEvidence = { roleId: string; currentCount: number; candidateCount: number; matchedCount: number; similarity: number };
type VisualCaseCandidate = { caseReference: string; title: string; referenceBoard: string | null; similarity: number; roleEvidence: VisualRoleEvidence[] };
type VisualCaseMatchResult = { candidates: VisualCaseCandidate[]; checkedCases: number; algorithm: string; threshold: number };
type QuickIntakeResult = {
  runId: string; promptReference: string; caseReference: string | null; createdCase: boolean; runMode: string;
  generatedCount: number; plannedCount: number; contractTotal: number; coverage: number; promptArtifacts: string; contactSheet: string | null;
  inboxPath: string; validationPassed: boolean; evaluationStatus: string; gitStatus: string; sourceFilesPreserved: boolean;
  managementUpdatedAt: string | null; warnings: string[];
};

type Props = {
  family: FamilyIndex;
  versionId: string;
  referenceItems: IntakeSourceItem[];
  generatedItems: IntakeSourceItem[];
  repositoryPath: string | null;
  isTauri: boolean;
  promptLanguage: "zh-CN" | "en-US";
  defaults: IntakeDefaults;
  onDefaultsChange: (defaults: IntakeDefaults) => void;
  onStartNext: () => void;
  onImportBusyChange: (busy: boolean) => void;
};

const defaultRoleOptions = [
  ["identity", "人物身份"], ["product", "商品"], ["styling", "造型"], ["style", "摄影风格"], ["other", "其他参考"], ["custom", "临时新职责…"],
] as const;

export function IntakeConfirmationPanel({ family, versionId, referenceItems, generatedItems, repositoryPath, isTauri, promptLanguage, defaults, onDefaultsChange, onStartNext, onImportBusyChange }: Props) {
  const [persistentRoles, setPersistentRoles] = useState<Array<{ id: string; label: string }>>([]);
  const roleOptions = useMemo(() => {
    const values = new Map<string, string>(defaultRoleOptions.filter(([id]) => id !== "custom"));
    for (const role of persistentRoles) values.set(role.id, role.label);
    return [...values.entries(), ["custom", "临时新职责…"]];
  }, [persistentRoles]);
  useEffect(() => {
    let active = true;
    setPersistentRoles([]);
    if (isTauri && repositoryPath) {
      invoke<{ roles: Array<{ id: string; label: string }> }>("experiment_command", { repositoryPath, action: "list_roles", payload: { promptId: family.promptId } })
        .then((result) => { if (active) setPersistentRoles(result.roles); })
        .catch((reason: unknown) => { if (active) setImportError(`无法读取已保存的参考职责：${String(reason)}`); });
    }
    return () => { active = false; };
  }, [family.promptId, isTauri, repositoryPath]);
  const version = family.versions.find((item) => item.version === versionId);
  const configuredOutputTotal = Number.isInteger(version?.outputCount) && Number(version?.outputCount) >= 1 ? Number(version?.outputCount) : null;
  const [outputTotal, setOutputTotal] = useState(() => initialIntakeTotal(configuredOutputTotal, generatedItems.length));
  const outputPlanValid = Number.isInteger(outputTotal) && outputTotal >= 1 && outputTotal <= 60;
  const shots = useMemo(() => intakeShots(outputTotal), [outputTotal]);
  const singleOutput = shots.length === 1;
  const referenceCount = version?.referenceCount;
  const referenceCountDiffers = referenceCount != null && referenceItems.length !== referenceCount;
  const outputCountDiffers = configuredOutputTotal != null && outputPlanValid && outputTotal !== configuredOutputTotal;
  const [roles, setRoles] = useState<Record<string, RoleAssignment>>({});
  const [shotAssignments, setShotAssignments] = useState<Record<string, string>>({});
  const [plannedShots, setPlannedShots] = useState(shots);
  const manualShotIds = useRef(new Set<string>());
  const previousShots = useRef(shots);
  const targetKey = `${family.promptId}@${versionId}`;
  const previousTarget = useRef(targetKey);
  const [planNotice, setPlanNotice] = useState("");
  const [runName, setRunName] = useState(`测试批次 ${localDate()}`);
  const [generationDate, setGenerationDate] = useState(localDate());
  const [batchCode, setBatchCode] = useState("V01");
  const [retryMode, setRetryMode] = useState("否");
  const [notes, setNotes] = useState("");
  const [language, setLanguage] = useState(promptLanguage);
  const [promptItems, setPromptItems] = useState<IntakePromptItem[]>([]);
  const [promptRejected, setPromptRejected] = useState<IntakeRejectedItem[]>([]);
  const [promptConflicts, setPromptConflicts] = useState<IntakePromptConflict[]>([]);
  const [promptHovering, setPromptHovering] = useState(false);
  const [promptBusy, setPromptBusy] = useState(false);
  const [promptStatus, setPromptStatus] = useState("可上传思考模型输出的 TXT/MD；只读取，不执行。");
  const [caseMatch, setCaseMatch] = useState<CaseMatchResult | null>(null);
  const [caseMatchBusy, setCaseMatchBusy] = useState(false);
  const [caseChoice, setCaseChoice] = useState("");
  const [matchedCaseTarget, setMatchedCaseTarget] = useState("");
  const [caseMatchError, setCaseMatchError] = useState<string | null>(null);
  const [visualMatch, setVisualMatch] = useState<VisualCaseMatchResult | null>(null);
  const [visualMatchBusy, setVisualMatchBusy] = useState(false);
  const [visualMatchError, setVisualMatchError] = useState<string | null>(null);
  const [importBusy, setImportBusy] = useState(false);
  const [importResult, setImportResult] = useState<QuickIntakeResult | null>(null);
  const [importError, setImportError] = useState<string | null>(null);
  const promptFileInput = useRef<HTMLInputElement | null>(null);
  const promptFolderInput = useRef<HTMLInputElement | null>(null);
  const promptDropZone = useRef<HTMLElement | null>(null);
  const generatedSection = useRef<HTMLElement | null>(null);
  const referenceSection = useRef<HTMLElement | null>(null);
  const metadataSection = useRef<HTMLElement | null>(null);
  const caseSection = useRef<HTMLElement | null>(null);
  const caseRequest = useRef(0);

  useEffect(() => {
    if (previousTarget.current !== targetKey) {
      previousTarget.current = targetKey;
      const total = initialIntakeTotal(configuredOutputTotal, generatedItems.length);
      const nextShots = intakeShots(total);
      previousShots.current = nextShots;
      setOutputTotal(total); setPlannedShots(nextShots);
      setImportResult(null); setImportError(null);
      setPlanNotice(`已切换到 ${targetKey}，按当前版本重新初始化本次计划；图片、提示词和批次信息已保留，请核对关联。`);
      return;
    }
    // Clearing a number input temporarily produces an invalid range; keep the user's plan intact.
    if (!shots.length) return;
    const range = previousShots.current;
    setPlannedShots((current) => reconcileIntakePlan(range, current, shots));
    previousShots.current = shots;
  }, [targetKey, configuredOutputTotal, generatedItems.length, shots]);
  useEffect(() => {
    // Expand only when adding material; an explicit smaller total remains visible for correction.
    if (generatedItems.length <= 60) setOutputTotal((current) => Math.max(current, generatedItems.length));
  }, [generatedItems.length]);
  useEffect(() => {
    setRoles((current) => Object.fromEntries(referenceItems.map((item) => [item.id, current[item.id] ?? suggestRole(item)])));
  }, [referenceItems]);
  useEffect(() => {
    if (!shots.length) return;
    setShotAssignments((current) => reconcileIntakeAssignments(generatedItems, shots, current, manualShotIds.current));
  }, [generatedItems, shots]);
  useEffect(() => setLanguage(promptLanguage), [promptLanguage]);
  useEffect(() => {
    if (!isTauri || !repositoryPath) return;
    let active = true;
    let dispose: (() => void) | undefined;
    getCurrentWebview().onDragDropEvent((event) => {
      if (!active) return;
      if (event.payload.type === "leave") { setPromptHovering(false); return; }
      const inside = pointInsidePromptDrop(event.payload.position.x, event.payload.position.y, promptDropZone.current);
      setPromptHovering(inside);
      if (event.payload.type === "drop") {
        setPromptHovering(false);
        if (inside) void readNativePrompts(event.payload.paths);
      }
    }).then((unlisten) => { if (active) dispose = unlisten; else unlisten(); })
      .catch((error) => setPromptStatus(`无法监听 TXT/MD 拖放：${normalizeError(error)}`));
    return () => { active = false; dispose?.(); };
  }, [isTauri, repositoryPath, singleOutput]);
  useEffect(() => {
    caseRequest.current++;
    setCaseMatch(null); setCaseChoice(""); setCaseMatchError(null); setVisualMatch(null); setVisualMatchError(null);
    if (!referenceItems.length || !rolesCompleteForMatch(referenceItems, roles)) {
      setCaseMatchBusy(false); setVisualMatchBusy(false); return;
    }
    setCaseMatchBusy(true); setVisualMatchBusy(false);
    const timer = window.setTimeout(() => { void refreshCaseMatch(); }, 280);
    return () => { window.clearTimeout(timer); caseRequest.current++; };
  }, [family.promptId, isTauri, referenceItems, repositoryPath, roles]);

  const duplicateShots = useMemo(() => {
    const counts = new Map<string, number>();
    Object.values(shotAssignments).filter(Boolean).forEach((shot) => counts.set(shot, (counts.get(shot) ?? 0) + 1));
    return [...counts.entries()].filter(([, count]) => count > 1).map(([shot]) => shot);
  }, [shotAssignments]);
  const assignedShots = new Set(Object.values(shotAssignments).filter(Boolean));
  const unplannedGeneratedShots = [...assignedShots].filter((shot) => !plannedShots.includes(shot));
  const generatedPlannedShots = plannedShots.filter((shot) => assignedShots.has(shot));
  const coverage = shots.length ? Math.round(generatedPlannedShots.length / shots.length * 100) : 0;
  const fullRun = outputPlanValid && generatedPlannedShots.length === shots.length;
  const invalidPromptShots = promptItems.filter((item) => item.shot && !shots.includes(item.shot));
  const assignedPromptShots = promptItems.map((item) => item.shot || (singleOutput ? "01" : "")).filter(Boolean);
  const promptsComplete = promptConflicts.length === 0 && invalidPromptShots.length === 0 && new Set(assignedPromptShots).size === assignedPromptShots.length;
  const rolesComplete = referenceItems.every((item) => {
    const role = roles[item.id];
    return role && role.displayName.trim();
  });
  const shotProblems = intakeShotProblems(generatedItems, outputTotal, shotAssignments, plannedShots);
  const shotsComplete = shotProblems.length === 0;
  const metadataComplete = Boolean(runName.trim() && generationDate);
  const caseTarget = `${repositoryPath}:${family.promptId}:${JSON.stringify(buildCaseReferences(referenceItems, roles))}`;
  const caseDecisionComplete = referenceItems.length === 0 || (matchedCaseTarget === caseTarget && !caseMatchBusy && !visualMatchBusy && Boolean(caseChoice));
  const ready = previousTarget.current === targetKey && rolesComplete && shotsComplete && promptsComplete && metadataComplete && caseDecisionComplete;
  const blockers = [
    ...shotProblems.map((message) => ({ message, section: generatedSection })),
    ...(!rolesComplete ? [{ message: "请为参考图填写职责名称。", section: referenceSection }] : []),
    ...(!promptsComplete ? [{ message: singleOutput && promptItems.length > 1 ? "单张结果请保留一份最终使用的提示词。" : "请检查提示词的同名冲突、重复关联或超范围编号。", section: promptDropZone }] : []),
    ...(!metadataComplete ? [{ message: "请填写 Run 名称和生成日期。", section: metadataSection }] : []),
    ...(!caseDecisionComplete ? [{ message: caseMatchBusy || visualMatchBusy ? "参考图正在匹配 Case，请稍候。" : "请完成 Case 匹配并选择复用或新建。", section: caseSection }] : []),
  ];

  function focusSection(section: HTMLElement | null) {
    section?.scrollIntoView({ behavior: "smooth", block: "center" });
    section?.querySelector<HTMLElement>('input:not([type="hidden"]),button,[role="combobox"],textarea')?.focus({ preventScroll: true });
  }

  function renumberImages() {
    manualShotIds.current.clear();
    const total = initialIntakeTotal(outputPlanValid ? outputTotal : null, generatedItems.length);
    setOutputTotal(total);
    setShotAssignments(Object.fromEntries(generatedItems.map((item, index) => [item.id, intakeShots(total)[index] ?? ""])));
    setPlanNotice("已按导入顺序重排生成图编号；请核对提示词对应关系。提示词关联没有改动。");
  }

  function updateRole(itemId: string, roleId: string) {
    const option = roleOptions.find(([id]) => id === roleId);
    setRoles((current) => ({ ...current, [itemId]: { roleId, displayName: roleId === "custom" ? "" : option?.[1] ?? "其他参考", saveAsDefault: false } }));
  }

  function updateDefault(field: keyof IntakeDefaults, value: string) {
    onDefaultsChange({ ...defaults, [field]: value });
  }

  async function refreshCaseMatch() {
    const requestId = ++caseRequest.current;
    const references = buildCaseReferences(referenceItems, roles);
    if (!references.length) return;
    setCaseMatchBusy(true); setCaseMatchError(null); setVisualMatch(null); setVisualMatchError(null); setVisualMatchBusy(false);
    let result: CaseMatchResult;
    try {
      result = isTauri && repositoryPath
        ? await invoke<CaseMatchResult>("match_intake_cases", { repositoryPath, promptId: family.promptId, references })
        : simulateCaseMatch(family, referenceItems, references);
      if (requestId !== caseRequest.current) return;
      setCaseMatch(result);
      setMatchedCaseTarget(`${repositoryPath}:${family.promptId}:${JSON.stringify(references)}`);
      setCaseChoice(result.exactMatches.length ? `reuse:${result.exactMatches[0].caseReference}` : "new");
    } catch (error) {
      if (requestId !== caseRequest.current) return;
      setCaseMatch(null); setCaseChoice(""); setCaseMatchError(normalizeError(error));
      return;
    } finally { if (requestId === caseRequest.current) setCaseMatchBusy(false); }
    if (result.exactMatches.length) return;
    setVisualMatchBusy(true);
    try {
      const visual = isTauri && repositoryPath
        ? await invoke<VisualCaseMatchResult>("find_visually_similar_cases", { repositoryPath, promptId: family.promptId, references })
        : simulateVisualMatch(family, referenceItems, references);
      if (requestId !== caseRequest.current) return;
      setVisualMatch(visual);
    } catch (error) {
      if (requestId !== caseRequest.current) return;
      setVisualMatch(null); setVisualMatchError(normalizeError(error));
    } finally { if (requestId === caseRequest.current) setVisualMatchBusy(false); }
  }

  async function executeIntake() {
    if (!ready || importBusy || importResult) return;
    const selectedCase = caseChoice.startsWith("reuse:") ? caseChoice.slice(6) : caseChoice.startsWith("visual:") ? caseChoice.slice(7) : null;
    const request = {
      promptReference: `${family.promptId}@${versionId}#${language}`,
      caseMode: selectedCase ? "reuse" : referenceItems.length ? "new" : "none",
      caseReference: selectedCase,
      references: buildImportReferences(referenceItems, roles),
      generated: generatedItems.map((item) => ({ sourcePath: item.sourcePath, shot: shotAssignments[item.id] })),
      prompts: promptItems.map((item) => ({ name: item.name, content: item.content, shot: item.shot || (singleOutput ? "01" : null) })),
      outputTotal,
      plannedShots,
      runName: runName.trim(),
      reasoningModel: defaults.reasoningModel.trim(),
      imagePlatform: defaults.imagePlatform.trim(),
      imageModel: defaults.imageModel.trim(),
      generationDate,
      batchCode: batchCode.trim(),
      retryMode,
      notes: notes.trim(),
      managementUpdatedAt: family.managementUpdatedAt,
    };
    setImportBusy(true); onImportBusyChange(true); setImportError(null);
    try {
      const result = isTauri && repositoryPath
        ? await invoke<QuickIntakeResult>("execute_quick_intake", { repositoryPath, request })
        : simulateQuickIntake(request.promptReference, selectedCase, generatedItems.length, plannedShots.length, promptItems.length, outputTotal);
      setImportResult(result);
    } catch (error) {
      setImportError(normalizeError(error));
    } finally { setImportBusy(false); onImportBusyChange(false); }
  }

  async function choosePromptSources(directory: boolean) {
    if (!isTauri) {
      (directory ? promptFolderInput : promptFileInput).current?.click();
      return;
    }
    const selection = await open({ multiple: true, directory, filters: directory ? undefined : [{ name: "提示词文本", extensions: ["txt", "md"] }], title: directory ? "选择思考模型输出文件夹" : "选择思考模型输出 TXT/MD" });
    if (!selection) return;
    await readNativePrompts(Array.isArray(selection) ? selection : [selection]);
  }

  async function readNativePrompts(paths: string[]) {
    if (!repositoryPath) return;
    setPromptBusy(true);
    try {
      const result = await invoke<IntakePromptResult>("read_intake_prompt_sources", { repositoryPath, sourcePaths: paths });
      mergePromptItems(result.items);
      setPromptRejected((current) => [...current, ...result.rejected].slice(-30));
      setPromptStatus(`已读取 ${result.items.length} 个提示词文件${result.rejected.length ? `，${result.rejected.length} 项未加入` : ""}${result.truncated ? "；超过 20 个的部分已截断" : ""}。`);
    } catch (error) {
      setPromptStatus(`读取失败：${normalizeError(error)}`);
    } finally { setPromptBusy(false); }
  }

  async function readBrowserPrompts(event: ChangeEvent<HTMLInputElement>) {
    const files = Array.from(event.target.files ?? []).slice(0, 20);
    event.target.value = "";
    await readBrowserPromptFiles(files.map((file) => ({ file, relativePath: file.webkitRelativePath || file.name })));
  }

  async function dropBrowserPrompts(event: ReactDragEvent<HTMLElement>) {
    event.preventDefault();
    setPromptHovering(false);
    const sources = await collectBrowserPromptSources(event.dataTransfer, 20);
    await readBrowserPromptFiles(sources);
  }

  async function readBrowserPromptFiles(sources: BrowserPromptSource[]) {
    if (!sources.length) return;
    setPromptBusy(true);
    const next: IntakePromptItem[] = [];
    const failures: IntakeRejectedItem[] = [];
    for (const { file, relativePath } of sources.slice(0, 20)) {
      if (!/\.(txt|md)$/i.test(file.name)) { failures.push({ name: file.name, sourcePath: relativePath, reason: "仅接受 UTF-8 TXT 或 Markdown 文件。" }); continue; }
      if (file.size > 2 * 1024 * 1024) { failures.push({ name: file.name, sourcePath: relativePath, reason: "单个提示词文件超过 2 MB。" }); continue; }
      try {
        const content = await file.text();
        const suggestedShot = explicitIntakeShot(file.name);
        next.push({ id: `browser-prompt-${relativePath}-${file.size}-${file.lastModified}`, name: file.name, sourcePath: relativePath, content, suggestedShot, shot: suggestedShot ?? "" });
      } catch { failures.push({ name: file.name, sourcePath: relativePath, reason: "无法读取文本。" }); }
    }
    mergePromptItems(next);
    setPromptRejected((current) => [...current, ...failures].slice(-30));
    setPromptStatus(`界面预览已读取 ${next.length} 个提示词文件${failures.length ? `，${failures.length} 项未加入` : ""}${sources.length >= 20 ? "；每次最多处理 20 个" : ""}。`);
    setPromptBusy(false);
  }

  function mergePromptItems(items: IntakePromptItem[]) {
    const nextItems = [...promptItems];
    const conflicts: IntakePromptConflict[] = [];
    let collapsed = 0;
    // Use the same conservative filename parser for native and browser imports.
    for (const candidate of items.map((item) => ({ ...item, shot: singleOutput ? "01" : explicitIntakeShot(item.name) ?? "" }))) {
      if (nextItems.some((item) => item.id === candidate.id)) { collapsed++; continue; }
      const existing = nextItems.find((item) => item.name.toLocaleLowerCase() === candidate.name.toLocaleLowerCase());
      if (!existing) { nextItems.push(candidate); continue; }
      if (existing.content === candidate.content) { collapsed++; continue; }
      conflicts.push({ id: `prompt-conflict-${candidate.id}`, existingId: existing.id, incoming: candidate });
    }
    setPromptItems(nextItems);
    if (conflicts.length) setPromptConflicts((current) => [...current, ...conflicts].slice(-20));
    if (collapsed) setPromptStatus(`已自动折叠 ${collapsed} 个内容一致的重复提示词；不同内容的同名文件需要确认。`);
  }

  function resolvePromptConflict(conflict: IntakePromptConflict, decision: "replace" | "keep" | "cancel") {
    if (decision === "replace") {
      setPromptItems((current) => current.map((item) => item.id === conflict.existingId ? conflict.incoming : item));
    } else if (decision === "keep") {
      setPromptItems((current) => [...current, { ...conflict.incoming, name: uniquePromptName(conflict.incoming.name, current) }]);
    }
    setPromptConflicts((current) => current.filter((item) => item.id !== conflict.id));
    setPromptStatus(decision === "replace" ? `已用新内容替换 ${conflict.incoming.name}` : decision === "keep" ? "已保留两份提示词并生成唯一文件名" : "已取消加入冲突文件");
  }

  function movePromptItem(itemId: string, direction: -1 | 1) {
    setPromptItems((current) => {
      const index = current.findIndex((item) => item.id === itemId);
      const target = index + direction;
      if (index < 0 || target < 0 || target >= current.length) return current;
      const next = [...current];
      [next[index], next[target]] = [next[target], next[index]];
      return next;
    });
  }

  return <section className="intake-confirmation" aria-label="导入前信息确认">
    <header className="confirmation-head"><div><span>03 · 导入前确认</span><h2>参考职责、生成结果与批次信息</h2><p>所有内容先保存在当前界面草稿中；只有点击下方正式收件后才复制进仓库。</p></div><strong className={ready ? "ready" : "pending"}>{ready ? <CheckmarkCircleRegular /> : <WarningRegular />}{ready ? "基础信息已齐" : "仍有待确认项"}</strong></header>

    <div className="confirmation-columns">
      <section ref={referenceSection} className="confirmation-list"><header><div><h3>参考图职责</h3><span>{referenceItems.length} 张</span></div><p>{referenceCount == null ? "参考图数量不限；有图时逐张确认职责，也可以先收件为未关联 Case 的 Run。" : `家族配置建议 ${referenceCount} 张，仅作提示；本次可按实际素材增减。`}</p></header>
        {referenceCountDiffers && <p className="intake-contract-advisory">当前加入 {referenceItems.length} 张，与家族建议的 {referenceCount} 张不同；仍可收件，差异会写入提示。</p>}
        {referenceItems.length ? <div className="role-list">{referenceItems.map((item) => { const role = roles[item.id] ?? suggestRole(item); return <div key={item.id} className="assignment-row"><img src={item.previewDataUrl} alt="" /><div><b>{item.name}</b><UnifiedSelect aria-label={`${item.name} 参考职责`} value={role.roleId} onChange={(event) => updateRole(item.id, event.target.value)}>{roleOptions.map(([id, label]) => <option key={id} value={id}>{label}</option>)}</UnifiedSelect>{role.roleId === "custom" && <><input aria-label={`${item.name} 新职责名称`} value={role.displayName} placeholder="输入职责名称" onChange={(event) => setRoles((current) => ({ ...current, [item.id]: { ...role, displayName: event.target.value } }))} /><label className="save-role"><input type="checkbox" checked={role.saveAsDefault} onChange={(event) => setRoles((current) => ({ ...current, [item.id]: { ...role, saveAsDefault: event.target.checked } }))} />保存为该家族今后的默认职责</label></>}</div></div>; })}</div> : <p className="confirmation-empty">本次没有参考图；将创建未关联 Case 的 Run，之后仍可补建或关联 Case。</p>}
      </section>

      <section ref={generatedSection} className="confirmation-list"><header><div><h3>{singleOutput ? "生成结果" : "生成图编号"}</h3><label className="intake-output-total"><span>本次总数</span><input aria-label="本次输出总数" type="number" min="1" max="60" value={outputTotal || ""} onChange={(event) => setOutputTotal(Number(event.target.value))} /></label></div><p>{singleOutput ? "本次计划一张成片，自动关联唯一结果。" : "普通文件按空闲编号分配；只有明确的开头编号会作为提示，不从日期猜编号。同一 Run 不允许重复编号。"}</p></header>
        {!outputPlanValid && <p className="case-match-error">本次输出总数必须是 1—60 的整数。</p>}
        {outputCountDiffers && <p className="intake-contract-advisory">本次采用 {outputTotal} 个输出，与家族配置的 {configuredOutputTotal} 个不同；仍可收件，Run 将保存本次实际计划。</p>}
        <div className="planned-shots" role="group" aria-label="计划测试机位">{shots.map((shot) => <button key={shot} type="button" aria-pressed={plannedShots.includes(shot)} onClick={() => setPlannedShots((current) => current.includes(shot) ? current.filter((value) => value !== shot) : [...current, shot].sort())}>{shot}</button>)}</div>
        {generatedItems.length ? <div className="shot-assignment-grid">{generatedItems.map((item) => <label key={item.id}><img src={item.previewDataUrl} alt="" /><span><b>{item.name}</b>{singleOutput && shotAssignments[item.id] === "01" ? <small>唯一生成结果 · 01</small> : <UnifiedSelect aria-label={item.name + " 生成机位"} value={shotAssignments[item.id] ?? ""} onChange={(event) => { manualShotIds.current.add(item.id); setShotAssignments((current) => ({ ...current, [item.id]: event.target.value })); }}><option value="">未指定</option>{shotAssignments[item.id] && !shots.includes(shotAssignments[item.id]) && <option value={shotAssignments[item.id]}>{shotAssignments[item.id]}（超出范围）</option>}{shots.map((shot) => <option key={shot} value={shot}>{shot}</option>)}</UnifiedSelect>}</span></label>)}</div> : <p className="confirmation-empty">至少加入一张生成图后才能建立 Run。</p>}
        {generatedItems.length > 0 && <div><Button size="small" appearance="subtle" onClick={renumberImages}>按导入顺序重新编号</Button>{(unplannedGeneratedShots.length > 0 || plannedShots.length === 0) && <Button size="small" appearance="subtle" disabled={!outputPlanValid} onClick={() => setPlannedShots((current) => [...new Set([...current, ...Object.values(shotAssignments).filter((shot) => shots.includes(shot))])].sort())}>把已生成编号加入计划</Button>}</div>}
        {planNotice && <p className="intake-contract-advisory" role="status">{planNotice}</p>}
        {shotProblems.length > 0 && <div className="case-match-error" role="status">{shotProblems.map((problem) => <p key={problem}>{problem}</p>)}</div>}
        <div className={"coverage-summary" + (!shotsComplete ? " warning" : "")}><b>覆盖率 {coverage}% · {fullRun && shotsComplete ? "完整测试" : "部分测试"}</b><span>收件总数 {shots.length} · 本次计划 {plannedShots.length} · 已生成 {generatedPlannedShots.length}{duplicateShots.length ? " · 重复编号 " + duplicateShots.join("、") : ""}{unplannedGeneratedShots.length ? " · 生成图未列入计划 " + unplannedGeneratedShots.join("、") : ""}</span></div>
      </section>
    </div>

    <section ref={caseSection} className={`case-match-panel${caseMatch?.exactMatches.length ? " exact" : ""}`} aria-label="Case 精确复用建议">
      <header>
        <div><h3>Case 精确复用</h3><p>只比较同一家族、相同签名版本与图片内容指纹；不按文件名猜测。</p></div>
        <Button appearance="subtle" size="small" disabled={caseMatchBusy || visualMatchBusy || !referenceItems.length || !rolesComplete} onClick={() => refreshCaseMatch()}>{caseMatchBusy || visualMatchBusy ? "匹配中…" : "重新匹配"}</Button>
      </header>
      {!referenceItems.length ? <p className="case-match-empty">本次没有参考图，将直接归档为未关联 Case 的 Run；以后仍可补建或关联 Case。</p>
        : caseMatchError ? <p className="case-match-error">匹配失败：{caseMatchError}</p>
        : caseMatchBusy || !caseMatch ? <p className="case-match-empty">正在计算内容哈希并检查该家族已有 Case…</p>
        : caseMatch.exactMatches.length ? <div className="case-match-results">
          <div className="case-match-verdict"><CheckmarkCircleRegular /><span><b>发现完全一致的 Case，默认建议复用</b><small>已检查 {caseMatch.checkedCases} 个同家族 Case；没有复制或改写图片。</small></span></div>
          {caseMatch.exactMatches.map((match) => <label key={match.caseReference} className={caseChoice === `reuse:${match.caseReference}` ? "selected" : ""}><input type="radio" name="case-choice" checked={caseChoice === `reuse:${match.caseReference}`} onChange={() => setCaseChoice(`reuse:${match.caseReference}`)} /><span><b>{match.caseReference}</b><small>{match.title} · {match.referenceCount} 张 · 指纹 v{match.signatureVersion}</small></span></label>)}
          <label className={caseChoice === "new" ? "selected" : ""}><input type="radio" name="case-choice" checked={caseChoice === "new"} onChange={() => setCaseChoice("new")} /><span><b>仍然创建新 Case</b><small>仅在职责语义确实不同等特殊情况使用，正式导入前再次确认。</small></span></label>
        </div> : <div className="case-match-results">
          <div className="case-match-verdict new"><WarningRegular /><span><b>没有内容完全一致的 Case</b><small>已检查 {caseMatch.checkedCases} 个同家族 Case；正在检查缩放、改名或重压缩后的视觉相似证据。</small></span></div>
          <label className={caseChoice === "new" ? "selected" : ""}><input type="radio" name="case-choice" checked={caseChoice === "new"} onChange={() => setCaseChoice("new")} /><span><b>创建新 Case</b><small>视觉候选不会自动覆盖这个默认决定。</small></span></label>
        </div>}
    </section>

    {referenceItems.length > 0 && caseMatch && !caseMatch.exactMatches.length && <section className="visual-case-panel" aria-label="Case 视觉相似候选">
      <header><div><h3>视觉相似候选 <span>仅作证据</span></h3><p>可识别改名、缩放或重新压缩；不会据此自动复用、合并或删除 Case。</p></div>{visualMatch && <small>{visualMatch.algorithm} · 阈值 {Math.round(visualMatch.threshold * 100)}%</small>}</header>
      {visualMatchBusy ? <p className="case-match-empty">正在建立职责感知的视觉指纹；首次检查会稍慢，之后使用本机缓存。</p>
        : visualMatchError ? <p className="case-match-error">视觉检查失败：{visualMatchError}。已保留“创建新 Case”，正式导入时会继续提示。</p>
        : !visualMatch ? <p className="case-match-empty">等待视觉检查结果…</p>
        : visualMatch.candidates.length ? <div className="visual-candidate-list">{visualMatch.candidates.map((candidate) => <label key={candidate.caseReference} className={caseChoice === `visual:${candidate.caseReference}` ? "selected" : ""}>
          <input type="radio" name="case-choice" checked={caseChoice === `visual:${candidate.caseReference}`} onChange={() => setCaseChoice(`visual:${candidate.caseReference}`)} />
          <span className="visual-candidate-main"><b>{candidate.caseReference}</b><small>{candidate.title}</small><span className="visual-role-evidence">{candidate.roleEvidence.map((role) => <em key={role.roleId}>{role.roleId} {Math.round(role.similarity * 100)}% · {role.currentCount}/{role.candidateCount}</em>)}</span></span>
          <strong>{Math.round(candidate.similarity * 100)}%<small>人工确认复用</small></strong>
        </label>)}</div>
        : <div className="visual-case-none"><CheckmarkCircleRegular /><span><b>未发现超过阈值的视觉候选</b><small>已检查 {visualMatch.checkedCases} 个同家族 Case；继续保持“创建新 Case”。</small></span></div>}
    </section>}

    <section
      ref={promptDropZone}
      className={`prompt-source-panel prompt-drop-zone${promptHovering ? " hovering" : ""}`}
      data-native-drop-owner="prompt-source"
      onDragOver={(event) => { event.preventDefault(); setPromptHovering(true); }}
      onDragLeave={(event) => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setPromptHovering(false); }}
      onDrop={(event) => void dropBrowserPrompts(event)}
    ><header><div><DocumentArrowUpRegular /><span><b>思考模型输出</b><small>把单个、多份 TXT/MD 或文件夹拖到这里；正式收件前只在界面暂存</small></span></div><div><Button size="small" disabled={promptBusy} onClick={() => choosePromptSources(false)}>选择 TXT/MD</Button><Button size="small" appearance="subtle" icon={<FolderOpenRegular />} disabled={promptBusy} onClick={() => choosePromptSources(true)}>选择文件夹</Button></div></header>
      {promptItems.length === 0 && !promptBusy && <div className="prompt-drop-empty"><DocumentArrowUpRegular /><b>拖入思考模型输出</b><span>{singleOutput ? "上传一份单段提示词，自动关联唯一成片；无需增加标题或编号" : "支持整组文件或逐机位文件；编号范围跟随本次输出总数"}；单文件最多 2 MB，每次最多 20 个</span></div>}
      {promptItems.length > 0 && <div className="prompt-source-list">{promptItems.map((item, index) => <article key={item.id}>
        <div className="prompt-source-summary"><span><b>{item.name}</b><small>{index + 1}. {item.sourcePath} · {item.content.length.toLocaleString("zh-CN")} 字符</small></span><UnifiedSelect disabled={singleOutput && (!item.shot || item.shot === "01")} aria-label={`${item.name} 对应机位`} value={item.shot || (singleOutput ? "01" : "")} onChange={(event) => setPromptItems((current) => current.map((candidate) => candidate.id === item.id ? ({ ...candidate, shot: event.target.value }) : candidate))}>{!singleOutput && <option value="">整组/待拆分</option>}{item.shot && !shots.includes(item.shot) && <option value={item.shot}>{item.shot}（超出范围）</option>}{shots.map((shot) => <option key={shot} value={shot}>{shot}</option>)}</UnifiedSelect><div className="prompt-source-actions"><Button appearance="subtle" size="small" icon={<ArrowUpRegular />} disabled={index === 0} aria-label={`上移提示词 ${item.name}`} onClick={() => movePromptItem(item.id, -1)} /><Button appearance="subtle" size="small" icon={<ArrowDownRegular />} disabled={index === promptItems.length - 1} aria-label={`下移提示词 ${item.name}`} onClick={() => movePromptItem(item.id, 1)} /><Button appearance="subtle" size="small" icon={<DismissRegular />} aria-label={`移除提示词 ${item.name}`} onClick={() => setPromptItems((current) => current.filter((candidate) => candidate.id !== item.id))} /></div></div>
        <details><summary>预览内容</summary><pre>{item.content}</pre></details>
      </article>)}</div>}
      {promptConflicts.length > 0 && <section className="prompt-conflict-list" aria-label="同名提示词冲突">{promptConflicts.map((conflict) => <article key={conflict.id}><div><WarningRegular /><span><b>{conflict.incoming.name} 内容不同</b><small>已存在同名文件。不会自动覆盖，请选择处理方式。</small></span></div><div><Button size="small" appearance="primary" onClick={() => resolvePromptConflict(conflict, "replace")}>替换</Button><Button size="small" onClick={() => resolvePromptConflict(conflict, "keep")}>保留两份</Button><Button size="small" appearance="subtle" onClick={() => resolvePromptConflict(conflict, "cancel")}>取消</Button></div></article>)}</section>}
      {!promptsComplete && <p className="case-match-error">{singleOutput && promptItems.length > 1 ? "单张结果请保留一份最终使用的提示词。" : "请处理同名冲突、重复关联或超出本次输出范围的提示词编号。"}</p>}
      <p className={promptStatus.startsWith("读取失败") ? "error" : ""}>{promptBusy ? "正在读取 UTF-8 文本…" : promptStatus}</p>{promptRejected.length > 0 && <p className="warning">{promptRejected.length} 个文件未加入：{promptRejected.slice(-3).map((item) => `${item.name}（${item.reason}）`).join("；")}</p>}
      <input ref={promptFileInput} className="intake-hidden-input" type="file" accept=".txt,.md,text/plain,text/markdown" multiple onChange={readBrowserPrompts} /><input ref={(node) => { promptFolderInput.current = node; node?.setAttribute("webkitdirectory", ""); }} className="intake-hidden-input" type="file" multiple onChange={readBrowserPrompts} />
    </section>

    <section ref={metadataSection} className="batch-metadata"><header><h3>批次与模型</h3><p>Run 名称和日期必填；模型与平台可留空后补，已填写内容会自动记住。</p></header><div className="batch-fields">
      <label><span>Run 名称</span><input value={runName} onChange={(event) => setRunName(event.target.value)} /></label>
      <label><span>思考模型</span><input value={defaults.reasoningModel} placeholder="例如 gpt5.6" onChange={(event) => updateDefault("reasoningModel", event.target.value)} /></label>
      <label><span>生图平台</span><input value={defaults.imagePlatform} placeholder="例如 runninghub.cn" onChange={(event) => updateDefault("imagePlatform", event.target.value)} /></label>
      <label><span>生图模型</span><input value={defaults.imageModel} placeholder="例如 gpt image 2" onChange={(event) => updateDefault("imageModel", event.target.value)} /></label>
      <label><span>生成日期</span><input type="date" value={generationDate} onChange={(event) => setGenerationDate(event.target.value)} /></label>
      <label><span>批次变体码</span><input value={batchCode} placeholder="例如 V02" onChange={(event) => setBatchCode(event.target.value)} /></label>
      <label><span>是否重试</span><UnifiedSelect value={retryMode} onChange={(event) => setRetryMode(event.target.value)}><option>否</option><option>部分机位重试</option><option>整组重试</option></UnifiedSelect></label>
      <label><span>Prompt 语言</span><UnifiedSelect value={language} onChange={(event) => setLanguage(event.target.value as "zh-CN" | "en-US")}><option value="zh-CN">中文母版 zh-CN</option><option value="en-US">英文同步版 en-US</option></UnifiedSelect></label>
      <label className="batch-notes"><span>整组备注</span><textarea value={notes} placeholder="自由记录本次测试目的、差异或异常" onChange={(event) => setNotes(event.target.value)} /></label>
    </div></section>

    <section className={`intake-submit-panel${importResult ? " completed" : ""}`} aria-label="正式快速收件">
      <header><div><span>04 · 正式收件</span><h3>{importResult ? "Run 已归档并通过仓库校验" : "复制归档，不评估、不提交"}</h3><p>来源图保持原位；投递包、Run、Case（如需）和结果预览会进入仓库，AI/人工评分仍保持待处理。</p></div>{importResult ? <CheckmarkCircleRegular /> : <ShieldCheckmarkRegular />}</header>
      {importResult ? <div className="intake-result">
        <div className="intake-result-primary"><span><small>新 Run</small><strong>{importResult.runId}</strong></span><span><small>Case</small><strong>{importResult.caseReference ?? "未关联"}</strong></span><span><small>覆盖率</small><strong>{importResult.generatedCount}/{importResult.contractTotal} · {Math.round(importResult.generatedCount / importResult.contractTotal * 100)}% · {importResult.runMode === "full" ? "完整测试" : "部分测试"}</strong></span><span><small>提示词材料</small><strong>{promptArtifactLabel(importResult.promptArtifacts)}</strong></span></div>
        <div className="intake-result-policies"><span className="passed">仓库校验通过</span><span>评估：待处理</span><span>Git：未暂存、未提交</span><span>来源文件：保留</span>{importResult.createdCase && <span>已创建新 Case</span>}</div>
        <div className="intake-result-paths"><small>完整 Prompt 引用</small><code>{importResult.promptReference}</code><small>保留的投递包</small><code>{importResult.inboxPath}</code>{importResult.contactSheet && <><small>结果预览</small><code>{importResult.contactSheet}</code></>}</div>
        {importResult.warnings.length > 0 && <div className="intake-result-warnings"><b>完成，但有提示</b>{importResult.warnings.map((warning, index) => <span key={index}>{warning}</span>)}</div>}
        <Button appearance="primary" onClick={onStartNext}>开始整理下一组 Run</Button>
      </div> : <div className="intake-submit-ready">
        <div><b>{ready ? "导入计划已完整" : "还不能正式收件"}</b><span>{`${family.promptId}@${versionId}#${language} · ${generatedPlannedShots.length}/${shots.length} · ${fullRun ? "完整测试" : "部分测试"} · ${referenceItems.length === 0 ? "不关联 Case" : caseChoice.startsWith("new") ? "新 Case" : "复用 Case"}`}</span>{!ready && <ul>{blockers.map(({ message, section }) => <li key={message}>{message} <Button size="small" appearance="subtle" onClick={() => focusSection(section.current)}>去检查</Button></li>)}</ul>}</div>
        <Button appearance="primary" disabled={!ready || importBusy} onClick={executeIntake}>{importBusy ? "正在复制、生成预览并校验…" : isTauri ? "确认并正式收件" : "验证正式收件界面"}</Button>
      </div>}
      {importError && <div className="intake-submit-error"><WarningRegular /><span><b>正式收件未完成</b><small>{importError}</small><small>如已建立投递包会保留供诊断；是否发生写入及回滚，以具体错误说明为准。</small></span></div>}
    </section>

    <footer className="confirmation-reference"><div><small>完整 Prompt 引用</small><strong>{family.promptId}@{versionId}#{language}</strong></div><div><small>Case</small><strong>{importResult?.caseReference ?? (referenceItems.length === 0 ? "不关联（本次无参考图）" : caseChoice.startsWith("reuse:") ? caseChoice.slice(6) : caseChoice.startsWith("visual:") ? `${caseChoice.slice(7)}（视觉候选 · 人工确认）` : caseChoice === "new" ? "创建新 Case（待执行）" : "待匹配")}</strong></div><div><small>模型链</small><strong>{defaults.reasoningModel || "未填写"} → {defaults.imagePlatform || "未填写"} / {defaults.imageModel || "未填写"}</strong></div><span className={importResult ? "imported" : ""}>{importResult ? `已导入 ${importResult.runId}` : "尚未正式导入"}</span></footer>
  </section>;
}

type BrowserFileEntry = {
  isFile: boolean;
  isDirectory: boolean;
  name: string;
  file?: (success: (file: File) => void, failure?: () => void) => void;
  createReader?: () => { readEntries: (success: (entries: BrowserFileEntry[]) => void, failure?: () => void) => void };
};

async function collectBrowserPromptSources(transfer: DataTransfer, limit: number): Promise<BrowserPromptSource[]> {
  const entries = Array.from(transfer.items).map((item) => item.webkitGetAsEntry?.() as unknown as BrowserFileEntry | null).filter((entry): entry is BrowserFileEntry => Boolean(entry));
  if (!entries.length) return Array.from(transfer.files).slice(0, limit).map((file) => ({ file, relativePath: file.name }));
  const collected: BrowserPromptSource[] = [];
  for (const entry of entries) {
    await walkBrowserEntry(entry, "", collected, limit);
    if (collected.length >= limit) break;
  }
  return collected;
}

async function walkBrowserEntry(entry: BrowserFileEntry, parent: string, result: BrowserPromptSource[], limit: number): Promise<void> {
  if (result.length >= limit) return;
  const relativePath = parent ? `${parent}/${entry.name}` : entry.name;
  if (entry.isFile && entry.file) {
    const file = await new Promise<File | null>((resolve) => entry.file?.((value) => resolve(value), () => resolve(null)));
    if (file) result.push({ file, relativePath });
    return;
  }
  if (!entry.isDirectory || !entry.createReader) return;
  const reader = entry.createReader();
  while (result.length < limit) {
    const batch = await new Promise<BrowserFileEntry[]>((resolve) => reader.readEntries(resolve, () => resolve([])));
    if (!batch.length) break;
    for (const child of batch.sort((left, right) => left.name.localeCompare(right.name, "zh-CN", { numeric: true }))) {
      await walkBrowserEntry(child, relativePath, result, limit);
      if (result.length >= limit) break;
    }
  }
}

function pointInsidePromptDrop(x: number, y: number, element: HTMLElement | null) {
  if (!element) return false;
  const rect = element.getBoundingClientRect();
  for (const scale of [window.devicePixelRatio || 1, 1]) {
    const point = { x: x / scale, y: y / scale };
    if (point.x >= rect.left && point.x <= rect.right && point.y >= rect.top && point.y <= rect.bottom) return true;
  }
  return false;
}

function uniquePromptName(name: string, items: IntakePromptItem[]) {
  const dot = name.lastIndexOf(".");
  const stem = dot > 0 ? name.slice(0, dot) : name;
  const extension = dot > 0 ? name.slice(dot) : "";
  const used = new Set(items.map((item) => item.name.toLocaleLowerCase()));
  let index = 2;
  let candidate = `${stem}-${index}${extension}`;
  while (used.has(candidate.toLocaleLowerCase())) { index++; candidate = `${stem}-${index}${extension}`; }
  return candidate;
}

function suggestRole(item: IntakeSourceItem): RoleAssignment {
  const value = `${item.name} ${item.sourcePath}`.toLowerCase();
  if (value.includes("identity") || value.includes("person") || value.includes("model")) return { roleId: "identity", displayName: "人物身份", saveAsDefault: false };
  if (value.includes("product") || value.includes("garment") || value.includes("item")) return { roleId: "product", displayName: "商品", saveAsDefault: false };
  if (value.includes("styling") || value.includes("outfit")) return { roleId: "styling", displayName: "造型", saveAsDefault: false };
  if (value.includes("style") || value.includes("photo")) return { roleId: "style", displayName: "摄影风格", saveAsDefault: false };
  return { roleId: "other", displayName: "其他参考", saveAsDefault: false };
}

function rolesCompleteForMatch(items: IntakeSourceItem[], roles: Record<string, RoleAssignment>) { return items.every((item) => roles[item.id]?.displayName.trim()); }
function buildCaseReferences(items: IntakeSourceItem[], roles: Record<string, RoleAssignment>) {
  const sequences = new Map<string, number>();
  return items.map((item) => {
    const role = roles[item.id];
    const roleId = role?.roleId === "custom" ? `custom-${shortRoleHash(role.displayName)}` : role?.roleId;
    if (!roleId) return null;
    const sequence = (sequences.get(roleId) ?? 0) + 1; sequences.set(roleId, sequence);
    return { sourcePath: item.sourcePath, roleId, sequence };
  }).filter((item): item is { sourcePath: string; roleId: string; sequence: number } => Boolean(item));
}
function buildImportReferences(items: IntakeSourceItem[], roles: Record<string, RoleAssignment>) {
  const sequences = new Map<string, number>();
  return items.map((item) => {
    const role = roles[item.id];
    const roleId = role.roleId === "custom" ? `custom-${shortRoleHash(role.displayName)}` : role.roleId;
    const sequence = (sequences.get(roleId) ?? 0) + 1; sequences.set(roleId, sequence);
    return { sourcePath: item.sourcePath, roleId, displayName: role.displayName.trim(), sequence, saveAsDefault: role.saveAsDefault };
  });
}
function shortRoleHash(value: string) { let hash = 2166136261; for (const character of value.trim()) { hash ^= character.codePointAt(0) ?? 0; hash = Math.imul(hash, 16777619); } return (hash >>> 0).toString(16).padStart(8, "0"); }
function simulateCaseMatch(family: FamilyIndex, items: IntakeSourceItem[], references: Array<{ sourcePath: string; roleId: string; sequence: number }>): CaseMatchResult {
  const expected = new Set(["identity", "product", "styling", "style"]);
  const names = new Set(items.map((item) => item.name.toLowerCase()));
  const exact = family.promptId === "MP-ECOM-TROUSERS-001" && references.length === 4 && references.every((item) => expected.has(item.roleId)) && ["01-identity.png", "02-product.jpg", "03-styling.png", "04-style.jpg"].every((name) => names.has(name));
  return { exactMatches: exact ? [{ caseReference: "CASE-ECOM-TROUSERS-005@1.0.0", title: "Reference case for MP-ECOM-TROUSERS-001", status: "released", referenceCount: 4, referenceBoard: null, signatureVersion: 1, signature: "preview-exact-signature" }] : [], checkedCases: family.caseCount, candidateSignatureV1: "browser-preview-v1", candidateSignatureV2: "browser-preview-v2" };
}
function simulateVisualMatch(family: FamilyIndex, items: IntakeSourceItem[], references: Array<{ sourcePath: string; roleId: string; sequence: number }>): VisualCaseMatchResult {
  const isVisualVariant = items.some((item) => /visual|resized|recompressed/i.test(item.name));
  const candidates = family.promptId === "MP-ECOM-TROUSERS-001" && references.length === 4 && isVisualVariant ? [{
    caseReference: "CASE-ECOM-TROUSERS-005@1.0.0", title: "Reference case for MP-ECOM-TROUSERS-001", referenceBoard: null, similarity: .97,
    roleEvidence: references.map((reference) => ({ roleId: reference.roleId, currentCount: 1, candidateCount: 1, matchedCount: 1, similarity: reference.roleId === "identity" ? .89 : 1 })),
  }] : [];
  return { candidates, checkedCases: family.caseCount, algorithm: "dhash64-role-aware-v1", threshold: .72 };
}
function simulateQuickIntake(promptReference: string, selectedCase: string | null, generatedCount: number, plannedCount: number, promptCount: number, contractTotal: number): QuickIntakeResult {
  return {
    runId: "RUN-20260827-999", promptReference, caseReference: selectedCase ?? "CASE-ECOM-TROUSERS-006@1.0.0", createdCase: !selectedCase,
    runMode: generatedCount === contractTotal && plannedCount === contractTotal ? "full" : "partial", generatedCount, plannedCount, contractTotal,
    coverage: plannedCount ? generatedCount / plannedCount : 0, promptArtifacts: promptCount >= plannedCount ? "full" : promptCount ? "partial" : "missing",
    contactSheet: "evaluations/runs/RUN-20260827-999/contact-sheet.jpg", inboxPath: "inbox/yuancipu-20260827-preview",
    validationPassed: true, evaluationStatus: "pending", gitStatus: "pending", sourceFilesPreserved: true, managementUpdatedAt: null, warnings: [],
  };
}
function promptArtifactLabel(value: string) {
  return ({ full: "完整", partial: "部分", unparsed: "有原文·未拆分", missing: "未提供" } as Record<string, string>)[value] ?? value;
}
function localDate() { const now = new Date(); const offset = now.getTimezoneOffset() * 60_000; return new Date(now.getTime() - offset).toISOString().slice(0, 10); }
function normalizeError(error: unknown) { if (error instanceof Error) return error.message; if (typeof error === "string") return error; if (error && typeof error === "object" && "message" in error) return String(error.message); return "未知错误"; }
