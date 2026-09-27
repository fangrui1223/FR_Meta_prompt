import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { Button, Spinner } from "@fluentui/react-components";
import { AddRegular, ArrowClockwiseRegular, ArrowDownRegular, ArrowUpRegular, DeleteRegular, DismissRegular, EditRegular, HistoryRegular, ImageRegular, PlayRegular } from "@fluentui/react-icons";
import { UnifiedSelect } from "./UnifiedSelect";
import {
  COMPANION_TROUSER_FIELDS, emptyCompanionTrousers, standardLabel, CURRENT_RESOURCES_CHANGED, errorMessage, factFields, FLAG_FIELDS, FRAMING_LABELS,
  localized, notifyResourceChange, ORIENTATION_LABELS, READINESS_LABELS, RESOURCE_TYPES,
  resourceSummary, resourceTitle, UPDATE_STATUS_LABELS,
  type ActionFacts, type ActionFlags, type Bilingual, type ResourceCardStandard,
  type CurrentResource, type CurrentResourceType, type CurrentResourceUsage, type UpdateJob,
} from "./currentResourceTypes";
import "./ResourceCompositionWorkspace.css";

type Props = { repositoryPath: string | null; isTauri: boolean; onBrowseLegacy: () => void };
type CreatableResourceType = "action_card" | "fit_card";
type NewResourceInput = { resourceType: CreatableResourceType; titleZh: string; sourceFiles: string[]; userNotes: string };
type ResourceImagesInput = { sourceFiles: string[]; mode: "replace" | "append"; userNotes: string };
const canChangeImages = (resource: CurrentResource) => !resource.archived && (resource.resource_type === "action_card" || (resource.resource_type === "fit_card" && resource.fit?.kind !== "neutral_baseline"));

export function CurrentResourceWorkspace({ repositoryPath, isTauri, onBrowseLegacy }: Props) {
  const [resources, setResources] = useState<CurrentResource[]>([]);
  const [ruleBase, setRuleBase] = useState<ResourceCardStandard | undefined>();
  const [type, setType] = useState<CurrentResourceType>("action_card");
  const [query, setQuery] = useState("");
  const [showArchived, setShowArchived] = useState(false);
  const [deleting, setDeleting] = useState<CurrentResource | null>(null);
  const [changingImages, setChangingImages] = useState<CurrentResource | null>(null);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [editing, setEditing] = useState<CurrentResource | null>(null);
  const [creating, setCreating] = useState<{ type: CreatableResourceType; pickImages: boolean } | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [loadError, setLoadError] = useState("");
  const [message, setMessage] = useState("");
  const [job, setJob] = useState<UpdateJob | null>(null);
  const [jobId, setJobId] = useState<string | null>(null);
  const [jobError, setJobError] = useState("");
  const mounted = useRef(true);
  const jobStorageKey = `yuancipu-resource-update:${repositoryPath ?? "preview"}`;
  const running = jobId !== null && (!job || job.status === "queued" || job.status === "running");
  const visible = resources.filter((resource) => Boolean(resource.archived) === showArchived && resource.resource_type === type && `${resource.id} ${resourceTitle(resource)} ${resourceSummary(resource)}`.toLowerCase().includes(query.trim().toLowerCase()));

  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  const refresh = useCallback(async () => {
    if (!isTauri || !repositoryPath) { setLoading(false); return; }
    try {
      const [nextResources, standard] = await Promise.all([
        invoke<CurrentResource[]>("list_current_resources", { repositoryPath, includeArchived: true }),
        invoke<ResourceCardStandard>("get_resource_card_standard", { repositoryPath }),
      ]);
      if (!mounted.current) return;
      setResources(nextResources);
      setSelectedIds((current) => current.filter((id) => nextResources.some((resource) => resource.id === id && !resource.archived)));
      setRuleBase(standard);
      setLoadError("");
    } catch (reason) { if (mounted.current) { setRuleBase(undefined); setLoadError(errorMessage(reason)); } }
    finally { if (mounted.current) setLoading(false); }
  }, [isTauri, repositoryPath]);

  useEffect(() => { void refresh(); }, [refresh]);
  useEffect(() => {
    const handler = () => { void refresh(); };
    window.addEventListener(CURRENT_RESOURCES_CHANGED, handler);
    let dispose: (() => void) | undefined;
    let active = true;
    if (isTauri) void listen<{ paths: string[] }>("repository-files-changed", ({ payload }) => {
      if (payload.paths.some((path) => path.startsWith("resources/") || path.startsWith("config/resource-card-standard") || path.startsWith("docs/resource-standards/") || path.startsWith("schemas/yuancipu/modular-resources/current-resource"))) handler();
    }).then((unlisten) => { if (active) dispose = unlisten; else unlisten(); }).catch(() => { /* Explicit refresh remains available. */ });
    return () => { active = false; dispose?.(); window.removeEventListener(CURRENT_RESOURCES_CHANGED, handler); };
  }, [isTauri, refresh]);

  useEffect(() => {
    try { setJobId(localStorage.getItem(jobStorageKey)); } catch { setJobId(null); }
    setJob(null);
  }, [jobStorageKey]);

  useEffect(() => {
    if (!isTauri || !repositoryPath || !jobId) return;
    let active = true;
    let timer: number | undefined;
    let lastSuccesses = "";
    const poll = async () => {
      try {
        const next = await invoke<UpdateJob>("get_resource_update_job", { repositoryPath, jobId });
        if (!active) return;
        setJob(next); setJobError("");
        const successes = next.items.filter((item) => item.status === "updated").map((item) => item.id).join("|");
        if (successes !== lastSuccesses) { lastSuccesses = successes; notifyResourceChange(); }
        if (next.status === "completed" || next.status === "cancelled") {
          try { localStorage.removeItem(jobStorageKey); } catch { /* A finished job is still shown in this view. */ }
          setJobId(null);
          void refresh();
          return;
        }
      } catch (reason) { if (active) setJobError(`任务状态暂时无法读取：${errorMessage(reason)}。尚未确认写回结果。`); }
      if (active) timer = window.setTimeout(() => { void poll(); }, 1800);
    };
    void poll();
    return () => { active = false; window.clearTimeout(timer); };
  }, [isTauri, repositoryPath, jobId, jobStorageKey, refresh]);

  async function startUpdate(ids: string[]) {
    if (!repositoryPath || !ruleBase || ids.length === 0 || running) return;
    setBusy(true); setError(""); setJobError("");
    try {
      const next = await invoke<UpdateJob>("start_resource_update", { repositoryPath, ids, expectedStandardHash: ruleBase.content_hash });
      if (!mounted.current) return;
      setJob({ ...next, status: next.status ?? "queued", items: next.items ?? ids.map((id) => ({ id, status: "queued" as const })) });
      setJobId(next.job_id);
      try { localStorage.setItem(jobStorageKey, next.job_id); } catch { /* Background execution does not depend on localStorage. */ }
      setMessage("更新任务已启动；只有通过校验并写回的卡片才会显示“已更新”。");
    } catch (reason) { if (mounted.current) setError(errorMessage(reason)); }
    finally { if (mounted.current) setBusy(false); }
  }

  async function setArchived(resource: CurrentResource, archived: boolean, usage?: CurrentResourceUsage) {
    if (!repositoryPath) throw new Error("请先连接仓库。");
    setBusy(true); setError("");
    try {
      await invoke<CurrentResource>("set_current_resource_archived", { repositoryPath, id: resource.id, archived, expectedRevision: resource.revision, expectedHash: resource.content_hash, ...(usage ? { expectedUsageHash: usage.usage_hash } : {}) });
      if (!mounted.current) return;
      setDeleting(null);
      setSelectedIds((ids) => ids.filter((id) => id !== resource.id));
      setMessage(archived ? `${resource.id} 已移入“已删除”，可随时恢复。原图与已有融合成品保留。` : `${resource.id} 已恢复到资源卡库；受影响组合需重新检查。`);
      notifyResourceChange();
    } finally { if (mounted.current) setBusy(false); }
  }

  async function restore(resource: CurrentResource) {
    try { await setArchived(resource, false); }
    catch (reason) { if (mounted.current) setError(errorMessage(reason)); }
  }

  async function changeImages(resource: CurrentResource, input: ResourceImagesInput, organize: boolean) {
    if (!repositoryPath) throw new Error("请先连接仓库。");
    setBusy(true); setError("");
    try {
      const result = await invoke<{ card: CurrentResource }>("update_current_resource_images", { repositoryPath, id: resource.id, ...input, expectedRevision: resource.revision, expectedHash: resource.content_hash });
      if (!mounted.current) return;
      setChangingImages(null);
      setEditing((current) => current?.id === resource.id ? (organize ? null : result.card) : current);
      setMessage(`${resource.id} 参考图已更新，待重新整理。原图保留，可用“撤销一次”恢复上一步内容。`);
      notifyResourceChange();
      if (organize) await startUpdate([resource.id]);
    } finally { if (mounted.current) setBusy(false); }
  }

  async function createResource(input: NewResourceInput, organize: boolean) {
    if (!repositoryPath) throw new Error("请先连接仓库。");
    setBusy(true); setError("");
    try {
      const result = await invoke<{ card: CurrentResource }>("create_current_resource", { repositoryPath, ...input });
      if (!mounted.current) return;
      setCreating(null);
      setType(input.resourceType); setQuery(""); setShowArchived(false);
      setSelectedIds([result.card.id]);
      setMessage(`${result.card.id} 已创建，待整理。${input.sourceFiles.length ? "参考图已保存在资源库中。" : "可手动填写资源事实。"}`);
      notifyResourceChange();
      if (organize) await startUpdate([result.card.id]);
      else setEditing(result.card);
    } finally { if (mounted.current) setBusy(false); }
  }

  async function edit(resource: CurrentResource) {
    if (!repositoryPath) return;
    setBusy(true); setError("");
    try { const detail = await invoke<CurrentResource>("read_current_resource", { repositoryPath, id: resource.id }); if (mounted.current) setEditing(detail); }
    catch (reason) { if (mounted.current) setError(errorMessage(reason)); }
    finally { if (mounted.current) setBusy(false); }
  }

  async function undo(resource: CurrentResource) {
    if (!repositoryPath) return;
    setBusy(true); setError("");
    try {
      await invoke<CurrentResource>("undo_current_resource", { repositoryPath, id: resource.id, expectedRevision: resource.revision, expectedHash: resource.content_hash });
      if (mounted.current) setMessage(`${resource.id} 已恢复更新前内容；受影响组合需重新检查。`);
      notifyResourceChange();
    } catch (reason) { if (mounted.current) setError(errorMessage(reason)); }
    finally { if (mounted.current) setBusy(false); }
  }

  function createActionSet() {
    let sequence = 1;
    while (resources.some((item) => item.id === `ASET-CUSTOM-${String(sequence).padStart(3, "0")}`)) sequence++;
    setEditing({ schema_version: 2, id: `ASET-CUSTOM-${String(sequence).padStart(3, "0")}`, resource_type: "action_set", revision: 0, content_hash: "", title: { "zh-CN": "", "en-US": "" }, origin_reference: null, source_asset_references: [], readiness: "ready", unknowns: [], update_summary: "", members: [], strategy: "base_rotation" });
  }

  async function cancelJob() {
    if (!repositoryPath || !jobId) return;
    try { await invoke("cancel_resource_update", { repositoryPath, jobId }); setMessage("已请求取消；正在写回的结果以任务最终状态为准。"); }
    catch (reason) { setJobError(errorMessage(reason)); }
  }

  return <section className="rc-workspace" aria-label="资源卡库">
    <div className="rc-intro"><div><h2>一张卡，一份当前内容</h2><p>管理全部动作卡、动作集与版型卡。上传参考图或填写事实，中文与英文共同生成摘要和融合正文。</p></div><Button icon={<HistoryRegular />} aria-label="旧版本与来源图" onClick={onBrowseLegacy}>旧版本与来源图</Button></div>
    {!isTauri && <p className="rc-notice">浏览器为界面预览。请在桌面软件连接仓库后查看、更新和保存真实资源。</p>}
    {!showArchived && <section className="rc-rule-panel" aria-label="资源卡维护规范">
      <div className="rc-standard-summary"><strong>资源卡维护规范</strong><span>{ruleBase ? standardLabel(ruleBase) : "规范尚未加载"}</span><small>{ruleBase ? `资源格式 ${ruleBase.resource_format} · ${ruleBase.standard_id}` : "请刷新并检查规范配置"}</small></div>
      <p>动作与版型按独立规范整理，提示词升级不会自动改变规范。清楚原图可用于纠错；未知事实保留。具体版本兼容性在“组合与融合”中检查。</p>
      <Button appearance="primary" icon={<PlayRegular />} aria-label="按当前规范更新所选资源" disabled={!isTauri || !ruleBase || !selectedIds.length || busy || running} onClick={() => void startUpdate(selectedIds)}>按当前规范更新{selectedIds.length ? `（${selectedIds.length}）` : ""}</Button>
    </section>}
    <div className="rc-library-state" role="group" aria-label="资源卡状态"><Button appearance={!showArchived ? "primary" : "subtle"} onClick={() => { setShowArchived(false); setSelectedIds([]); }}>资源卡</Button><Button appearance={showArchived ? "primary" : "subtle"} onClick={() => { setShowArchived(true); setSelectedIds([]); }}>已删除 {resources.filter((resource) => resource.archived).length}</Button>{showArchived && <span>删除的卡片可以恢复，原图与已有成品保留。</span>}</div>
    <div className="rc-toolbar"><div className="rc-type-tabs" role="group" aria-label="资源卡类型">{RESOURCE_TYPES.map((item) => <Button key={item.value} appearance={type === item.value ? "primary" : "subtle"} onClick={() => { setType(item.value); setQuery(""); }}>{item.label} {resources.filter((resource) => resource.resource_type === item.value && Boolean(resource.archived) === showArchived).length}</Button>)}</div><input className="rc-search" type="search" aria-label="搜索资源卡" placeholder="搜索 ID、名称或资源事实" value={query} onChange={(event) => setQuery(event.target.value)} />{!showArchived && (type === "action_set" ? <Button icon={<AddRegular />} aria-label="新增动作集" disabled={!isTauri || !repositoryPath || busy} onClick={createActionSet}>新增动作集</Button> : <><Button icon={<AddRegular />} disabled={!isTauri || !repositoryPath || busy} onClick={() => setCreating({ type, pickImages: false })}>新增{type === "action_card" ? "动作卡" : "版型卡"}</Button><Button icon={<ImageRegular />} disabled={!isTauri || !repositoryPath || busy} onClick={() => setCreating({ type, pickImages: true })}>上传{type === "action_card" ? "动作" : "版型"}参考图</Button></>)}<Button icon={<ArrowClockwiseRegular />} aria-label="刷新资源卡" disabled={loading || busy} onClick={() => void refresh()}>刷新</Button></div>
    {!showArchived && <div className="rc-selection-bar"><label><input type="checkbox" checked={visible.length > 0 && visible.every((resource) => selectedIds.includes(resource.id))} onChange={(event) => setSelectedIds((current) => event.target.checked ? [...new Set([...current, ...visible.map((resource) => resource.id)])] : current.filter((id) => !visible.some((resource) => resource.id === id)))} />选择当前列表</label><span>已选 {selectedIds.length} 张 · 显示 {visible.length} 张</span>{selectedIds.length > 0 && <Button size="small" appearance="subtle" onClick={() => setSelectedIds([])}>清空选择</Button>}</div>}
    {loadError && <p className="rc-error" role="alert">{loadError}</p>}{error && <p className="rc-error" role="alert">{error}</p>}{message && <p className="rc-notice" role="status">{message}</p>}
    {job && <section className="rc-job-panel" aria-label="资源更新结果"><header><div><h3>{job.status === "completed" ? "本次更新已结束" : job.status === "cancelled" ? "更新已取消" : "Codex 更新任务"}</h3><p>{job.standard_id ? `规范 ${job.standard_id} · 修订 ${job.standard_revision} · 资源格式 ${job.resource_format ?? 2}。` : job.base_prompt_id && job.base_version ? `历史任务基准 ${job.base_prompt_id}@${job.base_version} · 资源格式 ${job.resource_format ?? 2}。` : ""}逐卡校验与写回；一张失败不会撤销其他成功卡。</p></div>{running && <Button onClick={() => void cancelJob()}>取消未完成项</Button>}</header><ul>{(job.items ?? []).map((item) => <li key={item.id}><strong>{item.id}</strong><span className={`rc-badge ${item.status}`}>{UPDATE_STATUS_LABELS[item.status] ?? item.status}</span><p>{item.message}</p></li>)}</ul></section>}
    {jobError && <p className="rc-error" role="alert">{jobError}</p>}
    {loading ? <div className="rc-empty"><Spinner label="正在读取当前资源…" /></div> : visible.length === 0 ? <div className="rc-empty"><h3>{query ? "没有符合搜索的资源" : `尚无${RESOURCE_TYPES.find((item) => item.value === type)?.label}`}</h3><p>{query ? "试试其他名称、ID 或资源事实。" : showArchived ? "这里会保留移入“已删除”的资源卡，恢复后即可重新使用。" : type === "action_set" ? "新增动作集后选择成员，卡片正文仍独立维护。" : "点击新增卡片，或上传参考图后交给 Codex 按当前规范整理。"}</p></div> : <div className="rc-resource-grid">{visible.map((resource) => <article className="rc-resource-card" key={resource.id}>
      <div className="rc-card-top"><label>{!showArchived && <input type="checkbox" aria-label={`选择 ${resourceTitle(resource)}`} checked={selectedIds.includes(resource.id)} onChange={(event) => setSelectedIds((current) => event.target.checked ? [...current, resource.id] : current.filter((id) => id !== resource.id))} />}<code>{resource.id}</code></label><span className={`rc-badge ${resource.archived ? "archived" : resource.readiness}`}>{resource.archived ? "已删除" : READINESS_LABELS[resource.readiness]}</span></div>
      <ResourceThumbnail resource={resource} repositoryPath={repositoryPath} isTauri={isTauri} />
      <div className="rc-card-content"><h3>{resourceTitle(resource)}</h3><div className="rc-card-meta"><span>格式 {resource.schema_version} · 修订 {resource.revision}</span>{resource.facts && <span>{resource.schema_version === 3 ? "完整动作" : (FRAMING_LABELS[resource.facts.native_framing ?? "unknown"] ?? resource.facts.native_framing)} · {ORIENTATION_LABELS[resource.facts.orientation] ?? resource.facts.orientation}</span>}</div><p className="rc-card-summary">{resourceSummary(resource) || "尚未整理资源事实，等待按当前规范更新。"}</p>{resource.source_review_required && <p className="rc-card-unknown">参考图已更新，待重新整理</p>}{Boolean(resource.unknowns?.length) && <p className="rc-card-unknown">待补充：{resource.unknowns.join("；")}</p>}{resource.update_summary && <p className="rc-card-update">{localized(resource.update_summary)}</p>}</div>
      <footer>{resource.archived ? <Button icon={<HistoryRegular />} aria-label={`恢复 ${resource.id}`} size="small" disabled={busy} onClick={() => void restore(resource)}>恢复卡片</Button> : <><Button icon={<EditRegular />} aria-label={`查看与编辑 ${resource.id}`} size="small" disabled={busy} onClick={() => void edit(resource)}>查看与编辑</Button><Button size="small" disabled={busy || running || !ruleBase} onClick={() => void startUpdate([resource.id])}>更新</Button>{canChangeImages(resource) && <Button icon={<ImageRegular />} aria-label={`更换或补充参考图 ${resource.id}`} size="small" disabled={busy} onClick={() => setChangingImages(resource)}>更换／补充参考图</Button>}<Button size="small" appearance="subtle" disabled={busy || !resource.undo_available} onClick={() => void undo(resource)}>撤销一次</Button><Button icon={<DeleteRegular />} size="small" appearance="subtle" aria-label={`删除 ${resource.id}`} disabled={busy} onClick={() => setDeleting(resource)}>删除</Button></>}</footer>
    </article>)}</div>}
    {creating && <CreateResourceDialog resourceType={creating.type} pickImagesOnOpen={creating.pickImages} ruleBase={ruleBase} canOrganize={Boolean(ruleBase) && !running} onClose={() => setCreating(null)} onCreate={createResource} />}
    {editing && repositoryPath && <CurrentResourceEditor resource={editing} resources={resources} repositoryPath={repositoryPath} isTauri={isTauri} onChangeImages={() => setChangingImages(editing)} onCreateReferenceFit={() => { setEditing(null); setCreating({ type: "fit_card", pickImages: false }); }} onClose={() => setEditing(null)} onSaved={(saved) => { setEditing(saved); setMessage(`${saved.id} 已保存修订 ${saved.revision}；受影响组合需重新检查。`); notifyResourceChange(); }} />}
    {deleting && repositoryPath && <DeleteResourceDialog resource={deleting} repositoryPath={repositoryPath} onClose={() => setDeleting(null)} onConfirm={(resource, usage) => setArchived(resource, true, usage)} />}
    {changingImages && repositoryPath && <ResourceImagesDialog resource={changingImages} repositoryPath={repositoryPath} isTauri={isTauri} ruleBase={ruleBase} canOrganize={Boolean(ruleBase) && !running} onClose={() => setChangingImages(null)} onSave={(input, organize) => changeImages(changingImages, input, organize)} />}
  </section>;
}


function CreateResourceDialog({ resourceType, pickImagesOnOpen, ruleBase, canOrganize, onClose, onCreate }: {
  resourceType: CreatableResourceType; pickImagesOnOpen: boolean; ruleBase?: ResourceCardStandard; canOrganize: boolean;
  onClose: () => void; onCreate: (input: NewResourceInput, organize: boolean) => Promise<void>;
}) {
  const label = resourceType === "action_card" ? "动作卡" : "版型卡";
  const [title, setTitle] = useState("");
  const [sourceFiles, setSourceFiles] = useState<string[]>([]);
  const [notes, setNotes] = useState("");
  const [saving, setSaving] = useState(false);
  const [picking, setPicking] = useState(false);
  const [error, setError] = useState("");
  const dialogRef = useRef<HTMLElement>(null);
  const didInitialPick = useRef(false);
  const active = useRef(true);
  async function pickImages() {
    setPicking(true); setError("");
    try {
      const selected = await open({ multiple: true, directory: false, title: `选择${label}参考图`, filters: [{ name: "参考图片", extensions: ["jpg", "jpeg", "png", "webp"] }] });
      if (active.current && selected) {
        const next = [...new Set([...sourceFiles, ...(Array.isArray(selected) ? selected : [selected])])];
        if (next.length > 20) setError("一张卡最多关联 20 张参考图，请减少本次选择。");
        else setSourceFiles(next);
      }
    } catch (reason) { if (active.current) setError(errorMessage(reason)); }
    finally { if (active.current) setPicking(false); }
  }
  useEffect(() => {
    active.current = true;
    const before = document.activeElement as HTMLElement | null;
    dialogRef.current?.querySelector<HTMLInputElement>("input")?.focus();
    if (pickImagesOnOpen && !didInitialPick.current) { didInitialPick.current = true; void pickImages(); }
    return () => { active.current = false; before?.focus(); };
  }, []);
  async function create(organize: boolean) {
    if (!title.trim() || saving || picking) return;
    setSaving(true); setError("");
    try { await onCreate({ resourceType, titleZh: title.trim(), sourceFiles, userNotes: notes.trim() }, organize); }
    catch (reason) { if (active.current) setError(errorMessage(reason)); }
    finally { if (active.current) setSaving(false); }
  }
  return <div className="rc-editor-backdrop"><section className="rc-editor rc-create-dialog" role="dialog" aria-modal="true" aria-label={`新增${label}`} ref={dialogRef} tabIndex={-1} onKeyDown={(event) => {
    if (event.key === "Escape" && !saving && !picking) onClose();
    if (event.key !== "Tab") return;
    const elements = Array.from(dialogRef.current?.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), textarea:not(:disabled), [tabindex="0"]') ?? []).filter((element) => element.offsetParent !== null);
    const first = elements[0]; const last = elements[elements.length - 1];
    if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus(); }
    else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus(); }
  }}>
    <header><div><h2>新增{label}</h2><p>上传参考图或填写补充事实，再整理为可编辑的资源卡。</p></div><Button icon={<DismissRegular />} aria-label="关闭新增卡片" disabled={saving || picking} onClick={onClose} /></header>
    <div className="rc-editor-scroll">
      <label className="rc-create-field"><span>卡片名称</span><input aria-label="新卡片名称" maxLength={200} placeholder={resourceType === "action_card" ? "例如：侧身倚靠，单手自然垂落" : "例如：卫衣 ins 宽松慵懒感 V1"} value={title} disabled={saving} onChange={(event) => setTitle(event.target.value)} /></label>
      <section className="rc-create-sources"><header><div><h3>参考图{sourceFiles.length ? `（${sourceFiles.length} / 20）` : ""}</h3><p>{resourceType === "action_card" ? "多图须描述同一套动作，分别的动作请分别建卡。" : "多图须属于同一种版型，可补充不同视角。"}支持 JPG、PNG、WebP；最多 20 张，单张 30 MB、总计 100 MB。原图复制后保留。</p></div><Button icon={<ImageRegular />} disabled={saving || picking} onClick={() => void pickImages()}>{picking ? "选择中…" : "上传参考图"}</Button></header>
        {sourceFiles.length > 0 ? <ul>{sourceFiles.map((path) => <li key={path}><span title={path}>{path.split(/[\\/]/).pop()}</span><Button size="small" appearance="subtle" disabled={saving} onClick={() => setSourceFiles((current) => current.filter((item) => item !== path))}>移除</Button></li>)}</ul> : <p className="rc-muted">也可以暂不上传，创建后手动填写字段。</p>}
      </section>
      <label className="rc-creation-notes"><span>提炼要求／补充说明（可选）</span><textarea aria-label="新卡片补充说明" rows={4} maxLength={4000} placeholder={resourceType === "action_card" ? "补充已知动作事实、参考中看不清的条件或需要保留的动作关系。" : "写明适用服装范围、宽松关系与可见落点；例如适用拉链、套头及连帽长袖卫衣。"} value={notes} disabled={saving} onChange={(event) => setNotes(event.target.value)} /><small>最多 4000 字。说明供 Codex 整理使用，缺少证据的事实会标记待补充。</small></label>
      <p className="rc-notice">{resourceType === "action_card" ? "同一卡片保存一套完整动作；不补造看不到的肢体，不复制场景、静态发型或道具款式。" : "版型只提取衣长、肩部、袖管、袖长和衣身松量。实际商品的设计结构继续优先。"}{ruleBase ? ` 本次整理依据 ${standardLabel(ruleBase)}，资源格式 ${ruleBase.resource_format}。` : " 尚未加载独立维护规范，可先创建并编辑。"}</p>
      {!canOrganize && ruleBase && <p className="rc-muted">当前更新任务结束后，可从卡片上的“更新”继续整理。</p>}
    </div>
    {error && <p className="rc-error" role="alert">{error}</p>}
    <footer><span>{saving ? "正在创建…" : "新卡片先标记为待补充，通过校验后再显示可用。"}</span><div><Button disabled={saving || picking} onClick={onClose}>取消</Button><Button disabled={saving || picking || !title.trim()} onClick={() => void create(false)}>创建并编辑</Button><Button appearance="primary" icon={<PlayRegular />} disabled={saving || picking || !title.trim() || !canOrganize} onClick={() => void create(true)}>创建并按当前规范整理</Button></div></footer>
  </section></div>;
}

export function ResourceThumbnail({ resource, repositoryPath, isTauri }: { resource: CurrentResource; repositoryPath: string | null; isTauri: boolean }) {
  const [source, setSource] = useState<string | null>(null);
  const [expanded, setExpanded] = useState(false);
  useEffect(() => {
    let active = true;
    setSource(null);
    if (isTauri && repositoryPath && resource.thumbnail_path) void invoke<{ dataUrl: string }>("get_or_create_thumbnail", { repositoryPath, relativeImagePath: resource.thumbnail_path, maxEdge: 600 }).then((thumbnail) => { if (active) setSource(thumbnail.dataUrl); }).catch(() => { /* The source entry remains visible when the image is missing. */ });
    return () => { active = false; };
  }, [isTauri, repositoryPath, resource.thumbnail_path]);
  if (!source) return null;
  return <><button type="button" className="rc-thumbnail" aria-label={`查看 ${resourceTitle(resource)} 参考图`} onClick={() => setExpanded(true)}><img src={source} alt={`${resourceTitle(resource)} 参考图`} /><span><ImageRegular />参考图</span></button>{expanded && <div className="rc-image-backdrop" role="dialog" aria-modal="true" aria-label="参考图预览" onClick={() => setExpanded(false)}><Button className="rc-image-close" icon={<DismissRegular />} onClick={() => setExpanded(false)}>关闭</Button><img src={source} alt={`${resourceTitle(resource)} 参考图`} onClick={(event) => event.stopPropagation()} /></div>}</>;
}

const emptyPair = (): Bilingual => ({ "zh-CN": "", "en-US": "" });
function BilingualField({ label, hint, value, onChange, compact = false }: { label: string; hint?: string; value?: Bilingual; onChange: (value: Bilingual) => void; compact?: boolean }) {
  return <fieldset className="rc-bilingual-field"><legend>{label}</legend>{hint && <p>{hint}</p>}<div>{(["zh-CN", "en-US"] as const).map((language) => <label key={language}><span>{language === "zh-CN" ? "中文母版" : "English · 语义同步"}</span>{compact ? <input value={value?.[language] ?? ""} onChange={(event) => onChange({ ...(value ?? emptyPair()), [language]: event.target.value })} /> : <textarea rows={3} value={value?.[language] ?? ""} onChange={(event) => onChange({ ...(value ?? emptyPair()), [language]: event.target.value })} />}</label>)}</div></fieldset>;
}

function CurrentResourceEditor({ resource, resources, repositoryPath, isTauri, onClose, onSaved, onChangeImages, onCreateReferenceFit }: { resource: CurrentResource; resources: CurrentResource[]; repositoryPath: string; isTauri: boolean; onClose: () => void; onSaved: (saved: CurrentResource) => void; onChangeImages: () => void; onCreateReferenceFit: () => void }) {
  const [candidate, setCandidate] = useState<CurrentResource>(() => structuredClone(resource));
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const [previewLanguage, setPreviewLanguage] = useState<keyof Bilingual>("zh-CN");
  const [memberQuery, setMemberQuery] = useState("");
  const dialogRef = useRef<HTMLElement>(null);
  const dirty = JSON.stringify(candidate) !== JSON.stringify(resource);
  useEffect(() => { setCandidate(structuredClone(resource)); }, [resource]);
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    dialogRef.current?.focus();
    return () => { before?.focus(); };
  }, []);
  function setFact(key: keyof ActionFacts, value: string | Bilingual) { setCandidate((current) => ({ ...current, facts: { ...(current.facts ?? {}), [key]: value } as ActionFacts })); }
  function moveMember(index: number, delta: number) {
    const members = [...(candidate.members ?? [])];
    if (index + delta < 0 || index + delta >= members.length) return;
    [members[index], members[index + delta]] = [members[index + delta], members[index]];
    setCandidate((current) => ({ ...current, members }));
  }
  async function save() {
    setSaving(true); setError("");
    try {
      const body = { ...candidate, unknowns: [...new Set((candidate.unknowns ?? []).map((item) => item.trim()).filter(Boolean))] };
      delete body.legacy_input; delete body.thumbnail_path; delete body.undo_available;
      const saved = await invoke<CurrentResource>("save_current_resource", { repositoryPath, candidate: body, expectedRevision: resource.revision, expectedHash: resource.content_hash });
      onSaved(saved);
    } catch (reason) { setError(errorMessage(reason)); }
    finally { setSaving(false); }
  }
  const actionChoices = resources.filter((item) => !item.archived && item.resource_type === "action_card" && `${item.id} ${resourceTitle(item)}`.toLowerCase().includes(memberQuery.toLowerCase()));
  return <div className="rc-editor-backdrop"><section className="rc-editor" role="dialog" aria-modal="true" aria-label={`编辑 ${resource.id}`} ref={dialogRef} tabIndex={-1} onKeyDown={(event) => {
      if (event.key === "Escape" && !dirty && !saving) onClose();
      if (event.key !== "Tab") return;
      const elements = Array.from(dialogRef.current?.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), textarea:not(:disabled), [tabindex="0"]') ?? []).filter((element) => element.offsetParent !== null);
      const first = elements[0]; const last = elements[elements.length - 1];
      if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus(); }
      else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus(); }
    }}>
    <header><div><code>{resource.id} · 修订 {resource.revision}</code><h2>{resourceTitle(resource)}</h2><p>中文与英文共同维护；保存会检查字段、来源及并发变化。</p></div><Button icon={<DismissRegular />} aria-label="关闭资源编辑" disabled={saving || dirty} onClick={onClose} /></header>
    <div className="rc-editor-scroll">
      <BilingualField label="名称" compact value={candidate.title} onChange={(title) => setCandidate((current) => ({ ...current, title }))} />
      {candidate.resource_type === "action_card" && <>
        <div className="rc-field-row">{candidate.schema_version !== 3 && <label><span>旧卡原生景别</span><UnifiedSelect aria-label="原生景别" value={candidate.facts?.native_framing ?? "unknown"} onChange={(event) => setFact("native_framing", event.target.value)}>{Object.entries(FRAMING_LABELS).map(([value, label]) => <option value={value} key={value}>{label}</option>)}</UnifiedSelect></label>}<label><span>身体朝向</span><UnifiedSelect aria-label="身体朝向" value={candidate.facts?.orientation ?? "unknown"} onChange={(event) => setFact("orientation", event.target.value)}>{Object.entries(ORIENTATION_LABELS).map(([value, label]) => <option value={value} key={value}>{label}</option>)}</UnifiedSelect></label></div>
        {factFields(candidate).map(({ key, label, hint }) => <BilingualField key={key} label={label} hint={hint} value={candidate.facts?.[key]} onChange={(value) => setFact(key, value)} />)}
        {candidate.schema_version === 3 && <BilingualField label="补全依据（仅维护记录）" hint="说明哪些部位是依据整体姿态推演；不进入下游动作正文。" value={candidate.completion_notes} onChange={(completion_notes) => setCandidate(current => ({ ...current, completion_notes }))} />}
        <fieldset className="rc-flags"><legend>筛选标记</legend><p>按最终固定动作填写。条件尚未确定时保持未知；未知不等于“否”。</p><div>{FLAG_FIELDS.map(({ key, label }) => <label key={key}><span>{label}</span><UnifiedSelect aria-label={label} value={candidate.flags?.[key] === true ? "yes" : candidate.flags?.[key] === false ? "no" : "unknown"} onChange={(event) => setCandidate((current) => ({ ...current, flags: { ...(current.flags ?? {}), [key]: event.target.value === "unknown" ? null : event.target.value === "yes" } as ActionFlags }))}><option value="unknown">未知</option><option value="yes">是</option><option value="no">否</option></UnifiedSelect></label>)}</div></fieldset>
      </>}
      {candidate.resource_type === "action_set" && <section className="rc-members"><h3>动作集成员与顺序</h3><p>动作集引用卡片，不复制正文。顺序变化在下次主动构建时采用。</p><ol>{(candidate.members ?? []).map((id, index) => <li key={id}><span><code>{id}</code> {resources.find((item) => item.id === id) ? resourceTitle(resources.find((item) => item.id === id)!) : "缺失的当前资源"}</span><Button size="small" icon={<ArrowUpRegular />} aria-label={`${id} 上移`} disabled={index === 0} onClick={() => moveMember(index, -1)} /><Button size="small" icon={<ArrowDownRegular />} aria-label={`${id} 下移`} disabled={index === (candidate.members?.length ?? 0) - 1} onClick={() => moveMember(index, 1)} /><Button size="small" appearance="subtle" onClick={() => setCandidate((current) => ({ ...current, members: current.members?.filter((member) => member !== id) }))}>移除</Button></li>)}</ol><input type="search" aria-label="搜索可加入动作集的卡片" placeholder="搜索要加入的动作卡" value={memberQuery} onChange={(event) => setMemberQuery(event.target.value)} /><div className="rc-member-picker">{actionChoices.map((item) => <label key={item.id}><input type="checkbox" checked={candidate.members?.includes(item.id) ?? false} onChange={(event) => setCandidate((current) => ({ ...current, members: event.target.checked ? [...(current.members ?? []), item.id] : current.members?.filter((id) => id !== item.id), strategy: "base_rotation" }))} /><span>{item.id} · {resourceTitle(item)}</span></label>)}</div><p>选择策略：遵循基础版本轮换规则（base_rotation）</p></section>}
      {candidate.resource_type === "fit_card" && <><p className="rc-notice">版型只控制穿着轮廓与落点。领口、拉链、口袋、接缝等设计服从图2商品；参考中的人物、颜色、穿搭和动作不作为版型要求。</p><BilingualField label="适用服装范围" hint="写清服装品类及适用款式；不把参考商品的领型、开合方式或接缝固定下来。" value={candidate.fit?.applicability} onChange={(value) => setCandidate((current) => ({ ...current, fit: { ...current.fit, applicable_categories: current.fit?.applicable_categories ?? ["tops"], applicability: value } }))} /><BilingualField label="可见证据与限制" hint="记录参考图覆盖的视角、遮挡与动作造成的局部变形；看不到的部分保留未知。" value={candidate.fit?.evidence_scope} onChange={(value) => setCandidate((current) => ({ ...current, fit: { ...current.fit, evidence_scope: value } }))} />{Object.entries({ hem_landmark: "衣长落点", shoulder_placement: "肩部位置", sleeve_volume: "袖管容量", sleeve_endpoint: "袖长落点", body_ease: "衣身松量" }).map(([key, label]) => <BilingualField key={key} label={label} value={candidate.fit?.features?.[key]} onChange={(value) => setCandidate((current) => ({ ...current, fit: { ...current.fit, features: { ...current.fit?.features, [key]: value } } }))} />)}<section className="rc-source-review">
        <label><input type="checkbox" checked={Boolean(candidate.fit?.companion_trousers)} onChange={(event) => {
          const enabled = event.target.checked;
          setCandidate((current) => {
            const fit = { ...current.fit };
            if (enabled) fit.companion_trousers = emptyCompanionTrousers();
            else delete fit.companion_trousers;
            return { ...current, fit };
          });
        }} />启用伴随长裤版型</label>
        <p>仅调整兼容长裤的裤管松量和裤脚落点；裤子颜色、材质、款式细节与鞋款仍由穿搭参考决定。不启用时保持原有裤装。</p>
        {candidate.fit?.companion_trousers && COMPANION_TROUSER_FIELDS.map(([key, label]) =>
          <BilingualField key={key} label={label} value={candidate.fit?.companion_trousers?.[key]} onChange={(value) => setCandidate((current) => ({
            ...current, fit: { ...current.fit, companion_trousers: { ...(current.fit?.companion_trousers ?? emptyCompanionTrousers()), [key]: value } },
          }))} />
        )}
      </section><BilingualField label="商品结构边界" value={candidate.fit?.structural_constraints} onChange={(value) => setCandidate((current) => ({ ...current, fit: { ...current.fit, structural_constraints: value } }))} /></>}
      <label className="rc-creation-notes"><span>提炼要求／补充说明</span><textarea rows={3} maxLength={4000} placeholder="供按当前规范整理时参考；不会直接拼入融合正文。" value={candidate.creation_input ?? ""} onChange={(event) => setCandidate((current) => ({ ...current, creation_input: event.target.value }))} /><small>只记录你希望整理的范围或可靠补充事实，最多 4000 字。</small></label>
      <div className="rc-field-row"><label><span>就绪状态</span><UnifiedSelect value={candidate.readiness} aria-label="资源就绪状态" onChange={(event) => setCandidate((current) => ({ ...current, readiness: event.target.value as CurrentResource["readiness"] }))}>{Object.entries(READINESS_LABELS).map(([value, label]) => <option key={value} value={value}>{label}</option>)}</UnifiedSelect></label><label><span>未知／待补充信息（每行一项）</span><textarea rows={3} value={(candidate.unknowns ?? []).join("\n")} onChange={(event) => setCandidate((current) => ({ ...current, unknowns: event.target.value.split("\n") }))} /></label></div>
      <section className="rc-derived-preview"><header><h3>由当前字段生成的预览</h3><UnifiedSelect value={previewLanguage} aria-label="资源预览语言" onChange={(event) => setPreviewLanguage(event.target.value as keyof Bilingual)}><option value="zh-CN">中文</option><option value="en-US">English</option></UnifiedSelect></header><p>{resourceSummary(candidate, previewLanguage) || "填写字段后显示预览。"}</p></section>
      {resource.source_review_required && <section className="rc-source-review"><p className="rc-notice">参考图已更新。可以使用“按当前规范更新”重新整理，也可以先手动校正中英结构字段，再确认已逐项核对。仅修改就绪状态不能跳过核对。</p><label><input type="checkbox" checked={candidate.source_review_required === false} disabled={saving} onChange={(event) => setCandidate((current) => ({ ...current, source_review_required: !event.target.checked }))} /><span>我已对照当前参考图核对结构字段</span></label>{candidate.source_review_required && candidate.readiness === "ready" && <p className="rc-error" role="alert">设为可用前，请完成新参考图核对并勾选确认；也可以保持待补充后保存。</p>}</section>}
      <div className="rc-reference-actions">{canChangeImages(resource) ? <><Button icon={<ImageRegular />} disabled={saving || dirty} onClick={onChangeImages}>更换／补充参考图</Button>{dirty && <span>请先保存或放弃字段修改，再更换参考图。</span>}</> : resource.resource_type === "fit_card" && resource.fit?.kind === "neutral_baseline" ? <><p>商品原生基线是一张无图规则卡。要使用新的版型参考，请新增参考版型卡。</p><Button icon={<AddRegular />} disabled={saving || dirty} onClick={onCreateReferenceFit}>新增参考版型</Button></> : null}</div>
      <div className="rc-origin"><span>旧来源：{candidate.origin_reference || "无旧版本来源"}</span><span>参考来源：{candidate.source_asset_references?.join("、") || "尚未关联"}</span><ResourceThumbnail resource={resource} repositoryPath={repositoryPath} isTauri={isTauri} /></div>
    </div>
    {error && <p className="rc-error" role="alert">{error}</p>}
    <footer><span>{dirty ? "有未保存修改" : "当前内容已同步"}</span><div>{dirty && <Button disabled={saving} onClick={() => { setCandidate(structuredClone(resource)); setError(""); }}>放弃修改</Button>}<Button disabled={saving || dirty} onClick={onClose}>关闭</Button><Button appearance="primary" disabled={saving || !dirty || !isTauri || (candidate.source_review_required === true && candidate.readiness === "ready")} onClick={() => void save()}>{saving ? "正在校验并保存…" : "保存当前内容"}</Button></div></footer>
  </section></div>;
}

function DeleteResourceDialog({ resource, repositoryPath, onClose, onConfirm }: { resource: CurrentResource; repositoryPath: string; onClose: () => void; onConfirm: (resource: CurrentResource, usage: CurrentResourceUsage) => Promise<void> }) {
  const [target, setTarget] = useState(resource);
  const [usage, setUsage] = useState<CurrentResourceUsage | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const dialogRef = useRef<HTMLElement>(null);
  const active = useRef(true);
  async function inspectUsage() {
    setLoading(true); setUsage(null); setError("");
    try {
      const detail = await invoke<CurrentResource>("read_current_resource", { repositoryPath, id: resource.id });
      const next = await invoke<CurrentResourceUsage>("get_current_resource_usage", { repositoryPath, id: resource.id });
      if (!active.current) return;
      if (detail.archived) throw new Error("这张卡已移入“已删除”，请关闭后刷新资源库。");
      if (detail.revision !== next.revision || detail.content_hash !== next.content_hash) throw new Error("卡片内容正在变化，请重新检查引用后再确认。");
      setTarget(detail); setUsage(next);
    } catch (reason) { if (active.current) setError(errorMessage(reason)); }
    finally { if (active.current) setLoading(false); }
  }
  useEffect(() => {
    active.current = true;
    const before = document.activeElement as HTMLElement | null;
    dialogRef.current?.focus(); void inspectUsage();
    return () => { active.current = false; before?.focus(); };
  }, []);
  async function confirm() {
    if (!usage || loading || saving) return;
    setSaving(true); setError("");
    try { await onConfirm(target, usage); }
    catch (reason) { if (active.current) { setError(errorMessage(reason)); setUsage(null); } }
    finally { if (active.current) setSaving(false); }
  }
  return <div className="rc-editor-backdrop"><section className="rc-editor rc-maintenance-dialog" role="dialog" aria-modal="true" aria-label={`删除 ${resource.id}`} ref={dialogRef} tabIndex={-1} onKeyDown={(event) => handleMaintenanceKeys(event, dialogRef.current, onClose, saving)}>
    <header><div><h2>移入已删除</h2><p>{resourceTitle(target)} · <code>{target.id}</code></p></div><Button icon={<DismissRegular />} aria-label="关闭删除确认" disabled={saving} onClick={onClose} /></header>
    <div className="rc-editor-scroll">
      <p className="rc-notice">这张卡将从可用资源卡中移除，可以在“已删除”中恢复。参考原图和已经生成的完整提示词均保留。</p>
      {loading ? <Spinner label="正在检查引用影响…" /> : usage && <section className="rc-usage-list"><h3>当前引用</h3>{!usage.compositions.length && !usage.action_sets.length ? <p>没有组合方案或动作集正在引用这张卡。</p> : <><p>以下引用会保留；再次检查或构建前，需要换选资源、移除引用，或恢复这张卡。</p>{usage.compositions.length > 0 && <><h4>组合方案（{usage.compositions.length}）</h4><ul>{usage.compositions.map((item) => <li key={item.id}><strong>{item.name || item.id}</strong><code>{item.id}</code></li>)}</ul></>}{usage.action_sets.length > 0 && <><h4>动作集（{usage.action_sets.length}）</h4><ul>{usage.action_sets.map((item) => <li key={item.id}><strong>{localized(item.title) || item.id}</strong><code>{item.id}</code></li>)}</ul></>}</>}</section>}
      {error && <p className="rc-error" role="alert">{error}</p>}
    </div>
    <footer><span>确认时会再次检查内容和引用是否变化。</span><div><Button disabled={saving} onClick={onClose}>取消</Button><Button disabled={loading || saving} onClick={() => void inspectUsage()}>重新检查引用</Button><Button appearance="primary" icon={<DeleteRegular />} disabled={loading || saving || !usage} onClick={() => void confirm()}>{saving ? "正在移入…" : "确认移入已删除"}</Button></div></footer>
  </section></div>;
}

function ResourceImagesDialog({ resource, repositoryPath, isTauri, ruleBase, canOrganize, onClose, onSave }: { resource: CurrentResource; repositoryPath: string; isTauri: boolean; ruleBase?: ResourceCardStandard; canOrganize: boolean; onClose: () => void; onSave: (input: ResourceImagesInput, organize: boolean) => Promise<void> }) {
  const [mode, setMode] = useState<ResourceImagesInput["mode"]>("replace");
  const [sourceFiles, setSourceFiles] = useState<string[]>([]);
  const [notes, setNotes] = useState(resource.creation_input ?? "");
  const [saving, setSaving] = useState(false);
  const [picking, setPicking] = useState(false);
  const [error, setError] = useState("");
  const dialogRef = useRef<HTMLElement>(null);
  const active = useRef(true);
  const totalCount = sourceFiles.length + (mode === "append" ? resource.source_asset_references.length : 0);
  useEffect(() => {
    active.current = true;
    const before = document.activeElement as HTMLElement | null;
    dialogRef.current?.focus();
    return () => { active.current = false; before?.focus(); };
  }, []);
  async function pickImages() {
    setPicking(true); setError("");
    try {
      const selected = await open({ multiple: true, directory: false, title: "选择新的参考图", filters: [{ name: "参考图片", extensions: ["jpg", "jpeg", "png", "webp"] }] });
      if (active.current && selected) {
        const next = [...new Set([...sourceFiles, ...(Array.isArray(selected) ? selected : [selected])])];
        if (next.length > 20) setError("单次最多上传 20 张参考图。"); else setSourceFiles(next);
      }
    } catch (reason) { if (active.current) setError(errorMessage(reason)); }
    finally { if (active.current) setPicking(false); }
  }
  async function save(organize: boolean) {
    if (saving || picking || !sourceFiles.length || totalCount > 20) return;
    setSaving(true); setError("");
    try { await onSave({ sourceFiles, mode, userNotes: notes.trim() }, organize); }
    catch (reason) { if (active.current) setError(errorMessage(reason)); }
    finally { if (active.current) setSaving(false); }
  }
  return <div className="rc-editor-backdrop"><section className="rc-editor rc-maintenance-dialog" role="dialog" aria-modal="true" aria-label={`更换或补充参考图 ${resource.id}`} ref={dialogRef} tabIndex={-1} onKeyDown={(event) => handleMaintenanceKeys(event, dialogRef.current, onClose, saving || picking)}>
    <header><div><h2>更换／补充参考图</h2><p>{resourceTitle(resource)} · <code>{resource.id}</code> · 修订 {resource.revision}</p></div><Button icon={<DismissRegular />} aria-label="关闭参考图更新" disabled={saving || picking} onClick={onClose} /></header>
    <div className="rc-editor-scroll">
      <section className="rc-existing-sources"><h3>当前参考图（{resource.source_asset_references.length}）</h3><p>{resource.source_asset_references.join("、") || "尚未关联参考图"}</p><ResourceThumbnail resource={resource} repositoryPath={repositoryPath} isTauri={isTauri} /></section>
      <fieldset className="rc-image-modes" disabled={saving}><legend>如何使用新图</legend><label><input type="radio" name="resource-image-mode" value="replace" checked={mode === "replace"} onChange={() => setMode("replace")} /><span><strong>替换当前参考图</strong><small>之后依据本次上传的图片整理；旧图文件保留。</small></span></label><label><input type="radio" name="resource-image-mode" value="append" checked={mode === "append"} onChange={() => setMode("append")} /><span><strong>补充到当前参考图</strong><small>当前图片与新图共同提供证据，适合补充视角。</small></span></label></fieldset>
      <section className="rc-create-sources"><header><div><h3>本次新图（{sourceFiles.length}）</h3><p>同一卡片的图需描述同一动作或版型。JPG、PNG、WebP；单张 30 MB，本次合计 100 MB，关联总数最多 20 张。</p></div><Button icon={<ImageRegular />} disabled={saving || picking} onClick={() => void pickImages()}>{picking ? "选择中…" : "上传新参考图"}</Button></header>{sourceFiles.length > 0 && <ul>{sourceFiles.map((path) => <li key={path}><span title={path}>{path.split(/[\\/]/).pop()}</span><Button size="small" appearance="subtle" disabled={saving || picking} onClick={() => setSourceFiles((current) => current.filter((item) => item !== path))}>移除</Button></li>)}</ul>}</section>
      <label className="rc-creation-notes"><span>本次整理说明</span><textarea aria-label="参考图更新说明" rows={3} maxLength={4000} value={notes} disabled={saving} onChange={(event) => setNotes(event.target.value)} /><small>供 Codex 整理新图时参考，不直接拼入融合正文。</small></label>
      <p className="rc-notice">保存后保留卡片 ID，标记“参考图已更新，待重新整理”。通过整理校验前不能用于新构建。旧图文件保留；“撤销一次”恢复上一步有效内容。{ruleBase ? ` 本次整理依据 ${standardLabel(ruleBase)}，资源格式 ${ruleBase.resource_format}。` : ""}</p>
      {!canOrganize && <p className="rc-muted">当前无法启动新的整理任务，可先保存参考图，稍后再点卡片“更新”。正在运行的旧任务不会覆盖新修订。</p>}
      {totalCount > 20 && <p className="rc-error" role="alert">合计 {totalCount} 张，超过 20 张上限。请减少新图或选择替换。</p>}
      {error && <p className="rc-error" role="alert">{error}</p>}
    </div>
    <footer><span>保存前会核对卡片修订，避免覆盖其他修改。</span><div><Button disabled={saving || picking} onClick={onClose}>取消</Button><Button disabled={saving || picking || !sourceFiles.length || totalCount > 20} onClick={() => void save(false)}>保存参考图，稍后整理</Button><Button appearance="primary" icon={<PlayRegular />} disabled={saving || picking || !sourceFiles.length || totalCount > 20 || !canOrganize} onClick={() => void save(true)}>保存并按当前规范更新</Button></div></footer>
  </section></div>;
}

function handleMaintenanceKeys(event: { key: string; shiftKey: boolean; preventDefault: () => void }, dialog: HTMLElement | null, onClose: () => void, busy: boolean) {
  if (event.key === "Escape" && !busy) onClose();
  if (event.key !== "Tab") return;
  const elements = Array.from(dialog?.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), textarea:not(:disabled), [tabindex="0"]') ?? []).filter((element) => element.offsetParent !== null);
  const first = elements[0]; const last = elements[elements.length - 1];
  if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus(); }
  else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus(); }
}
