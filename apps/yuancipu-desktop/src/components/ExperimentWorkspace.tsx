import { useCallback, useEffect, useMemo, useRef, useState, type ComponentProps, type DragEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { Button as FluentButton, Spinner } from "@fluentui/react-components";
import { AddRegular, ArrowClockwiseRegular, CheckmarkRegular, CopyRegular, DismissRegular, FolderOpenRegular, ImageAddRegular, SaveRegular } from "@fluentui/react-icons";
import { UnifiedSelect } from "./UnifiedSelect";
import { diffLines } from "./VersionContentPanel";
import type { FamilyIndex } from "../App";
import { versionIsVisible } from "../versionVisibility";
import {
  currentExperimentRevision, emptyIteration, experimentGrades, experimentWritable,
  type Experiment, type ExperimentBatch, type ExperimentCandidate, type ExperimentDraft,
  type ExperimentImage, type ExperimentImportResult, type ExperimentImportSource, type ExperimentIteration,
  type ExperimentJob, type ExperimentLanguage, type ExperimentOverview, type ExperimentRating,
  type ExperimentRole, type ExperimentRules,
} from "../experimentTypes";
import "./ExperimentWorkspace.css";

type Props = {
  families: FamilyIndex[]; repositoryPath: string | null; isTauri: boolean;
  startFrom?: { promptId: string; version: string; token: number } | null;
  onRepositoryChanged?: () => void;
  onViewVersion?: (promptId: string, version: string) => void;
};
type Editor = { draft: ExperimentDraft; ruleSources: ExperimentRules | null; reason: string; revisionId: string };
type PendingSource = { path: string; name: string; bytes: number } | { file: File; name: string; bytes: number };
type ImageKind = "reference" | "result";
const MAX_BYTES = 100 * 1024 * 1024;
const baseline = (value: Pick<Editor, "draft" | "ruleSources">) => JSON.stringify([value.draft, value.ruleSources]);
const normalizeError = (value: unknown) => typeof value === "string" ? value : value instanceof Error ? value.message : JSON.stringify(value);
const dateLabel = (value: string) => new Date(value).toLocaleString("zh-CN", { month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit" });
const splitLines = (value: string) => value.split(/\r?\n/).map((line) => line.trim()).filter(Boolean);
function Button(props: ComponentProps<typeof FluentButton>) {
  const label = typeof props.children === "string" ? props.children : undefined;
  return <FluentButton {...props} aria-label={props["aria-label"] ?? (props.icon ? label : undefined)} />;
}

export function ExperimentWorkspace({ families, repositoryPath, isTauri, startFrom, onRepositoryChanged, onViewVersion }: Props) {
  const [experiments, setExperiments] = useState<Experiment[]>([]);
  const [experiment, setExperiment] = useState<Experiment | null>(null);
  const experimentRef = useRef<Experiment | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const busyRef = useRef(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [tab, setTab] = useState<"work" | "records" | "overview">("work");
  const [overview, setOverview] = useState<ExperimentOverview | null>(null);
  const [showEnded, setShowEnded] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [createFamily, setCreateFamily] = useState(families[0]?.promptId ?? "");
  const [createVersion, setCreateVersion] = useState("");
  const [createTitle, setCreateTitle] = useState("");
  const [editor, setEditor] = useState<Editor | null>(null);
  const editorRef = useRef<Editor | null>(null);
  const [savedText, setSavedText] = useState("");
  const [conflict, setConflict] = useState(false);
  const [language, setLanguage] = useState<ExperimentLanguage>("zh-CN");
  const [moduleKey, setModuleKey] = useState("");
  const [editorOpen, setEditorOpen] = useState(false);
  const [revisionHistory, setRevisionHistory] = useState(false);
  const [referenceGroupId, setReferenceGroupId] = useState("");
  const [batchId, setBatchId] = useState("");
  const [newBatchOpen, setNewBatchOpen] = useState(false);
  const [newBatchRevision, setNewBatchRevision] = useState("");
  const [newBatchGroup, setNewBatchGroup] = useState("");
  const [roles, setRoles] = useState<ExperimentRole[]>([]);
  const [newRole, setNewRole] = useState("");
  const [feedback, setFeedback] = useState("");
  const [iteration, setIteration] = useState<ExperimentIteration>(emptyIteration);
  const [ratingDirty, setRatingDirty] = useState(false);
  const ratingBuffer = useRef({ feedback, iteration, dirty: ratingDirty });
  ratingBuffer.current = { feedback, iteration, dirty: ratingDirty };
  const [iterationOpen, setIterationOpen] = useState(false);
  const [chat, setChat] = useState("");
  const [direction, setDirection] = useState("");
  const [selectedImageIds, setSelectedImageIds] = useState<string[]>([]);
  const [job, setJob] = useState<ExperimentJob | null>(null);
  const [candidate, setCandidate] = useState<ExperimentCandidate | null>(null);
  const [appliedChange, setAppliedChange] = useState<{ before: ExperimentDraft; after: ExperimentDraft; summary: string; previousRevisionId: string } | null>(null);
  const autoApplyJob = useRef<string | null>(null);
  const [importProgress, setImportProgress] = useState<string | null>(null);
  const [importFailures, setImportFailures] = useState<Array<{ name: string; error: string }>>([]);
  const cancelImport = useRef(false);
  const [moveIds, setMoveIds] = useState<string[]>([]);
  const [moveTarget, setMoveTarget] = useState("");
  const [retainConfirm, setRetainConfirm] = useState(false);
  const [imageViewer, setImageViewer] = useState<{ name: string; url: string } | null>(null);
  const referenceZone = useRef<HTMLDivElement>(null);
  const resultZone = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const folderInputRef = useRef<HTMLInputElement>(null);
  const fileKind = useRef<ImageKind>("result");
  const handledStart = useRef<number | null>(null);
  const mounted = useRef(true);
  const dirty = Boolean(editor && baseline(editor) !== savedText);
  const dirtyRef = useRef(dirty);
  dirtyRef.current = dirty;
  editorRef.current = editor;
  const writable = Boolean(experiment && experimentWritable(experiment));
  const forwardedTo = experiment?.archive.status === "pending" ? experiment.archive.supersededBy : null;
  const currentRevision = experiment ? currentExperimentRevision(experiment) : null;
  const referenceGroup = experiment?.referenceGroups.find((group) => group.id === referenceGroupId) ?? null;
  const batch = experiment?.batches.find((item) => item.id === batchId) ?? null;
  const referencedGroupLocked = Boolean(referenceGroup && experiment?.batches.some((item) => item.referenceGroupId === referenceGroup.id));
  const allImages = useMemo(() => experiment ? [...experiment.referenceGroups.flatMap((group) => group.images), ...experiment.batches.flatMap((item) => item.images)] : [], [experiment]);
  const selectedImages = allImages.filter((item) => selectedImageIds.includes(item.id));
  const preview = !isTauri && import.meta.env.DEV && new URLSearchParams(window.location.search).has("repository-preview");
  const recoveryKey = useCallback((id: string) => `yuancipu-experiment-editor:${repositoryPath}:${id}`, [repositoryPath]);

  const command = useCallback(async <T,>(namespace: "experiment_command" | "experiment_ai_command" | "experiment_archive_command", action: string, payload: Record<string, unknown> = {}): Promise<T> => {
    if (!repositoryPath) throw new Error("请先选择仓库。");
    if (isTauri) return invoke<T>(namespace, { repositoryPath, action, payload });
    if (preview) {
      const { experimentPreviewCommand } = await import("../experimentPreview");
      return experimentPreviewCommand(namespace, action, payload, families) as Promise<T>;
    }
    throw new Error("请使用桌面版操作试验；浏览器未连接本机仓库。");
  }, [families, isTauri, preview, repositoryPath]);

  function adopt(next: Experiment, syncEditor = false) {
    experimentRef.current = next;
    setExperiment(next);
    setExperiments((items) => [next, ...items.filter((item) => item.id !== next.id)].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt)));
    if (syncEditor) {
      const revision = currentExperimentRevision(next);
      const value = { draft: { ...revision.draft }, ruleSources: revision.ruleSources ? structuredClone(revision.ruleSources) : null, reason: "", revisionId: revision.id };
      setEditor(value); editorRef.current = value; setSavedText(baseline(value)); setConflict(false);
      setFeedback(next.feedback); setIteration(next.iterationRecord ?? emptyIteration()); setRatingDirty(false);
    }
  }

  async function selectExperiment(item: Experiment) {
    if (busyRef.current || (dirtyRef.current && !(await saveEditor()))) return;
    if (ratingDirty && !(await saveRating())) return;
    const next = await command<Experiment>("experiment_command", "read", { id: item.id });
    adopt(next, true); setTab("work"); setError(null); setCandidate(null); setJob(null); setSelectedImageIds([]); setMoveIds([]); setAppliedChange(null);
    setReferenceGroupId(next.activeReferenceGroupId ?? next.referenceGroups[0]?.id ?? "");
    setBatchId(next.batches[next.batches.length - 1]?.id ?? "");
    setNewBatchRevision(next.currentRevisionId); setNewBatchGroup(next.activeReferenceGroupId ?? "");
    try {
      localStorage.setItem(`yuancipu-current-experiment:${repositoryPath}`, next.id);
      const raw = localStorage.getItem(recoveryKey(next.id));
      if (raw) {
        const recovery = JSON.parse(raw) as Editor;
        if (baseline(recovery) !== baseline(currentExperimentRevision(next))) {
          setEditor(recovery); editorRef.current = recovery;
          setConflict(recovery.revisionId !== next.currentRevisionId);
          setNotice("已恢复本机尚未保存的编辑内容。请检查后保存。");
        }
      }
      const ratingRaw = localStorage.getItem(`${recoveryKey(next.id)}:rating`);
      if (ratingRaw && experimentWritable(next)) {
        const recovered = JSON.parse(ratingRaw) as { feedback: string; iteration: ExperimentIteration };
        setFeedback(recovered.feedback); setIteration(recovered.iteration); setRatingDirty(true);
      }
    } catch { setNotice("本机编辑恢复点读取失败，仓库内容仍可正常使用。"); }
    if (next.activeJobId) setJob(await command<ExperimentJob>("experiment_ai_command", "chat_poll", { jobId: next.activeJobId }));
    if (next.pendingCandidateId) setCandidate(await command<ExperimentCandidate>("experiment_ai_command", "read_candidate", { id: next.id, candidateId: next.pendingCandidateId }));
  }

  useEffect(() => {
    mounted.current = true;
    let active = true;
    setLoading(true);
    command<{ experiments: Experiment[] }>("experiment_command", "list").then(async ({ experiments: items }) => {
      if (!active) return;
      setExperiments(items);
      let remembered: string | null = null;
      try { remembered = localStorage.getItem(`yuancipu-current-experiment:${repositoryPath}`); } catch { /* optional UI preference */ }
      const initial = items.find((item) => item.id === remembered && item.status === "active") ?? items.find((item) => item.status === "active");
      if (initial) await selectExperiment(initial); else setCreateOpen(true);
    }).catch((reason: unknown) => { if (active) setError(normalizeError(reason)); }).finally(() => { if (active) setLoading(false); });
    return () => { active = false; mounted.current = false; cancelImport.current = true; };
    // The repository is the identity of this mounted workspace. Index refreshes must not replace unsaved input.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [repositoryPath, isTauri]);

  useEffect(() => {
    if (startFrom && handledStart.current !== startFrom.token) {
      handledStart.current = startFrom.token; setCreateFamily(startFrom.promptId); setCreateVersion(startFrom.version); setCreateTitle(""); setCreateOpen(true); setTab("work");
    }
  }, [startFrom]);
  useEffect(() => {
    const family = families.find((item) => item.promptId === createFamily) ?? families[0];
    if (!family) return;
    if (!family.versions.some((item) => item.version === createVersion && versionIsVisible(item) && item.contentType === "prompt")) {
      const available = family.versions.filter((item) => versionIsVisible(item) && item.contentType === "prompt");
      setCreateVersion(available[available.length - 1]?.version ?? "");
    }
  }, [createFamily, createVersion, families]);
  useEffect(() => {
    if (!experiment) return;
    let active = true;
    command<{ roles: ExperimentRole[] }>("experiment_command", "list_roles", { promptId: experiment.promptId }).then((result) => { if (active) setRoles(result.roles); }).catch((reason: unknown) => { if (active) setError(normalizeError(reason)); });
    return () => { active = false; };
  }, [experiment?.promptId, command]);
  useEffect(() => {
    const modules = Object.keys(editor?.ruleSources?.[language] ?? {});
    if (!modules.includes(moduleKey)) setModuleKey(modules[0] ?? "");
  }, [editor?.ruleSources, language, moduleKey]);
  useEffect(() => {
    if (!experiment || !editor || !dirty) return;
    try { localStorage.setItem(recoveryKey(experiment.id), JSON.stringify(editor)); }
    catch { setError("无法写入本机编辑恢复点。请先保存当前稿，再离开页面。"); }
    if (busy || conflict || !writable) return;
    const timer = window.setTimeout(() => { void saveEditor(); }, 1200);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [editor, dirty, busy, conflict, writable, recoveryKey]);
  useEffect(() => {
    if (!experiment || !ratingDirty) return;
    try { localStorage.setItem(`${recoveryKey(experiment.id)}:rating`, JSON.stringify({ feedback, iteration })); }
    catch { setError("无法写入本机评价恢复点，请先保存评价再离开页面。"); }
    if (busy || conflict || !writable) return;
    const timer = window.setTimeout(() => { void saveRating(); }, 1200);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [feedback, iteration, ratingDirty, busy, conflict, writable, recoveryKey]);
  useEffect(() => {
    const warn = (event: BeforeUnloadEvent) => { if (dirtyRef.current || ratingBuffer.current.dirty || busyRef.current) { event.preventDefault(); event.returnValue = ""; } };
    window.addEventListener("beforeunload", warn); return () => window.removeEventListener("beforeunload", warn);
  }, []);
  useEffect(() => {
    if (!createOpen && !newBatchOpen && !retainConfirm && !imageViewer) return;
    const close = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || busyRef.current) return;
      if (Array.from(document.querySelectorAll('[role="listbox"]')).some((element) => element.getClientRects().length > 0)) return;
      if (imageViewer) setImageViewer(null);
      else if (retainConfirm) setRetainConfirm(false);
      else if (newBatchOpen) setNewBatchOpen(false);
      else setCreateOpen(false);
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [createOpen, newBatchOpen, retainConfirm, imageViewer]);

  async function guarded<T,>(label: string, work: () => Promise<T>): Promise<T | null> {
    if (busyRef.current) return null;
    busyRef.current = true; setBusy(label); setError(null);
    try { return await work(); }
    catch (reason) {
      const message = normalizeError(reason); setError(message);
      if (message.toLowerCase().includes("conflict") && experimentRef.current) {
        try { adopt(await command<Experiment>("experiment_command", "read", { id: experimentRef.current.id })); setConflict(true); }
        catch { /* Keep both local input and the original error. */ }
      }
      return null;
    } finally { busyRef.current = false; if (mounted.current) setBusy(null); }
  }

  async function saveEditor(): Promise<boolean> {
    const current = experimentRef.current; const value = editorRef.current;
    if (!current || !value || !dirtyRef.current) return true;
    if (busyRef.current || !experimentWritable(current) || conflict) return false;
    const snapshot = structuredClone(value);
    const result = await guarded("保存当前稿", async () => {
      const revision = currentExperimentRevision(current);
      const payload = revision.resourceBound ? { ruleSources: snapshot.ruleSources } : { draft: snapshot.draft };
      const next = await command<Experiment>("experiment_command", "save", { id: current.id, expectedRevision: current.revision, ...payload, reason: snapshot.reason || "手动调整当前试验稿" });
      adopt(next);
      const savedRevision = currentExperimentRevision(next);
      const savedEditor = { draft: savedRevision.draft, ruleSources: savedRevision.ruleSources, reason: "", revisionId: savedRevision.id };
      setSavedText(baseline(savedEditor));
      if (editorRef.current && baseline(editorRef.current) === baseline(snapshot)) {
        setEditor(savedEditor); editorRef.current = savedEditor; dirtyRef.current = false;
        try { localStorage.removeItem(recoveryKey(current.id)); } catch { /* Server save is authoritative. */ }
      } else {
        setEditor((existing) => existing ? { ...existing, revisionId: savedRevision.id } : savedEditor);
      }
      setNotice("当前稿已保存。旧图片仍对应原来的稿和参考组。");
      return true;
    });
    return result === true;
  }

  async function mutate(action: string, payload: Record<string, unknown> = {}, syncEditor = false) {
    if (dirtyRef.current && !(await saveEditor())) return null;
    return guarded("正在保存", async () => {
      const current = experimentRef.current; if (!current) throw new Error("请先选择试验。");
      const next = await command<Experiment>("experiment_command", action, { id: current.id, expectedRevision: current.revision, ...payload });
      adopt(next, syncEditor); return next;
    });
  }

  async function createExperiment(promptId = createFamily, baseVersion = createVersion) {
    if (dirtyRef.current && !(await saveEditor())) return;
    const next = await guarded("创建试验", () => command<Experiment>("experiment_command", "create", { promptId, baseVersion, title: createTitle.trim() || undefined }));
    if (next) { setCreateOpen(false); setCreateTitle(""); await selectExperiment(next); setNotice("新试验已建立，可以改稿并导入测试结果。"); }
  }

  async function saveRating(rating: ExperimentRating = experimentRef.current?.rating ?? null) {
    const snapshot = { feedback, iteration };
    const next = await mutate("rate", { rating, feedback: snapshot.feedback, iterationRecord: snapshot.iteration });
    if (next) {
      if (JSON.stringify(snapshot) === JSON.stringify({ feedback: ratingBuffer.current.feedback, iteration: ratingBuffer.current.iteration })) {
        setRatingDirty(false);
        try { localStorage.removeItem(`${recoveryKey(next.id)}:rating`); } catch { /* Saved repository state is authoritative. */ }
      }
      setNotice("整轮评价已保存。"); return true;
    }
    return false;
  }

  async function updateCurrentResources() {
    if (!(await saveEditor())) return;
    if (ratingDirty && !(await saveRating())) return;
    const current = experimentRef.current;
    if (!current) return;
    const revision = currentExperimentRevision(current);
    if (!revision.resourceBound || !revision.ruleSources) return;
    const next = await mutate("save", { ruleSources: revision.ruleSources, reason: "按当前资源重新生成试稿" }, true);
    if (next) setNotice(next.currentRevisionId === current.currentRevisionId ? "当前稿已使用最新的绑定资源，无需新建修订。" : "已生成采用当前资源的稿，请复测后保留。旧批次仍使用原来的稿。");
  }

  async function addReferenceGroup(clone = false) {
    const next = await mutate("new_reference_group", { title: `参考组 ${(experiment?.referenceGroups.length ?? 0) + 1}`, ...(clone && referenceGroup ? { cloneFromId: referenceGroup.id } : {}) });
    if (next) { setReferenceGroupId(next.activeReferenceGroupId ?? ""); setNewBatchGroup(next.activeReferenceGroupId ?? ""); setNotice("新参考组已建立。旧结果仍使用原参考组。"); }
  }

  async function addBatch() {
    const next = await mutate("new_batch", { title: `测试批次 ${(experiment?.batches.length ?? 0) + 1}`, revisionId: newBatchRevision || experiment?.currentRevisionId, referenceGroupId: newBatchGroup || null });
    if (next) { setBatchId(next.batches[next.batches.length - 1]?.id ?? ""); setNewBatchOpen(false); setMoveIds([]); }
  }

  async function addRole() {
    if (!experiment || !newRole.trim()) return;
    const result = await guarded("保存职责", () => command<{ roles: ExperimentRole[] }>("experiment_command", "save_role", { promptId: experiment.promptId, label: newRole.trim() }));
    if (result) { setRoles(result.roles); setNewRole(""); setNotice("职责已保存，新旧收件均可复用。"); }
  }

  async function updateImage(kind: ImageKind, id: string, update: { role?: string; shot?: string }, shift = 0) {
    const container = kind === "reference" ? referenceGroup : batch;
    if (!container) return;
    const images = container.images.map((item) => ({ id: item.id, ...(item.role ? { role: item.role } : {}), ...(item.shot ? { shot: item.shot } : {}), ...(item.id === id ? update : {}) }));
    if (shift) { const from = images.findIndex((item) => item.id === id); const to = from + shift; if (to >= 0 && to < images.length) [images[from], images[to]] = [images[to], images[from]]; }
    await mutate("update_images", { kind, [kind === "reference" ? "groupId" : "batchId"]: container.id, images });
  }

  async function selectFiles(kind: ImageKind, directory = false) {
    if (isTauri) {
      const paths = await open({ multiple: true, directory, title: kind === "reference" ? "添加参考图片" : "添加测试结果", filters: directory ? undefined : [{ name: "图片", extensions: ["png", "jpg", "jpeg", "webp"] }] });
      if (paths) await importPaths(Array.isArray(paths) ? paths : [paths], kind);
    } else { fileKind.current = kind; (directory ? folderInputRef : inputRef).current?.click(); }
  }

  async function importPaths(paths: string[], kind: ImageKind) {
    if (busyRef.current) return;
    const destination = `${experimentRef.current?.id}:${kind === "reference" ? referenceGroupId : batchId}`;
    try {
      const expanded = await command<{ sources: Array<{ path: string; name: string; bytes: number }>; rejected: Array<{ name: string; error: string }> }>("experiment_command", "expand_sources", { paths });
      if (destination !== `${experimentRef.current?.id}:${kind === "reference" ? referenceGroupId : batchId}`) throw new Error("导入目标已切换，请在正确的试验中重新选择图片。");
      setImportFailures(expanded.rejected);
      await importSources(expanded.sources, kind, expanded.rejected);
    } catch (reason) { setError(normalizeError(reason)); }
  }

  async function importSources(sources: PendingSource[], kind: ImageKind, initialFailures: Array<{ name: string; error: string }> = []) {
    if (!experimentRef.current || busyRef.current || !sources.length) return;
    if (dirtyRef.current && !(await saveEditor())) return;
    const containerId = kind === "reference" ? referenceGroupId : batchId;
    if (!containerId) { setError(kind === "reference" ? "请先建立参考组。" : "请先建立测试批次，确认实际使用的稿和参考组。"); return; }
    cancelImport.current = false; setImportFailures(initialFailures);
    await guarded("导入图片", async () => {
      let completed = 0; let accepted = 0; const failures = [...initialFailures];
      while (completed < sources.length && !cancelImport.current) {
        const chunk: PendingSource[] = []; let bytes = 0;
        while (completed + chunk.length < sources.length && chunk.length < 16) {
          const item = sources[completed + chunk.length];
          if (item.bytes > MAX_BYTES) {
            if (chunk.length) break;
            failures.push({ name: item.name, error: "单张图片超过 100 MiB，请另存较小副本再导入。" }); completed++; continue;
          }
          if (chunk.length && bytes + item.bytes > MAX_BYTES) break;
          chunk.push(item); bytes += item.bytes;
        }
        if (!chunk.length) continue;
        setImportProgress(`已处理 ${completed} / ${sources.length} 张，正在保存本批 ${chunk.length} 张`);
        const transfer: ExperimentImportSource[] = [];
        for (const source of chunk) {
          try { transfer.push("file" in source ? { name: source.name, dataUrl: await fileDataUrl(source.file) } : { path: source.path }); }
          catch (reason) { failures.push({ name: source.name, error: normalizeError(reason) }); }
        }
        if (transfer.length) {
          const current = experimentRef.current!;
          const result = await command<ExperimentImportResult>("experiment_command", "import_images", { id: current.id, expectedRevision: current.revision, kind, [kind === "reference" ? "groupId" : "batchId"]: containerId, sources: transfer });
          adopt(result.experiment); accepted += result.accepted.length; failures.push(...result.rejected);
        }
        completed += chunk.length; setImportFailures([...failures]);
      }
      const remaining = sources.length - completed;
      setNotice(`已保存 ${accepted} 张图片${failures.length ? `，${failures.length} 项未加入` : ""}${remaining ? `；已取消后续 ${remaining} 张，请重新选择这些来源继续导入` : ""}。原文件保持不变。`);
    });
    setImportProgress(null);
  }

  const nativeImportRef = useRef(importPaths); nativeImportRef.current = importPaths;
  useEffect(() => {
    if (!isTauri) return;
    let active = true; let unlisten: (() => void) | undefined;
    getCurrentWebview().onDragDropEvent((event) => {
      if (!active || event.payload.type !== "drop") return;
      const { x, y } = event.payload.position;
      const hit = (node: HTMLElement | null) => { const rect = node?.getBoundingClientRect(); return rect && x / window.devicePixelRatio >= rect.left && x / window.devicePixelRatio <= rect.right && y / window.devicePixelRatio >= rect.top && y / window.devicePixelRatio <= rect.bottom; };
      if (hit(referenceZone.current)) void nativeImportRef.current(event.payload.paths, "reference");
      else if (hit(resultZone.current)) void nativeImportRef.current(event.payload.paths, "result");
    }).then((dispose) => { if (active) unlisten = dispose; else dispose(); }).catch((reason: unknown) => setError(normalizeError(reason)));
    return () => { active = false; unlisten?.(); };
  }, [isTauri]);

  function browserDrop(event: DragEvent, kind: ImageKind) {
    event.preventDefault(); if (isTauri || !writable || busy) return;
    void browserDroppedFiles(event.dataTransfer).then((files) => importSources(files.map((file) => ({ file, name: file.name, bytes: file.size })), kind)).catch((reason: unknown) => setError(normalizeError(reason)));
  }

  async function showImage(item: ExperimentImage) {
    try {
      const result = item.path.startsWith("data:") ? { dataUrl: item.path } : await invoke<{ dataUrl: string }>("get_original_image", { repositoryPath, relativeImagePath: item.path });
      setImageViewer({ name: item.originalName, url: result.dataUrl });
    } catch (reason) { setError(normalizeError(reason)); }
  }

  async function startAi(kind: "discussion" | "candidate") {
    if (!(await saveEditor())) return;
    if (ratingDirty && !(await saveRating())) return;
    const content = kind === "discussion" ? chat.trim() : direction.trim();
    if (!content) return;
    const nextJob = await guarded(kind === "discussion" ? "发送讨论" : "确认方向并生成", async () => {
      const current = experimentRef.current!;
      const started = await command<ExperimentJob>("experiment_ai_command", kind === "discussion" ? "chat_start" : "chat_confirm", { id: current.id, expectedRevision: current.revision, [kind === "discussion" ? "message" : "direction"]: content, imageIds: selectedImages.map((item) => item.id) });
      adopt(await command<Experiment>("experiment_command", "read", { id: current.id }));
      return started;
    });
    if (nextJob) { setJob(nextJob); if (kind === "discussion") setChat(""); else autoApplyJob.current = nextJob.jobId; }
  }

  async function applyCandidate(value: ExperimentCandidate) {
    if (dirtyRef.current) { setNotice("候选已生成。当前还有本机编辑，请先保存或恢复后再核对候选。"); return; }
    await guarded("应用优化稿", async () => {
      const current = experimentRef.current!;
      const next = await command<Experiment>("experiment_ai_command", "candidate_apply", { id: current.id, expectedRevision: current.revision, candidateId: value.id });
      setAppliedChange({ before: currentExperimentRevision(current).draft, after: currentExperimentRevision(next).draft, summary: value.summary, previousRevisionId: current.currentRevisionId });
      adopt(next, true); setCandidate(null); setNotice("优化稿已应用，效果待测试。可在修订历史恢复之前的稿。");
    });
  }

  const pollRef = useRef({ command, adopt, applyCandidate }); pollRef.current = { command, adopt, applyCandidate };
  useEffect(() => {
    if (!job || job.status !== "running") return;
    const experimentId = experimentRef.current?.id;
    let active = true; let timer: number | undefined;
    const poll = async () => {
      try {
        const next = await pollRef.current.command<ExperimentJob>("experiment_ai_command", "chat_poll", { jobId: job.jobId });
        if (!active) return;
        if (next.status === "running") { setJob(next); timer = window.setTimeout(poll, 1200); return; }
        const current = experimentRef.current;
        if (!current || current.id !== experimentId) return;
        const refreshed = await pollRef.current.command<Experiment>("experiment_command", "read", { id: current.id });
        if (!active || experimentRef.current?.id !== experimentId) return;
        pollRef.current.adopt(refreshed);
        if (next.status === "complete" && next.kind === "candidate" && next.candidateId) {
          const value = await pollRef.current.command<ExperimentCandidate>("experiment_ai_command", "read_candidate", { id: current.id, candidateId: next.candidateId });
          if (!active) return;
          setCandidate(value);
          if (autoApplyJob.current === next.jobId) { autoApplyJob.current = null; await pollRef.current.applyCandidate(value); }
        } else if (next.status === "failed") setError(next.error ?? "AI 任务未完成，当前稿保持不变。");
        if (active) setJob(next);
      } catch (reason) { if (active) { setError(normalizeError(reason)); timer = window.setTimeout(poll, 4000); } }
    };
    timer = window.setTimeout(poll, 500);
    return () => { active = false; if (timer) window.clearTimeout(timer); };
  }, [job?.jobId, job?.status]);

  async function cancelAi() {
    if (!job) return;
    try { setJob(await command<ExperimentJob>("experiment_ai_command", "chat_cancel", { jobId: job.jobId })); autoApplyJob.current = null; }
    catch (reason) { setError(normalizeError(reason)); }
  }

  async function retain(retry = false) {
    if (!retry && !(await saveEditor())) return;
    if (!retry && ratingDirty && !(await saveRating())) return;
    setRetainConfirm(false);
    await guarded(retry ? "重试历史保存" : "保留整轮成果", async () => {
      const current = experimentRef.current!;
      try {
        const next = await command<Experiment>("experiment_archive_command", retry ? "retry" : "retain", { id: current.id, expectedRevision: current.revision });
        adopt(next, true); onRepositoryChanged?.();
        setNotice(next.archive.status === "complete" ? "本轮全部资料已保留，本地历史已完成。" : "本机资料已保存，历史记录仍待完成，可重试。");
      } catch (reason) {
        adopt(await command<Experiment>("experiment_command", "read", { id: current.id }));
        throw reason;
      }
    });
  }

  async function loadOverview() {
    if (dirtyRef.current && !(await saveEditor())) return;
    if (ratingDirty && !(await saveRating())) return;
    setTab("overview");
    const value = await guarded("读取保存总览", () => command<ExperimentOverview>("experiment_archive_command", "overview"));
    if (value) { setOverview(value); setExperiments(value.experiments); }
  }

  async function forkPending() {
    const current = experimentRef.current;
    if (!current) return;
    const next = await guarded("复制待完成试验", () => command<Experiment>("experiment_archive_command", "fork_pending", { id: current.id, expectedRevision: current.revision }));
    if (next) {
      try {
        const source = await command<Experiment>("experiment_command", "read", { id: current.id });
        setExperiments((items) => [source, ...items.filter((item) => item.id !== source.id)]);
      } catch { /* The next overview refresh will reconcile the original record. */ }
      await selectExperiment(next);
      setNotice("已复制为可继续修改的试验。原待完成记录和图片仍保留，可以随时查看。");
    }
  }

  async function openForwardedExperiment() {
    if (!forwardedTo) return;
    const next = await guarded("打开继续处理的试验", () => command<Experiment>("experiment_command", "read", { id: forwardedTo }));
    if (next) await selectExperiment(next);
  }

  async function copyText(text: string) {
    if (isTauri) await writeText(text); else await navigator.clipboard.writeText(text);
  }

  const selectedFamily = families.find((item) => item.promptId === createFamily);
  const totalResults = experiment?.batches.reduce((count, item) => count + item.images.length, 0) ?? 0;
  const selectedBatchRevision = experiment?.revisions.find((item) => item.id === batch?.revisionId);
  const batchGroup = experiment?.referenceGroups.find((item) => item.id === batch?.referenceGroupId);

  return <section className="experiment-workspace" aria-label="试验工作台">
    {preview && <div className="experiment-preview-banner">界面演示 · 数据仅存于浏览器内存，AI与保留操作均为明确标记的模拟，不会写入真实仓库。</div>}
    <div className="experiment-navigation"><div role="tablist" aria-label="试验页面"><Button role="tab" aria-selected={tab === "work"} appearance={tab === "work" ? "primary" : "subtle"} onClick={() => setTab("work")}>当前试验</Button><Button role="tab" aria-selected={tab === "records"} appearance={tab === "records" ? "primary" : "subtle"} onClick={() => setTab("records")}>试验记录</Button><Button role="tab" aria-selected={tab === "overview"} appearance={tab === "overview" ? "primary" : "subtle"} onClick={() => void loadOverview()}>保存总览</Button></div><Button icon={<AddRegular />} disabled={Boolean(busy)} onClick={() => setCreateOpen(true)}>新建试验</Button></div>
    {error && <div className="experiment-alert error" role="alert"><span>{error}</span><Button appearance="subtle" aria-label="关闭错误提示" icon={<DismissRegular />} onClick={() => setError(null)} /></div>}
    {notice && <div className="experiment-alert notice" role="status"><span>{notice}</span><Button appearance="subtle" aria-label="关闭状态提示" icon={<DismissRegular />} onClick={() => setNotice(null)} /></div>}
    {loading ? <div className="experiment-empty"><Spinner label="正在恢复试验" /></div> : tab === "records" ? <section className="experiment-records"><header><div><h2>试验记录</h2><p>保留的成果和暂时结束的尝试，都可以重新查看。</p></div><label><input type="checkbox" checked={showEnded} onChange={(event) => setShowEnded(event.target.checked)} />显示已结束</label></header>{experiments.filter((item) => showEnded || item.status !== "ended").map((item) => <button className="experiment-record" key={item.id} disabled={Boolean(busy)} onClick={() => void selectExperiment(item).catch((reason: unknown) => setError(normalizeError(reason)))}><span><strong>{item.title}</strong><small>{item.promptId} · 基础 {item.baseVersion} · {dateLabel(item.updatedAt)}</small></span><span>{item.batches.reduce((count, group) => count + group.images.length, 0)} 张结果 · {item.rating ?? "未评级"}</span><em>{archiveLabel(item)}</em></button>)}{!experiments.length && <p className="experiment-empty">还没有试验。选择一个基础版本开始。</p>}</section> : tab === "overview" ? <section className="experiment-overview"><header><div><h2>保存总览</h2><p>这里区分进行中的工作、历史保存失败和其他待处理资料。本地历史不等于异地备份。</p></div><Button icon={<ArrowClockwiseRegular />} disabled={Boolean(busy)} onClick={() => void loadOverview()}>刷新</Button></header>{overview ? <><div className="experiment-summary-stats"><div><strong>{overview.experiments.filter((item) => item.status === "active" && item.archive.status === "none").length}</strong><span>正在试验</span></div><div><strong>{overview.experiments.filter((item) => item.archive.status === "pending" && !item.archive.supersededBy).length}</strong><span>历史待完成</span></div><div><strong>{overview.pendingRuns.length}</strong><span>旧测试待保存</span></div></div>{overview.experiments.filter((item) => item.archive.status === "pending" && !item.archive.supersededBy).map((item) => <button className="experiment-record pending" key={item.id} onClick={() => void selectExperiment(item).catch((reason: unknown) => setError(normalizeError(reason)))}><span><strong>{item.title}</strong><small>本机已保存 · {item.archive.error ?? "历史记录待重试"}</small></span><span>打开并重试 →</span></button>)}<section className="experiment-overview-items"><h3>本机试验 <small>{overview.experiments.length}</small></h3>{overview.experiments.filter((item) => item.archive.status !== "pending" || item.archive.supersededBy).map((item) => <button className="experiment-record" key={item.id} onClick={() => void selectExperiment(item).catch((reason: unknown) => setError(normalizeError(reason)))}><span><strong>{item.title}</strong><small>{item.promptId} · {dateLabel(item.updatedAt)}</small></span><span>{archiveLabel(item)}</span></button>)}{!overview.experiments.length && <p>还没有试验，选择基础版本即可开始。</p>}</section><OverviewItems title="旧测试记录" items={overview.pendingRuns} /><OverviewItems title="其他未保存资料" items={overview.otherChanges} /><details><summary>维护信息 · {overview.technicalChanges.reduce((count, item) => count + item.fileCount, 0)} 个技术文件</summary><OverviewItems title="技术变化" items={overview.technicalChanges} /></details></> : <p>点击刷新读取实际保存状态。</p>}</section> : !experiment ? <div className="experiment-empty"><h2>从一次试验开始</h2><p>选一个基础版本，边测试边改稿。满意时再保留整轮成果。</p><Button appearance="primary" icon={<AddRegular />} onClick={() => setCreateOpen(true)}>选择基础版本</Button></div> : <>
      <header className="experiment-current-header"><div><span className="experiment-kicker">{families.find((item) => item.promptId === experiment.promptId)?.displayName || families.find((item) => item.promptId === experiment.promptId)?.titleZhCn || experiment.promptId} · 基础 {experiment.baseVersion}</span><h2>{experiment.title}</h2><div className="experiment-save-line" role="status"><span className={experiment.archive.status === "pending" && !forwardedTo ? "warning" : ""}>{busy ?? (dirty ? "编辑尚未保存" : archiveLabel(experiment))}</span><small>{dateLabel(experiment.updatedAt)}</small></div></div><div className="experiment-header-actions">{forwardedTo ? <Button appearance="primary" disabled={Boolean(busy)} onClick={() => void openForwardedExperiment()}>打开新试验</Button> : experiment.archive.status === "pending" ? <Button appearance="primary" disabled={Boolean(busy)} onClick={() => void retain(true)}>重试历史保存</Button> : experiment.status === "retained" ? <><Button appearance="primary" onClick={() => { const version = experiment.archive.primaryReference?.match(/@([^#]+)/)?.[1]; if (version) void createExperiment(experiment.promptId, version); else setError("保留成果缺少版本引用，请在保存总览检查。"); }}>继续优化</Button>{experiment.archive.primaryReference && <Button onClick={() => { const version = experiment.archive.primaryReference?.match(/@([^#]+)/)?.[1]; if (version) onViewVersion?.(experiment.promptId, version); }}>查看保留成果</Button>}</> : experiment.status === "ended" ? <Button appearance="primary" disabled={Boolean(busy)} onClick={() => void mutate("set_status", { status: "active" })}>恢复试验</Button> : <><Button disabled={Boolean(busy) || job?.status === "running"} onClick={async () => { if (ratingDirty && !(await saveRating())) return; await mutate("set_status", { status: "ended" }); }}>结束试验</Button><Button appearance="primary" icon={<CheckmarkRegular />} disabled={Boolean(busy) || job?.status === "running"} onClick={() => setRetainConfirm(true)}>保留这一轮</Button></>}</div></header>
      {forwardedTo && <div className="experiment-alert notice"><span>已转到新试验继续处理。原计划和图片完整保留，此记录不再需要重试。</span></div>}
      {experiment.archive.status === "pending" && !forwardedTo && <div className="experiment-alert warning"><span>整轮资料已在本机保存，历史尚未完成。当前资料已锁定，重试会继续同一份保留计划。{experiment.archive.error}</span><Button disabled={Boolean(busy)} onClick={() => void forkPending()}>复制为可继续修改的试验</Button></div>}
      <div className="experiment-columns"><div className="experiment-main-column">
        <section className="experiment-panel experiment-editor"><header><div><h3>当前稿</h3><p>{currentRevision?.resourceBound ? "编辑规则，完整提示词由当前资源生成" : "中文母版与英文同步稿"} · {experiment.revisions.length} 次内部修订</p></div><Button appearance="subtle" onClick={() => setEditorOpen(!editorOpen)}>{editorOpen ? "收起" : "编辑稿件"}</Button></header>{!editorOpen && <div className="experiment-prompt-summary"><p>{editor?.draft[language] || currentRevision?.draft[language]}</p><Button aria-label="复制当前完整稿" icon={<CopyRegular />} disabled={Boolean(busy)} onClick={async () => { if (!(await saveEditor())) return; try { await copyText(currentExperimentRevision(experimentRef.current!).draft[language]); setNotice("已复制当前保存的完整稿。"); } catch (reason) { setError(normalizeError(reason)); } }}>复制完整稿</Button></div>}{editorOpen && editor && <>
          <div className="experiment-editor-toolbar"><div role="group" aria-label="稿件语言">{(["zh-CN", "en-US"] as const).map((value) => <Button key={value} appearance={language === value ? "primary" : "subtle"} onClick={() => setLanguage(value)}>{value === "zh-CN" ? "中文" : "英文"}</Button>)}</div><Button icon={<CopyRegular />} disabled={Boolean(busy)} onClick={async () => { if (!(await saveEditor())) return; const latest = experimentRef.current!; try { await copyText(currentExperimentRevision(latest).draft[language]); setNotice("已复制保存后的完整提示词。导入结果时请选择对应稿件。"); setNewBatchRevision(latest.currentRevisionId); } catch (reason) { setError(normalizeError(reason)); } }}>复制完整稿</Button><Button appearance="subtle" disabled={!writable || Boolean(busy)} onClick={() => { setDirection("保持当前中文母版的全部规则和内容不变，仅把英文同步为语义等价版本。不要增加其他优化。"); setNotice("英文同步方向已填入右侧，请核对后点击“确认方向并优化”。"); }}>同步英文</Button>{currentRevision?.resourceBound && <Button disabled={!writable || Boolean(busy)} onClick={() => void updateCurrentResources()}>更新当前资源</Button>}<Button appearance="subtle" onClick={() => setRevisionHistory(!revisionHistory)}>修订历史</Button></div>
          {currentRevision?.resourceBound && <label className="experiment-field">规则模块<UnifiedSelect value={moduleKey} onChange={(event) => setModuleKey(event.target.value)}>{Object.keys(editor.ruleSources?.[language] ?? {}).map((key) => <option key={key} value={key}>{key}</option>)}</UnifiedSelect></label>}
          <textarea className="experiment-prompt-editor" aria-label={currentRevision?.resourceBound ? `${language} 规则正文` : `${language} 当前试稿`} readOnly={!writable || conflict} value={currentRevision?.resourceBound ? editor.ruleSources?.[language]?.[moduleKey] ?? "" : editor.draft[language]} onChange={(event) => { const value = event.target.value; setEditor((existing) => existing ? currentRevision?.resourceBound ? { ...existing, ruleSources: { ...existing.ruleSources!, [language]: { ...existing.ruleSources?.[language], [moduleKey]: value } } } : { ...existing, draft: { ...existing.draft, [language]: value } } : existing); }} />
          {conflict && <div className="experiment-conflict" role="alert"><strong>文件已在其他位置改变，本机编辑已保留。</strong><p>当前仓库稿可在下方查看。采用仓库稿前请先复制本机编辑；继续使用本机编辑会以最新仓库修订为基础另存。</p><details><summary>查看仓库当前稿</summary><pre>{currentRevision?.draft[language]}</pre></details><Button onClick={async () => { try { await copyText(currentRevision?.resourceBound ? editor.ruleSources?.[language]?.[moduleKey] ?? "" : editor.draft[language]); setNotice("本机编辑已复制。"); } catch (reason) { setError(normalizeError(reason)); } }}>复制本机编辑</Button><Button onClick={() => { adopt(experiment, true); try { localStorage.removeItem(recoveryKey(experiment.id)); } catch { /* optional */ } }}>采用仓库稿</Button><Button onClick={() => { setConflict(false); setEditor((value) => value ? { ...value, revisionId: experiment.currentRevisionId } : value); }}>继续使用本机编辑</Button></div>}
          <footer><span>{dirty ? "停止输入后自动保存，旧图关联不会变化" : "本机已保存 · 内部修订不会增加版本树节点"}</span><Button icon={<SaveRegular />} disabled={!dirty || Boolean(busy) || !writable || conflict} onClick={() => void saveEditor()}>保存当前稿</Button></footer>
          {currentRevision?.resourceBound && <details><summary>查看生成的完整稿</summary><pre className="experiment-source-preview">{currentRevision.draft[language]}</pre></details>}
          {revisionHistory && <div className="experiment-revisions">{[...experiment.revisions].reverse().map((revision, index) => <div key={revision.id}><span><b>{index === 0 ? "当前" : `修订 ${experiment.revisions.length - index}`}</b><small>{dateLabel(revision.createdAt)} · {revision.reason}</small></span><Button size="small" disabled={!writable || Boolean(busy) || revision.id === experiment.currentRevisionId} onClick={() => void mutate("restore_revision", { revisionId: revision.id }, true)}>恢复为当前稿</Button></div>)}</div>}
        </>}{appliedChange && <details className="experiment-applied-change" open><summary>本次优化：{appliedChange.summary}</summary><div>{diffLines(appliedChange.before[language], appliedChange.after[language]).filter((line) => line.kind !== "same").map((line, index) => <pre key={index} className={line.kind}>{line.kind === "add" ? "+ " : line.kind === "remove" ? "− " : ""}{line.text}</pre>)}</div><Button disabled={!writable || Boolean(busy)} onClick={async () => { const next = await mutate("restore_revision", { revisionId: appliedChange.previousRevisionId }, true); if (next) setAppliedChange(null); }}>恢复优化前的稿</Button></details>}</section>
        <section className="experiment-panel"><header><div><h3>参考图片</h3><p>更换参考时建立新组，历史结果继续使用原来的参考。</p></div><Button icon={<AddRegular />} disabled={!writable || Boolean(busy)} onClick={() => void addReferenceGroup()}>新参考组</Button></header>
          {experiment.referenceGroups.length > 0 && <div className="experiment-group-toolbar"><UnifiedSelect aria-label="参考组" value={referenceGroupId} onChange={(event) => setReferenceGroupId(event.target.value)}>{experiment.referenceGroups.map((group) => <option key={group.id} value={group.id}>{group.title} · {group.images.length} 张</option>)}</UnifiedSelect>{referenceGroup && <Button disabled={!writable || Boolean(busy)} onClick={() => void addReferenceGroup(true)}>复制这组再调整</Button>}</div>}
          {referencedGroupLocked && <p className="experiment-hint">这组已用于测试，图片与职责已锁定。需要调整时选择“复制这组再调整”。</p>}
          <div ref={referenceZone} className={`experiment-drop-zone${referenceGroup && !referencedGroupLocked && writable ? " enabled" : ""}`} onDragOver={(event) => event.preventDefault()} onDrop={(event) => { if (!referencedGroupLocked) browserDrop(event, "reference"); }}>
            <div className="experiment-image-grid">{referenceGroup?.images.map((item, index) => <ExperimentImageCard key={item.id} item={item} repositoryPath={repositoryPath!} isTauri={isTauri} selected={selectedImageIds.includes(item.id)} onSelect={() => setSelectedImageIds((ids) => ids.includes(item.id) ? ids.filter((id) => id !== item.id) : [...ids, item.id])} onOpen={() => void showImage(item)}><UnifiedSelect aria-label={`${item.originalName} 职责`} disabled={!writable || referencedGroupLocked || Boolean(busy)} value={item.role ?? ""} onChange={(event) => void updateImage("reference", item.id, { role: event.target.value })}><option value="">选择职责…</option>{roles.map((role) => <option key={role.id} value={role.id}>{role.label}</option>)}</UnifiedSelect>{!referencedGroupLocked && <div className="experiment-image-order"><button disabled={!writable || Boolean(busy) || index === 0} onClick={() => void updateImage("reference", item.id, {}, -1)} aria-label={`${item.originalName} 前移`}>←</button><button disabled={!writable || Boolean(busy) || index === referenceGroup.images.length - 1} onClick={() => void updateImage("reference", item.id, {}, 1)} aria-label={`${item.originalName} 后移`}>→</button></div>}</ExperimentImageCard>)}</div>
            {!referenceGroup?.images.length && <p className="experiment-drop-hint">{referenceGroup ? "拖入参考图或文件夹，上传后选择职责" : "本轮可以没有参考图；需要时先新建参考组"}</p>}
            <div className="experiment-drop-actions"><Button icon={<ImageAddRegular />} disabled={!writable || !referenceGroup || referencedGroupLocked || Boolean(busy)} onClick={() => void selectFiles("reference")}>添加参考图</Button><Button icon={<FolderOpenRegular />} disabled={!writable || !referenceGroup || referencedGroupLocked || Boolean(busy)} onClick={() => void selectFiles("reference", true)}>文件夹</Button></div>
          </div>
          {referenceGroup && !referencedGroupLocked && <details className="experiment-role-add"><summary>新增可复用职责</summary><div><input aria-label="新参考职责名称" value={newRole} onChange={(event) => setNewRole(event.target.value)} placeholder="例如：场景或局部细节" /><Button disabled={!newRole.trim() || Boolean(busy) || !writable} onClick={() => void addRole()}>保存职责</Button></div></details>}
        </section>
        <section className="experiment-panel experiment-results"><header><div><h3>本轮测试结果 <span>{totalResults}</span></h3><p>可连续追加，同镜头多次重试也全部保留。</p></div><Button icon={<AddRegular />} disabled={!writable || Boolean(busy)} onClick={() => { setNewBatchRevision(experiment.currentRevisionId); setNewBatchGroup(referenceGroupId); setNewBatchOpen(true); }}>新测试批次</Button></header>
          {experiment.batches.length > 0 && <div className="experiment-group-toolbar"><UnifiedSelect aria-label="结果批次" value={batchId} onChange={(event) => { setBatchId(event.target.value); setMoveIds([]); }}>{experiment.batches.map((item) => <option key={item.id} value={item.id}>{item.title} · {item.images.length} 张</option>)}</UnifiedSelect><span>{batch?.revisionId === experiment.currentRevisionId ? "当前稿" : "历史稿"} · {batchGroup?.title ?? "无参考组"}</span></div>}
          {batch && <details className="experiment-batch-details"><summary>实际使用稿与生成信息</summary><p>{batch.revisionId} · {selectedBatchRevision ? dateLabel(selectedBatchRevision.createdAt) : ""}</p><pre>{selectedBatchRevision?.draft[language]}</pre><BatchMetadata key={`${experiment.id}:${batch.id}`} batch={batch} disabled={!writable || Boolean(busy)} onSave={(values) => mutate("update_batch", { batchId: batch.id, ...values }).then(() => undefined)} /></details>}
          <div ref={resultZone} className={`experiment-drop-zone${writable && batch ? " enabled" : ""}`} onDragOver={(event) => event.preventDefault()} onDrop={(event) => browserDrop(event, "result")}><div className="experiment-image-grid result-grid">{batch?.images.map((item, index) => <ExperimentImageCard key={item.id} item={item} repositoryPath={repositoryPath!} isTauri={isTauri} selected={selectedImageIds.includes(item.id)} onSelect={() => setSelectedImageIds((ids) => ids.includes(item.id) ? ids.filter((id) => id !== item.id) : [...ids, item.id])} onOpen={() => void showImage(item)}><input aria-label={`${item.originalName} 镜头标签`} placeholder="镜头标签（可选）" defaultValue={item.shot ?? ""} disabled={!writable || Boolean(busy)} onBlur={(event) => { if (event.target.value !== (item.shot ?? "")) void updateImage("result", item.id, { shot: event.target.value }); }} /><div className="experiment-image-order"><button disabled={!writable || Boolean(busy) || index === 0} onClick={() => void updateImage("result", item.id, {}, -1)} aria-label={`${item.originalName} 前移`}>←</button><button disabled={!writable || Boolean(busy) || index === batch.images.length - 1} onClick={() => void updateImage("result", item.id, {}, 1)} aria-label={`${item.originalName} 后移`}>→</button><label><input type="checkbox" checked={moveIds.includes(item.id)} disabled={!writable || Boolean(busy)} onChange={() => setMoveIds((ids) => ids.includes(item.id) ? ids.filter((id) => id !== item.id) : [...ids, item.id])} />移组</label></div></ExperimentImageCard>)}</div>{!batch?.images.length && <p className="experiment-drop-hint">{batch ? "拖入这次结果，不用修改文件名或补齐机位" : "先新建测试批次，确认本次使用的稿和参考组"}</p>}<div className="experiment-drop-actions"><Button icon={<ImageAddRegular />} disabled={!writable || !batch || Boolean(busy)} onClick={() => void selectFiles("result")}>添加结果</Button><Button icon={<FolderOpenRegular />} disabled={!writable || !batch || Boolean(busy)} onClick={() => void selectFiles("result", true)}>文件夹</Button></div></div>
          {moveIds.length > 0 && <div className="experiment-move"><span>移动 {moveIds.length} 张到</span><UnifiedSelect aria-label="移动到批次" value={moveTarget} onChange={(event) => setMoveTarget(event.target.value)}><option value="">选择正确批次…</option>{experiment.batches.filter((item) => item.id !== batchId).map((item) => <option key={item.id} value={item.id}>{item.title} · {item.revisionId}</option>)}</UnifiedSelect><Button disabled={!moveTarget || Boolean(busy)} onClick={async () => { const next = await mutate("move_images", { sourceBatchId: batchId, targetBatchId: moveTarget, imageIds: moveIds }); if (next) { setMoveIds([]); setNotice("已移动图片，归属已更新。"); } }}>确认移动</Button></div>}
          {importProgress && <div className="experiment-import-progress" role="status"><Spinner size="tiny" /><span>{importProgress}</span><Button onClick={() => { cancelImport.current = true; setImportProgress("本批保存后停止，已保存的图片会保留。"); }}>停止后续导入</Button></div>}
          {importFailures.length > 0 && <details open className="experiment-import-failures"><summary>{importFailures.length} 项未加入</summary>{importFailures.map((item, index) => <p key={`${item.name}:${index}`}><b>{item.name}</b>：{item.error}</p>)}</details>}
          <div className="experiment-rating"><div><h4>整轮满意度</h4><p>按这一轮整体表现判断，不只看最好的一张。</p></div><div className="experiment-grade-buttons" role="group" aria-label="整轮满意度">{([null, ...experimentGrades] as ExperimentRating[]).map((grade) => <Button key={grade ?? "none"} appearance={experiment.rating === grade ? "primary" : "subtle"} disabled={!writable || Boolean(busy)} onClick={() => void saveRating(grade)}>{grade ?? "未评级"}</Button>)}</div><textarea aria-label="整轮反馈" placeholder="一句反馈：哪些已经满意，哪些仍需要调整？" value={feedback} disabled={!writable} onChange={(event) => { setFeedback(event.target.value); setRatingDirty(true); }} onBlur={() => { if (ratingDirty && !busy) void saveRating(); }} /><div className="experiment-feedback-footer"><span>{ratingDirty ? "评价待保存" : "评价不自动触发保留或发布"}</span><Button size="small" disabled={!ratingDirty || Boolean(busy) || !writable} onClick={() => void saveRating()}>保存评价</Button></div></div>
        </section>
      </div><aside className="experiment-side-column">
        <section className="experiment-panel experiment-discussion"><header><div><h3>讨论与优化</h3><p>先讨论，再确认方向。优化后的效果仍需测试。</p></div></header><div className="experiment-message-list" aria-live="polite">{experiment.messages.length ? experiment.messages.map((message) => <div key={message.id} className={`experiment-message ${message.role}`}><b>{message.role === "user" ? "你" : "AI"}</b><p>{message.content}</p></div>) : <div className="experiment-chat-empty">说说本轮哪里不满意，或勾选图片带入讨论。聊天本身不会改稿。</div>}</div>
          <div className="experiment-ai-context"><strong>本次发送范围</strong><span>当前稿、整轮反馈和讨论上下文；图片 {selectedImages.length} 张</span>{selectedImages.length > 0 && <><ul>{selectedImages.map((item) => <li key={item.id}>{item.originalName}</li>)}</ul><button onClick={() => setSelectedImageIds([])}>清除图片选择</button></>}<small>图片卡片的“供 AI 查看”勾选后才发送。</small></div>
          {job && <div className={`experiment-job ${job.status}`} role="status"><span>{job.status === "running" ? "正在处理" : job.status === "complete" ? "已完成" : job.status === "cancelled" ? "已取消" : "未完成"} · {job.progress}</span><small>实际发送 {job.context?.imageCount ?? 0} 张图片 · {job.context?.revisionId}</small>{job.error && <p>{job.error}</p>}{job.status === "running" && <Button size="small" onClick={() => void cancelAi()}>取消任务</Button>}</div>}
          <textarea aria-label="与 AI 讨论" placeholder="描述问题，或讨论下一步怎么改…" value={chat} onChange={(event) => setChat(event.target.value)} disabled={!writable} /><Button appearance="primary" disabled={!writable || !chat.trim() || Boolean(busy) || job?.status === "running"} onClick={() => void startAi("discussion")}>发送讨论</Button>
          <div className="experiment-confirm-direction"><label>确认后的修改方向<textarea aria-label="确认修改方向" placeholder="把讨论确定的目标写在这里，确认后才开始改稿" value={direction} onChange={(event) => setDirection(event.target.value)} disabled={!writable} /></label><Button disabled={!writable || !direction.trim() || Boolean(busy) || job?.status === "running"} icon={<CheckmarkRegular />} onClick={() => void startAi("candidate")}>确认方向并优化</Button><small>通过校验且输入未改变时自动应用，可从修订历史恢复。</small></div>
          {candidate && <div className="experiment-candidate"><h4>待应用优化稿</h4><p>{candidate.summary}</p><ul>{candidate.actualChanges.map((item, index) => <li key={index}>{item}</li>)}</ul><details><summary>查看中英文候选</summary><pre>{candidate.draft["zh-CN"]}</pre><pre>{candidate.draft["en-US"]}</pre></details><Button disabled={!writable || Boolean(busy) || dirty} onClick={() => void applyCandidate(candidate)}>校验并应用</Button></div>}
        </section>
        <section className="experiment-panel experiment-iteration"><header><div><h3>迭代记录</h3><p>改了什么，与真正改善了什么分开记录。</p></div><Button appearance="subtle" onClick={() => setIterationOpen(!iterationOpen)}>{iterationOpen ? "收起" : "编辑"}</Button></header>{iterationOpen ? <><label>为什么修改<textarea value={iteration.reason} disabled={!writable} onChange={(event) => { setIteration({ ...iteration, reason: event.target.value }); setRatingDirty(true); }} /></label>{([["actualChanges", "实际改动"], ["confirmedImprovements", "已确认改善"], ["remainingIssues", "仍需验证或解决"]] as const).map(([key, label]) => <label key={key}>{label}<textarea aria-label={label} value={iteration[key].join("\n")} disabled={!writable} onChange={(event) => { setIteration({ ...iteration, [key]: event.target.value.split("\n") }); setRatingDirty(true); }} onBlur={() => setIteration((value) => ({ ...value, [key]: splitLines(value[key].join("\n")) }))} /></label>)}<Button disabled={!writable || Boolean(busy) || !ratingDirty} onClick={() => void saveRating()}>保存记录</Button></> : <><p>{iteration.reason || "讨论和实际改动会记录在这里，也可以手动补充。"}</p><dl><dt>实际改动</dt><dd>{iteration.actualChanges.length} 项</dd><dt>已确认改善</dt><dd>{iteration.confirmedImprovements.length} 项</dd><dt>仍需验证或解决</dt><dd>{iteration.remainingIssues.length} 项</dd></dl></>}</section>
      </aside></div>
    </>}
    {createOpen && <div className="experiment-modal-backdrop"><section className="experiment-modal" role="dialog" aria-modal="true" aria-label="新建试验"><header><h2>从哪个版本开始？</h2><Button icon={<DismissRegular />} aria-label="关闭新建试验" onClick={() => setCreateOpen(false)} /></header><p>在试验中持续改稿，值得保留时再生成成果节点。</p>{error && <p role="alert" className="experiment-alert error">{error}</p>}<label>家族<UnifiedSelect value={createFamily} onChange={(event) => { setCreateFamily(event.target.value); setCreateVersion(""); }}>{families.map((family) => <option key={family.promptId} value={family.promptId}>{family.displayName || family.titleZhCn}</option>)}</UnifiedSelect></label><label>基础版本<UnifiedSelect value={createVersion} onChange={(event) => setCreateVersion(event.target.value)}>{selectedFamily?.versions.filter((item) => versionIsVisible(item) && item.contentType === "prompt").map((item) => <option key={item.version} value={item.version}>{item.version} · {item.displayName || item.changeSummary || "提示词"}</option>)}</UnifiedSelect></label><label>试验名称（可选）<input value={createTitle} onChange={(event) => setCreateTitle(event.target.value)} placeholder="例如：改善后背光线" /></label><footer><Button onClick={() => setCreateOpen(false)}>取消</Button><Button appearance="primary" disabled={!createVersion || Boolean(busy)} onClick={() => void createExperiment()}>开始试验</Button></footer></section></div>}
    {newBatchOpen && experiment && <div className="experiment-modal-backdrop"><section className="experiment-modal" role="dialog" aria-modal="true" aria-label="建立测试批次"><header><h2>这批图用了哪份稿？</h2><Button icon={<DismissRegular />} aria-label="关闭新批次" onClick={() => setNewBatchOpen(false)} /></header><p>先确认来源，再添加结果。之后也可以给旧批次继续补图。</p>{error && <p role="alert" className="experiment-alert error">{error}</p>}<label>实际使用稿<UnifiedSelect value={newBatchRevision} onChange={(event) => setNewBatchRevision(event.target.value)}>{[...experiment.revisions].reverse().map((revision) => <option key={revision.id} value={revision.id}>{revision.id === experiment.currentRevisionId ? "当前稿" : "历史稿"} · {dateLabel(revision.createdAt)} · {revision.reason}</option>)}</UnifiedSelect></label><label>参考组<UnifiedSelect value={newBatchGroup} onChange={(event) => setNewBatchGroup(event.target.value)}><option value="">无参考图</option>{experiment.referenceGroups.map((group) => <option key={group.id} value={group.id}>{group.title} · {group.images.length} 张</option>)}</UnifiedSelect></label><footer><Button onClick={() => setNewBatchOpen(false)}>取消</Button><Button appearance="primary" disabled={Boolean(busy)} onClick={() => void addBatch()}>建立批次</Button></footer></section></div>}
    {retainConfirm && experiment && <div className="experiment-modal-backdrop"><section className="experiment-modal" role="dialog" aria-modal="true" aria-label="保留整轮成果"><header><h2>保留这一整轮</h2><Button icon={<DismissRegular />} aria-label="关闭保留确认" onClick={() => setRetainConfirm(false)} /></header><p>保存当前完整稿、{experiment.revisions.length} 次内部修订、{experiment.referenceGroups.length} 组参考及全部 {totalResults} 张结果。</p><p>整轮评级：<strong>{experiment.rating ?? "未评级"}</strong>。软件会检查关联并建立本地历史，失败时保留本机资料供重试。</p><p className="experiment-hint">这不会发布或推荐版本，也不代表已经备份到其他位置。</p><footer><Button onClick={() => setRetainConfirm(false)}>继续试验</Button><Button appearance="primary" disabled={Boolean(busy)} onClick={() => void retain()}>确认保留整轮</Button></footer></section></div>}
    {imageViewer && <div className="experiment-modal-backdrop experiment-lightbox" role="dialog" aria-modal="true" aria-label="完整图片" onClick={() => setImageViewer(null)}><Button aria-label="关闭完整图片" icon={<DismissRegular />} onClick={() => setImageViewer(null)} /><img src={imageViewer.url} alt={imageViewer.name} /><span>{imageViewer.name}</span></div>}
    <input hidden ref={inputRef} type="file" multiple accept="image/png,image/jpeg,image/webp" onChange={(event) => { const files = Array.from(event.target.files ?? []); void importSources(files.map((file) => ({ file, name: file.name, bytes: file.size })), fileKind.current); event.target.value = ""; }} />
    <input hidden ref={(node) => { folderInputRef.current = node; node?.setAttribute("webkitdirectory", ""); }} type="file" multiple onChange={(event) => { const files = Array.from(event.target.files ?? []); void importSources(files.map((file) => ({ file, name: file.name, bytes: file.size })), fileKind.current); event.target.value = ""; }} />
  </section>;
}

function archiveLabel(experiment: Experiment) {
  return experiment.archive.status === "complete" ? "已保留 · 本地历史完成" : experiment.archive.status === "pending" ? experiment.archive.supersededBy ? "已转到新试验 · 原记录保留" : "本机已保存 · 历史待完成" : experiment.status === "ended" ? "已结束 · 可恢复" : "本机已保存";
}

function OverviewItems({ title, items }: { title: string; items: ExperimentOverview["pendingRuns"] }) {
  return <section className="experiment-overview-items"><h3>{title} <small>{items.length}</small></h3>{items.length ? items.map((item) => <div key={item.id}><span><strong>{item.title}</strong><small>{item.path}</small></span><span>{item.fileCount} 个文件</span></div>) : <p>当前没有需要处理的项目。</p>}</section>;
}

function ExperimentImageCard({ item, repositoryPath, isTauri, selected, onSelect, onOpen, children }: { item: ExperimentImage; repositoryPath: string; isTauri: boolean; selected: boolean; onSelect: () => void; onOpen: () => void; children: React.ReactNode }) {
  const [url, setUrl] = useState(item.path.startsWith("data:") ? item.path : "");
  const [failed, setFailed] = useState(false);
  const host = useRef<HTMLElement>(null);
  useEffect(() => {
    if (!isTauri || item.path.startsWith("data:")) return;
    let active = true; let requested = false;
    const load = () => {
      if (requested) return; requested = true;
      invoke<{ dataUrl: string }>("get_or_create_thumbnail", { repositoryPath, relativeImagePath: item.path, maxEdge: 512 }).then((result) => { if (active) setUrl(result.dataUrl); }).catch(() => { if (active) setFailed(true); });
    };
    const observer = new IntersectionObserver((entries) => { if (entries.some((entry) => entry.isIntersecting)) { load(); observer.disconnect(); } }, { rootMargin: "160px" });
    if (host.current) observer.observe(host.current);
    return () => { active = false; observer.disconnect(); };
  }, [isTauri, item.path, repositoryPath]);
  return <article ref={host} className={`experiment-image-card${selected ? " ai-selected" : ""}`}><button className="experiment-image-open" aria-label={`查看 ${item.originalName}`} onClick={onOpen}>{url ? <img src={url} alt={item.originalName} loading="lazy" /> : <span>{failed ? "预览未能加载，点击原图" : "图片"}</span>}</button><strong title={item.originalName}>{item.originalName}</strong><div className="experiment-image-controls">{children}</div><label className="experiment-image-ai"><input type="checkbox" checked={selected} onChange={onSelect} />供 AI 查看</label></article>;
}

function BatchMetadata({ batch, disabled, onSave }: { batch: ExperimentBatch; disabled: boolean; onSave: (value: { title: string; platform: string; model: string; executedPrompt: string }) => Promise<void> }) {
  const [value, setValue] = useState({ title: batch.title, platform: batch.platform ?? "", model: batch.model ?? "", executedPrompt: batch.executedPrompt ?? "" });
  return <div className="experiment-batch-metadata">{([["title", "批次名称"], ["platform", "生图平台（可选）"], ["model", "生图模型（可选）"]] as const).map(([key, label]) => <label key={key}>{label}<input value={value[key]} disabled={disabled} onChange={(event) => setValue({ ...value, [key]: event.target.value })} /></label>)}<label>实际生图提示词（可选）<textarea value={value.executedPrompt} disabled={disabled} onChange={(event) => setValue({ ...value, executedPrompt: event.target.value })} /></label><Button disabled={disabled} onClick={() => void onSave(value)}>保存批次信息</Button></div>;
}

async function fileDataUrl(file: File) {
  return new Promise<string>((resolve, reject) => { const reader = new FileReader(); reader.onload = () => resolve(String(reader.result)); reader.onerror = () => reject(new Error(`无法读取 ${file.name}`)); reader.readAsDataURL(file); });
}

type BrowserEntry = { isFile: boolean; isDirectory: boolean; file?: (success: (file: File) => void, error: (reason: unknown) => void) => void; createReader?: () => { readEntries: (success: (entries: BrowserEntry[]) => void, error: (reason: unknown) => void) => void } };
async function browserDroppedFiles(transfer: DataTransfer): Promise<File[]> {
  const entries = Array.from(transfer.items).map((item) => (item as DataTransferItem & { webkitGetAsEntry?: () => BrowserEntry | null }).webkitGetAsEntry?.()).filter(Boolean) as BrowserEntry[];
  if (!entries.length) return Array.from(transfer.files);
  const output: File[] = [];
  const walk = async (entry: BrowserEntry) => {
    if (entry.isFile && entry.file) output.push(await new Promise<File>((resolve, reject) => entry.file!(resolve, reject)));
    if (entry.isDirectory && entry.createReader) {
      const reader = entry.createReader();
      while (true) { const children = await new Promise<BrowserEntry[]>((resolve, reject) => reader.readEntries(resolve, reject)); if (!children.length) break; for (const child of children) await walk(child); }
    }
  };
  for (const entry of entries) await walk(entry);
  return output;
}
