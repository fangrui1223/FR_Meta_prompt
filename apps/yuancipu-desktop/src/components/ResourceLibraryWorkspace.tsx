import { CurrentResourceWorkspace } from "./CurrentResourceWorkspace";
import { ResourceCompositionWorkspace } from "./ResourceCompositionWorkspace";
import { UnifiedSelect } from "./UnifiedSelect";
import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { Button, Input, Spinner } from "@fluentui/react-components";
import {
  AddRegular, ArrowDownRegular, ArrowUpRegular, CheckmarkRegular, CopyRegular,
  DismissRegular, DocumentBulletListRegular, ImageMultipleRegular,
  LockClosedRegular, SearchRegular,
} from "@fluentui/react-icons";

type ResourceType = "action_card" | "action_set" | "model_profile" | "appearance_profile" | "source_asset";
type ActionCardType = "all" | "front" | "side" | "back" | "half-body";
type Props = { repositoryPath: string | null; isTauri: boolean };
type CategoryCount = { resourceType: ResourceType; formalCount: number; shadowCount: number; draftCount: number };
type ResourceVersion = {
  version: string; stableReference: string; displayName: string; description: string;
  lifecycleStatus: string; sourceStatus: string | null; relativeManifestPath: string | null;
  thumbnailPath: string | null; tags: string[]; actionSetReferences: string[];
};
type ResourceItem = {
  key: string; resourceType: ResourceType; id: string; version: string | null; stableReference: string | null;
  displayName: string; description: string; lifecycleStatus: string; sourceStatus: string | null;
  relativeManifestPath: string | null; thumbnailPath: string | null; tags: string[];
  versionCount: number; availableVersions: ResourceVersion[]; actionSetReferences: string[]; duplicateSourceCount: number;
  shadow: boolean; sensitive: boolean;
};
type Draft = {
  draftId: string; targetResourceType: ResourceType; displayName: string; description: string;
  createdAt: string; updatedAt: string; inputCount: number; missingFields: string[];
  taskReady: boolean; workspaceRelativePath: string;
};
type LibraryPage = {
  categories: CategoryCount[]; resourceType: ResourceType; page: number; pageSize: number; total: number;
  items: ResourceItem[]; drafts: Draft[];
  policies: { registrationState: string; mayUpdateRegistry: boolean; mayWriteFormalResources: boolean; mayBuildPrompt: boolean; mayPublish: boolean };
};
type DraftResult = {
  draft: Draft; copiedInputs: Array<{ relativePath: string; originalFilename: string; byteLength: number; sha256: string }>;
  registrationState: string; registryChanged: boolean; formalResourcesChanged: boolean; promptBuilt: boolean; published: boolean;
};
type DraftTask = { draftId: string; workspaceRelativePath: string; body: string; taskRelativePath: string; sent: boolean };
type ManifestDetail = { stableReference: string; relativeManifestPath: string; body: string };
type ThumbnailData = { dataUrl: string };

const categories: Array<{ value: ResourceType; label: string; hint: string }> = [
  { value: "action_card", label: "动作卡", hint: "含 6.0.0 影子候选" },
  { value: "action_set", label: "动作集", hint: "上衣、裤子、连衣裙等" },
  { value: "model_profile", label: "模特", hint: "只保存稳定身份" },
  { value: "appearance_profile", label: "外观", hint: "长发、短发等可变档案" },
  { value: "source_asset", label: "来源图片", hint: "Git LFS 与 SHA-256" },
];

export function ResourceLibraryWorkspace({ repositoryPath, isTauri }: Props) {
  const [section, setSectionValue] = useState<"current" | "compositions" | "legacy">("current");
  const [visited, setVisited] = useState<string[]>(["current"]);
  function setSection(next: "current" | "compositions" | "legacy") {
    setVisited((current) => current.includes(next) ? current : [...current, next]);
    setSectionValue(next);
  }
  return <div className="rc-library-shell">
    <nav className="rc-library-nav" aria-label="资源工作台">
      <Button appearance={section === "current" ? "primary" : "subtle"} onClick={() => setSection("current")}>资源卡库</Button>
      <Button appearance={section === "compositions" ? "primary" : "subtle"} onClick={() => setSection("compositions")}>组合与融合</Button>
      <Button appearance={section === "legacy" ? "primary" : "subtle"} onClick={() => setSection("legacy")}>旧版本与来源</Button>
    </nav>
    <div hidden={section !== "current"}><CurrentResourceWorkspace repositoryPath={repositoryPath} isTauri={isTauri} onBrowseLegacy={() => setSection("legacy")} /></div>
    {visited.includes("compositions") && <div hidden={section !== "compositions"}><ResourceCompositionWorkspace repositoryPath={repositoryPath} isTauri={isTauri} onManageResources={() => setSection("current")} /></div>}
    {section === "legacy" && <LegacyResourceLibraryWorkspace repositoryPath={repositoryPath} isTauri={isTauri} />}
  </div>;
}

function LegacyResourceLibraryWorkspace({ repositoryPath, isTauri }: Props) {
  const [resourceType, setResourceType] = useState<ResourceType>("action_card");
  const [query, setQuery] = useState("");
  const [page, setPage] = useState(0);
  const [data, setData] = useState<LibraryPage | null>(null);
  const [status, setStatus] = useState("正在读取正式资源与未登记工作台…");
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<ResourceItem | null>(null);
  const [manifest, setManifest] = useState<ManifestDetail | null>(null);
  const [thumbnails, setThumbnails] = useState<Record<string, string>>({});
  const [draftOpen, setDraftOpen] = useState(false);
  const [task, setTask] = useState<DraftTask | null>(null);
  const [actionType, setActionType] = useState<ActionCardType>("all");
  const [actionSetReference, setActionSetReference] = useState("all");
  const [actionSets, setActionSets] = useState<ResourceItem[]>([]);
  const visibleItems = useMemo(() => data?.items.filter((item) => resourceType !== "action_card"
    || (actionCardTypeMatches(item, actionType)
      && (actionSetReference === "all" || item.actionSetReferences.includes(actionSetReference)))) ?? [], [actionSetReference, actionType, data?.items, resourceType]);

  useEffect(() => {
    let active = true;
    const timer = window.setTimeout(async () => {
      try {
        setError(null);
        setStatus("正在刷新资源索引…");
        const next = isTauri && repositoryPath
          ? await invoke<LibraryPage>("read_resource_library", { repositoryPath, resourceType, query, page, pageSize: 60 })
          : previewLibrary(resourceType, query, page);
        if (!active) return;
        setData(next);
        setStatus(`正式 ${categoryCount(next, resourceType)?.formalCount ?? 0} · 影子 ${categoryCount(next, resourceType)?.shadowCount ?? 0} · 未登记草稿 ${next.drafts.length}`);
        if (isTauri && repositoryPath) {
          for (const item of next.items.filter((item) => item.thumbnailPath)) {
            if (!active || !item.thumbnailPath || thumbnails[item.thumbnailPath]) continue;
            try {
              const thumbnail = await invoke<ThumbnailData>("get_or_create_thumbnail", { repositoryPath, relativeImagePath: item.thumbnailPath, maxEdge: 360 });
              if (active) setThumbnails((current) => ({ ...current, [item.thumbnailPath!]: thumbnail.dataUrl }));
            } catch { /* Missing formal images remain explicit placeholders. */ }
          }
        }
      } catch (reason) {
        if (active) setError(normalizeError(reason));
      }
    }, 140);
    return () => { active = false; window.clearTimeout(timer); };
  }, [isTauri, page, query, repositoryPath, resourceType]);

  useEffect(() => {
    if (resourceType !== "action_card") {
      setActionSets([]);
      setActionSetReference("all");
      return;
    }
    let active = true;
    void (async () => {
      try {
        const items = isTauri && repositoryPath
          ? (await invoke<LibraryPage>("read_resource_library", { repositoryPath, resourceType: "action_set", query: "", page: 0, pageSize: 100 })).items
          : [];
        if (active) setActionSets(items.filter((item) => item.stableReference));
      } catch {
        if (active) setActionSets([]);
      }
    })();
    return () => { active = false; };
  }, [isTauri, repositoryPath, resourceType]);
  async function openDetail(item: ResourceItem) {
    setSelected(item);
    setManifest(null);
    if (item.thumbnailPath && !thumbnails[item.thumbnailPath] && isTauri && repositoryPath) {
      try {
        const thumbnail = await invoke<ThumbnailData>("get_or_create_thumbnail", { repositoryPath, relativeImagePath: item.thumbnailPath, maxEdge: 480 });
        setThumbnails((current) => ({ ...current, [item.thumbnailPath!]: thumbnail.dataUrl }));
      } catch { /* A missing historical thumbnail remains an explicit placeholder. */ }
    }
    if (!item.relativeManifestPath) return;
    try {
      setManifest(isTauri && repositoryPath
        ? await invoke<ManifestDetail>("read_resource_manifest", { repositoryPath, relativeManifestPath: item.relativeManifestPath })
        : { stableReference: item.stableReference ?? item.id, relativeManifestPath: item.relativeManifestPath, body: JSON.stringify(item, null, 2) });
    } catch (reason) {
      setStatus(`Manifest 读取失败：${normalizeError(reason)}`);
    }
  }
  async function generateTask(draft: Draft) {
    try {
      const next = isTauri && repositoryPath
        ? await invoke<DraftTask>("build_resource_draft_codex_task", { repositoryPath, draftId: draft.draftId })
        : previewTask(draft);
      setTask(next);
      setStatus("已生成任务文字；尚未发送给 Codex");
    } catch (reason) {
      setStatus(`任务生成失败：${normalizeError(reason)}`);
    }
  }

  async function copyTask() {
    if (!task) return;
    if (isTauri) await writeText(task.body); else await navigator.clipboard.writeText(task.body);
    setStatus("已复制 Codex 正式落库任务");
  }

  const count = useMemo(() => data ? categoryCount(data, resourceType) : null, [data, resourceType]);
  return (
    <div className="resource-library-workspace">
      <section className="resource-policy-strip">
        <div><LockClosedRegular /><span><b>仓库是唯一事实来源</b>正式资源只读；新增只进入未登记工作台。</span></div>
        <div><span>不改 registry</span><span>不写正式资源</span><span>不构建</span><span>不发布</span></div>
      </section>

      <section className="resource-category-tabs" aria-label="资源类型">
        {categories.map((category) => {
          const counts = data?.categories.find((item) => item.resourceType === category.value);
          return <button key={category.value} className={resourceType === category.value ? "active" : ""} onClick={() => { setResourceType(category.value); setPage(0); setSelected(null); setTask(null); setActionType("all"); setActionSetReference("all"); }}><span>{category.label}</span><small>{category.hint}</small><b>{(counts?.formalCount ?? 0) + (counts?.shadowCount ?? 0)}</b>{Boolean(counts?.draftCount) && <em>{counts!.draftCount} 草稿</em>}</button>;
        })}
      </section>

      <section className={`resource-toolbar${resourceType === "action_card" ? " action-resource-toolbar" : ""}`}>
        <Input contentBefore={<SearchRegular />} value={query} onChange={(_, value) => { setQuery(value.value); setPage(0); }} placeholder={`搜索${resourceTypeLabel(resourceType)}名称、ID、标签或说明`} aria-label="搜索资源" />
        {resourceType === "action_card" && <div className="resource-structured-filters">
          <UnifiedSelect value={actionType} aria-label="按动作类型筛选" onChange={(event) => setActionType(event.target.value as ActionCardType)}>
            <option value="all">全部类型</option><option value="front">正面</option><option value="side">侧面</option><option value="back">背面</option><option value="half-body">半身</option>
          </UnifiedSelect>
          <UnifiedSelect value={actionSetReference} aria-label="按动作集筛选" onChange={(event) => setActionSetReference(event.target.value)}>
            <option value="all">全部动作集</option>{actionSets.map((item) => <option key={item.stableReference} value={item.stableReference!}>{item.displayName} · {item.version}</option>)}
          </UnifiedSelect>
        </div>}
        <div><span>{count ? `正式 ${count.formalCount} · 影子 ${count.shadowCount} · 草稿 ${count.draftCount}` : status}</span><Button appearance="primary" icon={<AddRegular />} aria-label={`新增${resourceTypeLabel(resourceType)}草稿`} onClick={() => setDraftOpen(true)}>新增{resourceTypeLabel(resourceType)}草稿</Button></div>
      </section>

      {error ? <section className="resource-empty"><h2>资源索引读取失败</h2><p>{error}</p></section> : !data ? <section className="resource-loading"><Spinner label={status} /></section> : <>
        {data.drafts.length > 0 && <section className="resource-draft-shelf"><header><div><h2>未登记草稿</h2><p>本机工作台，可生成 Codex 任务；没有稳定引用。</p></div><span>{data.drafts.length}</span></header><div>{data.drafts.map((draft) => <article key={draft.draftId}><span>未登记</span><h3>{draft.displayName}</h3><p>{draft.description || "尚未填写说明"}</p><small>{draft.inputCount} {draft.targetResourceType === "action_set" ? "张动作卡" : "个来源"} · 缺 {draft.missingFields.length} 项</small><Button size="small" appearance="subtle" icon={<DocumentBulletListRegular />} aria-label={`为${draft.displayName}生成 Codex 任务`} onClick={() => void generateTask(draft)}>生成 Codex 任务</Button></article>)}</div></section>}
        <section className="resource-results-head"><div><h2>{resourceTypeLabel(resourceType)}</h2><p>{resourceType === "action_card" ? "同一动作 ID 默认显示最新版本；可在详情中查看历史版本。类型与动作集筛选可以叠加。" : emptyHint(resourceType)}</p></div><span>{visibleItems.length === data.total ? `${data.total} 项` : `显示 ${visibleItems.length} / ${data.total}`}</span></section>
        {visibleItems.length ? <section className="resource-card-grid">{visibleItems.map((item) => <button key={item.key} className={`resource-card ${item.resourceType}${item.shadow ? " shadow" : ""}`} onClick={() => void openDetail(item)}>
          <div className="resource-card-media">{item.thumbnailPath && thumbnails[item.thumbnailPath] ? <img src={thumbnails[item.thumbnailPath]} alt="" /> : <ResourcePlaceholder type={item.resourceType} label={item.id} />}{item.sensitive && <span className="sensitive-badge"><LockClosedRegular />敏感</span>}{item.versionCount > 1 && <span className="resource-version-badge">{item.versionCount} 个版本</span>}</div>
          <div className="resource-card-body"><header><b>{item.id}</b><span>{item.shadow ? "影子候选" : statusLabel(item.lifecycleStatus)}</span></header><h3>{item.displayName}</h3><p>{item.description || "暂无说明"}</p><div>{item.tags.slice(0, 3).map((tag) => <span key={tag}>{tag}</span>)}</div><footer><span>{item.sourceStatus ? sourceStatusLabel(item.sourceStatus) : item.stableReference ?? "未登记"}</span><small>{item.shadow ? "无稳定引用" : item.versionCount > 1 ? `当前 ${item.version}` : "查看 Manifest"}</small></footer></div>
        </button>)}</section> : <section className="resource-empty"><ImageMultipleRegular /><h2>没有符合筛选的{resourceTypeLabel(resourceType)}</h2><p>请清除搜索词、类型或动作集筛选后重试；正式资源不会被删除。</p></section>}
        {data.total > 60 && <nav className="resource-pagination"><Button disabled={page === 0} onClick={() => setPage((value) => Math.max(0, value - 1))}>上一页</Button><span>第 {page + 1} 页</span><Button disabled={(page + 1) * 60 >= data.total} onClick={() => setPage((value) => value + 1)}>下一页</Button></nav>}
      </>}

      {selected && <ResourceDetail item={selected} manifest={manifest} thumbnail={selected.thumbnailPath ? thumbnails[selected.thumbnailPath] : null} onVersionChange={(reference) => { const version = selected.availableVersions.find((candidate) => candidate.stableReference === reference); if (version) void openDetail(materializeResourceVersion(selected, version)); }} onClose={() => setSelected(null)} />}
      {draftOpen && <ResourceDraftDialog resourceType={resourceType} repositoryPath={repositoryPath} isTauri={isTauri} onClose={() => setDraftOpen(false)} onSaved={(result) => { setDraftOpen(false); setData((current) => current ? ({ ...current, drafts: [result.draft, ...current.drafts], categories: current.categories.map((item) => item.resourceType === result.draft.targetResourceType ? ({ ...item, draftCount: item.draftCount + 1 }) : item) }) : current); setStatus(`${result.draft.displayName} 已保存为未登记草稿`); }} />}
      {task && <div className="resource-task-backdrop" onMouseDown={(event) => { if (event.target === event.currentTarget) setTask(null); }}><section className="resource-task-dialog" role="dialog" aria-modal="true" aria-label="资源落库任务"><header><div><span>只生成，不发送</span><h2>Codex 正式落库任务</h2><p>{task.draftId}</p></div><Button appearance="subtle" icon={<DismissRegular />} aria-label="关闭任务" onClick={() => setTask(null)} /></header><textarea readOnly value={task.body} aria-label="Codex 资源落库任务正文" /><footer><span>{task.workspaceRelativePath}</span><Button appearance="primary" icon={<CopyRegular />} aria-label="复制 Codex 任务文字" onClick={() => void copyTask()}>复制任务文字</Button></footer></section></div>}
    </div>
  );
}

function ResourceDraftDialog({ resourceType, repositoryPath, isTauri, onClose, onSaved }: {
  resourceType: ResourceType; repositoryPath: string | null; isTauri: boolean;
  onClose: () => void; onSaved: (result: DraftResult) => void;
}) {
  const [displayName, setDisplayName] = useState("");
  const [description, setDescription] = useState("");
  const [resourceGroup, setResourceGroup] = useState("");
  const [relatedReference, setRelatedReference] = useState(resourceType === "action_card" ? "MP-ECOM-TOPS-001@6.0.0#source" : "");
  const [tags, setTags] = useState("");
  const [memberReferences, setMemberReferences] = useState<string[]>([]);
  const [coverReference, setCoverReference] = useState("");
  const [actionCards, setActionCards] = useState<ResourceItem[]>([]);
  const [actionThumbnails, setActionThumbnails] = useState<Record<string, string>>({});
  const [actionQuery, setActionQuery] = useState("");
  const [actionType, setActionType] = useState<ActionCardType>("all");
  const [actionSetFilter, setActionSetFilter] = useState("all");
  const [actionCardStatus, setActionCardStatus] = useState("正在读取动作卡…");
  const [draggedMember, setDraggedMember] = useState<string | null>(null);
  const [sourceFiles, setSourceFiles] = useState<string[]>([]);
  const [sensitiveConfirmed, setSensitiveConfirmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const sensitive = matchesSensitive(resourceType);
  const availableActionSetReferences = useMemo(() => Array.from(new Set(actionCards.flatMap((item) => item.actionSetReferences))).sort(), [actionCards]);
  const filteredActionCards = useMemo(() => {
    const normalized = actionQuery.trim().toLowerCase();
    return actionCards.filter((item) => actionCardSearchMatches(item, normalized)
      && actionCardTypeMatches(item, actionType)
      && (actionSetFilter === "all" || item.actionSetReferences.includes(actionSetFilter)));
  }, [actionCards, actionQuery, actionSetFilter, actionType]);
  const actionCardByReference = useMemo(
    () => new Map(actionCards.flatMap((item) => item.stableReference ? [[item.stableReference, item] as const] : [])),
    [actionCards],
  );

  useEffect(() => {
    if (resourceType !== "action_set") return;
    let active = true;
    async function loadActionCards() {
      try {
        setActionCardStatus("正在读取动作卡…");
        const items = isTauri && repositoryPath
          ? (await invoke<LibraryPage>("read_resource_library", { repositoryPath, resourceType: "action_card", query: "", page: 0, pageSize: 100 })).items
          : previewSelectableActionCards();
        const selectable = items.filter((item) => item.stableReference);
        if (!active) return;
        setActionCards(selectable);
        setActionCardStatus(`${selectable.length} 张可选动作卡`);
        if (!isTauri) {
          setActionThumbnails(Object.fromEntries(selectable.flatMap((item) => item.thumbnailPath ? [[item.thumbnailPath, previewActionCardImage(item.id)]] : [])));
          return;
        }
        let cursor = 0;
        async function worker() {
          while (active && cursor < selectable.length) {
            const item = selectable[cursor++];
            if (!item.thumbnailPath) continue;
            try {
              const thumbnail = await invoke<ThumbnailData>("get_or_create_thumbnail", {
                repositoryPath,
                relativeImagePath: item.thumbnailPath,
                maxEdge: 480,
              });
              if (active) setActionThumbnails((current) => ({ ...current, [item.thumbnailPath!]: thumbnail.dataUrl }));
            } catch {
              // A missing preview never changes the stable member reference.
            }
          }
        }
        await Promise.all(Array.from({ length: Math.min(4, selectable.length) }, () => worker()));
      } catch (reason) {
        if (active) setActionCardStatus(`动作卡读取失败：${normalizeError(reason)}`);
      }
    }
    void loadActionCards();
    return () => { active = false; };
  }, [isTauri, repositoryPath, resourceType]);

  function toggleMember(reference: string) {
    setMemberReferences((current) => {
      if (current.includes(reference)) {
        const next = current.filter((item) => item !== reference);
        if (coverReference === reference) setCoverReference(next[0] ?? "");
        return next;
      }
      const next = sortMemberReferences([...current, reference], actionCards);
      if (!coverReference) setCoverReference(next[0] ?? "");
      return next;
    });
  }

  function moveMember(reference: string, delta: number) {
    setMemberReferences((current) => {
      const index = current.indexOf(reference);
      const target = index + delta;
      if (index < 0 || target < 0 || target >= current.length) return current;
      const next = [...current];
      [next[index], next[target]] = [next[target], next[index]];
      return next;
    });
  }

  function dropMember(targetReference: string) {
    if (!draggedMember || draggedMember === targetReference) return;
    setMemberReferences((current) => {
      const next = current.filter((reference) => reference !== draggedMember);
      const targetIndex = next.indexOf(targetReference);
      next.splice(targetIndex < 0 ? next.length : targetIndex, 0, draggedMember);
      return next;
    });
    setDraggedMember(null);
  }

  async function chooseSources() {
    if (!isTauri) {
      setSourceFiles(["C:\\preview\\reference-01.png"]);
      return;
    }
    const selected = await open({ multiple: true, directory: false, filters: [{ name: "来源图片", extensions: ["jpg", "jpeg", "png", "webp"] }] });
    if (selected) setSourceFiles(Array.isArray(selected) ? selected : [selected]);
  }

  async function save() {
    if (!displayName.trim() || (resourceType === "action_set" && memberReferences.length === 0) || (sensitive && sourceFiles.length > 0 && !sensitiveConfirmed)) return;
    setBusy(true);
    setError(null);
    try {
      const request = {
        targetResourceType: resourceType,
        displayName, description, resourceGroup, relatedReference,
        tags: splitValues(tags), memberReferences, coverReference,
        sourceFiles, sensitiveAssetConfirmed: sensitiveConfirmed,
      };
      const result = isTauri && repositoryPath
        ? await invoke<DraftResult>("save_resource_draft", { repositoryPath, request })
        : previewDraftResult(resourceType, request, resourceType === "action_set" ? memberReferences.length : sourceFiles.length);
      onSaved(result);
    } catch (reason) {
      setError(normalizeError(reason));
    } finally {
      setBusy(false);
    }
  }

  return <div className="resource-draft-backdrop" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
    <section className={`resource-draft-dialog${resourceType === "action_set" ? " action-set-draft" : ""}`} role="dialog" aria-modal="true" aria-label={`新增${resourceTypeLabel(resourceType)}草稿`}>
      <header><div><span>registration_state: unregistered</span><h2>新增{resourceTypeLabel(resourceType)}草稿</h2><p>先记录真实意图和来源，稳定 ID、双语、哈希与正式落库交给 Codex。</p></div><Button appearance="subtle" icon={<DismissRegular />} aria-label="关闭草稿" onClick={onClose} /></header>
      <div className="resource-draft-body">
        <section className="resource-draft-fields">
          <label><span>名称 <b>必填</b></span><input value={displayName} maxLength={160} placeholder={draftNamePlaceholder(resourceType)} onChange={(event) => setDisplayName(event.target.value)} /></label>
          <label><span>用途、动作或外观说明</span><textarea value={description} maxLength={4000} placeholder={draftDescriptionPlaceholder(resourceType)} onChange={(event) => setDescription(event.target.value)} /></label>
          <div className="resource-draft-row">
            <label><span>{resourceType === "action_set" ? "动作集类别" : "分组或职责"}</span><input value={resourceGroup} maxLength={160} placeholder={resourceType === "action_set" ? "例如：上衣、裤子、连衣裙" : "例如：正面半身、模特身份"} onChange={(event) => setResourceGroup(event.target.value)} /></label>
            <label><span>{resourceType === "appearance_profile" ? "所属 MODEL 引用" : "关联 Prompt / 资源引用"}</span><input value={relatedReference} maxLength={200} placeholder={resourceType === "appearance_profile" ? "例如：MODEL-0001" : "可暂留空，Codex 会复核"} onChange={(event) => setRelatedReference(event.target.value)} /></label>
          </div>
          <label><span>标签</span><input value={tags} placeholder="用逗号或换行分隔，例如 tops, half-body" onChange={(event) => setTags(event.target.value)} /></label>
        </section>
        {resourceType === "action_set" ? <aside className="action-card-picker">
          <header>
            <div><ImageMultipleRegular /><span><h3>直接选择动作卡</h3><p>显示完整来源图；动作集保存稳定引用，不复制动作卡。</p></span></div>
            <strong>{memberReferences.length} 张已选</strong>
          </header>
          <div className="action-picker-controls">
            <label><SearchRegular /><input type="search" value={actionQuery} placeholder="搜索编号、名称、类型或标签" aria-label="搜索可选动作卡" onChange={(event) => setActionQuery(event.target.value)} /></label>
            <UnifiedSelect value={actionType} aria-label="筛选动作类型" onChange={(event) => setActionType(event.target.value as ActionCardType)}>
              <option value="all">全部类型</option><option value="front">正面</option><option value="side">侧面</option><option value="back">背面</option><option value="half-body">半身</option>
            </UnifiedSelect>
            <UnifiedSelect value={actionSetFilter} aria-label="筛选所属动作集" onChange={(event) => setActionSetFilter(event.target.value)}>
              <option value="all">全部动作集</option>{availableActionSetReferences.map((reference) => <option key={reference} value={reference}>{reference}</option>)}
            </UnifiedSelect>
          </div>
          {memberReferences.length > 0 && <section className="selected-action-tray" aria-label="已选动作顺序">
            <header><b>已选动作与执行顺序</b><span>拖动或使用箭头调整；点击“封面”指定动作集封面。</span></header>
            <div>{memberReferences.map((reference, index) => {
              const item = actionCardByReference.get(reference);
              if (!item) return null;
              const thumbnail = item.thumbnailPath ? actionThumbnails[item.thumbnailPath] : null;
              return <article key={reference} draggable onDragStart={() => setDraggedMember(reference)} onDragEnd={() => setDraggedMember(null)} onDragOver={(event) => event.preventDefault()} onDrop={() => dropMember(reference)}>
                <span>{index + 1}</span>
                <div className="selected-action-thumb">{thumbnail ? <img src={thumbnail} alt="" /> : <ResourcePlaceholder type="action_card" label={item.id} />}</div>
                <div><b>{item.id} · {item.displayName}</b><small>{reference}</small></div>
                <Button size="small" appearance="subtle" icon={<ArrowUpRegular />} aria-label={`上移${item.id}`} disabled={index === 0} onClick={() => moveMember(reference, -1)} />
                <Button size="small" appearance="subtle" icon={<ArrowDownRegular />} aria-label={`下移${item.id}`} disabled={index === memberReferences.length - 1} onClick={() => moveMember(reference, 1)} />
                <Button size="small" appearance={coverReference === reference ? "primary" : "subtle"} aria-label={`将${item.id}设为动作集封面`} onClick={() => setCoverReference(reference)}>{coverReference === reference ? "封面" : "设为封面"}</Button>
                <Button size="small" appearance="subtle" aria-label={`移除${item.id}`} onClick={() => toggleMember(reference)}>移除</Button>
              </article>;
            })}</div>
          </section>}
          <div className="action-picker-status"><span>{actionCardStatus}</span><span>显示 {filteredActionCards.length} / {actionCards.length}</span></div>
          <section className="action-picker-grid" aria-label="可选动作卡图库">
            {filteredActionCards.map((item) => {
              const reference = item.stableReference!;
              const selected = memberReferences.includes(reference);
              const thumbnail = item.thumbnailPath ? actionThumbnails[item.thumbnailPath] : null;
              return <button type="button" key={reference} className={selected ? "action-picker-card selected" : "action-picker-card"} aria-pressed={selected} onClick={() => toggleMember(reference)}>
                <div className="action-picker-card-media">{thumbnail ? <img src={thumbnail} alt={item.displayName} /> : <ResourcePlaceholder type="action_card" label={item.id} />}{selected && <span><CheckmarkRegular />已选择</span>}</div>
                <div><b>{item.id}</b><strong>{item.displayName}</strong><small>{item.tags.slice(0, 3).join(" · ")}</small></div>
              </button>;
            })}
          </section>
          {filteredActionCards.length === 0 && <p className="action-picker-empty">没有符合当前搜索、类型和动作集筛选的动作卡。</p>}
        </aside> : <aside className="resource-source-picker">
          <div><ImageMultipleRegular /><h3>来源图片</h3><p>原文件保持不变；草稿复制到 Git 忽略工作台并记录 SHA-256。正式落库前 Codex 会重新计算。</p></div>
          <Button appearance="secondary" icon={<AddRegular />} aria-label="选择来源图片" onClick={() => void chooseSources()}>选择 JPG / PNG / WebP</Button>
          {sourceFiles.length > 0 ? <ul>{sourceFiles.map((path) => <li key={path}>{path.split(/[\\/]/).pop()}</li>)}</ul> : <span className="resource-no-source">尚未选择来源图；可保存，但会列为缺失字段。</span>}
          {sensitive && sourceFiles.length > 0 && <label className="sensitive-confirm"><input type="checkbox" checked={sensitiveConfirmed} onChange={(event) => setSensitiveConfirmed(event.target.checked)} /><span>我确认这些模特/外观图片属于敏感资产，只复制到本机未登记工作台；任务和日志不暴露绝对路径。</span></label>}
          <div className="resource-draft-policies"><span>不会更新 registry.json</span><span>不会创建 resources/ 正式对象</span><span>不会构建或发布 Prompt</span></div>
        </aside>}
      </div>
      {error && <p className="resource-draft-error">{error}</p>}
      <footer><span>{resourceType === "action_set" ? `${memberReferences.length} 张动作卡 · 封面 ${coverReference || "自动"}` : `${sourceFiles.length} 个来源文件`} · 草稿不是稳定引用</span><Button appearance="primary" disabled={!displayName.trim() || busy || (resourceType === "action_set" && memberReferences.length === 0) || (sensitive && sourceFiles.length > 0 && !sensitiveConfirmed)} onClick={() => void save()}>{busy ? "正在复制并校验…" : "保存未登记草稿"}</Button></footer>
    </section>
  </div>;
}

function ResourceDetail({ item, manifest, thumbnail, onVersionChange, onClose }: { item: ResourceItem; manifest: ManifestDetail | null; thumbnail: string | null | undefined; onVersionChange: (reference: string) => void; onClose: () => void }) {
  return <div className="resource-detail-backdrop" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}><section className="resource-detail-dialog" role="dialog" aria-modal="true" aria-label={`${item.displayName} 资源详情`}>
    <header><div><span>{item.shadow ? "影子候选 · 不是正式资源" : item.stableReference}</span><h2>{item.displayName}</h2><p>{item.id}</p></div><Button appearance="subtle" icon={<DismissRegular />} aria-label="关闭资源详情" onClick={onClose} /></header>
    <div className="resource-detail-body">
      <aside>
        <div className="resource-detail-media">{thumbnail ? <img src={thumbnail} alt="" /> : <ResourcePlaceholder type={item.resourceType} label={item.id} />}</div>
        {item.versionCount > 1 && <label className="resource-version-switch"><span>历史版本（均保留）</span><UnifiedSelect value={item.stableReference ?? ""} aria-label="切换资源历史版本" onChange={(event) => onVersionChange(event.target.value)}>{item.availableVersions.map((version) => <option key={version.stableReference} value={version.stableReference}>{version.version}{version.stableReference === item.availableVersions[0]?.stableReference ? " · 最新" : ""}</option>)}</UnifiedSelect><small>同一动作 ID 只在列表显示最新版本；这里可查看旧版。</small></label>}
        <dl><div><dt>状态</dt><dd>{item.shadow ? "shadow" : item.lifecycleStatus}</dd></div><div><dt>来源</dt><dd>{item.sourceStatus ? sourceStatusLabel(item.sourceStatus) : "不适用"}</dd></div><div><dt>引用</dt><dd>{item.stableReference ?? "尚无稳定引用"}</dd></div></dl><p>{item.description || "暂无说明"}</p>
      </aside>
      <article>{item.shadow ? <><h3>影子动作卡摘要</h3><p>{item.description}</p><div className="shadow-warning"><LockClosedRegular /><span>该卡来自 MP-ECOM-TOPS-001@6.0.0#source，仍缺原始来源映射。正式落库前不能获得 ACT-* 引用，也不能用于 canonical 资源锁。</span></div></> : !manifest ? <Spinner label="正在按需读取 Manifest…" /> : <><header><h3>{manifest.stableReference}</h3><span>{manifest.relativeManifestPath}</span></header><pre>{manifest.body}</pre></>}</article>
    </div>
  </section></div>;
}
function ResourcePlaceholder({ type, label }: { type: ResourceType; label: string }) {
  return <div className={`resource-placeholder ${type}`}><ImageMultipleRegular /><b>{resourceTypeLabel(type)}</b><span>{label}</span></div>;
}

function categoryCount(data: LibraryPage, type: ResourceType) {
  return data.categories.find((item) => item.resourceType === type);
}

function resourceTypeLabel(type: ResourceType) {
  return ({ action_card: "动作卡", action_set: "动作集", model_profile: "模特", appearance_profile: "外观", source_asset: "来源图片" } as Record<ResourceType, string>)[type];
}

function statusLabel(value: string) {
  return ({ verified: "已验证", draft: "草稿", archived: "已归档", shadow: "影子" } as Record<string, string>)[value] ?? value;
}

function sourceStatusLabel(value: string) {
  return ({ complete: "来源完整", source_pending: "来源待补", invalid: "来源无效" } as Record<string, string>)[value] ?? value;
}

function emptyHint(type: ResourceType) {
  return ({
    action_card: "动作卡用于描述可复用姿势与约束。",
    action_set: "动作集按用途组织动作卡，并独立版本化。",
    model_profile: "模特区只保存稳定身份；长短发不写进身份。",
    appearance_profile: "同一模特可拥有多个长发、短发、发色或妆容档案。",
    source_asset: "来源图使用仓库相对路径、SHA-256 与 Git LFS。",
  } as Record<ResourceType, string>)[type];
}

function matchesSensitive(type: ResourceType) {
  return type === "model_profile" || type === "appearance_profile";
}

function splitValues(value: string) {
  return value.split(/[，,\n]/).map((item) => item.trim()).filter(Boolean);
}

function draftNamePlaceholder(type: ResourceType) {
  return ({ action_card: "例如：正面低手位与侧向扬发", action_set: "例如：上衣基础动作集", model_profile: "例如：模特 A 稳定身份", appearance_profile: "例如：模特 A 短发自然妆", source_asset: "例如：P01 原始姿势图" } as Record<ResourceType, string>)[type];
}

function draftDescriptionPlaceholder(type: ResourceType) {
  return type === "model_profile" ? "只写稳定身份特征，不写长发、短发等可变外观。" : type === "appearance_profile" ? "写清发长、发色、刘海、发型、妆容及与其他外观的区别。" : "用自由文字说明用途、动作关系、来源或希望解决的问题。";
}

function previewLibrary(resourceType: ResourceType, query: string, page: number): LibraryPage {
  const shadowItems: ResourceItem[] = resourceType === "action_card" ? Array.from({ length: 41 }, (_, index) => {
    const isBack = index >= 33;
    const number = isBack ? index - 32 : index + 1;
    const id = `${isBack ? "B" : "P"}${String(number).padStart(2, "0")}`;
    const names = ["交叉托肘与面侧抬手", "抱臂式低位扶上臂", "高肘扶后脑与低头", "侧向行进与回望", "正面站立与单手插袋"];
    return {
      key: `shadow:${id}`, resourceType, id, version: null, stableReference: null,
      displayName: names[index % names.length], description: `${isBack ? "B" : index % 3 === 0 ? "H" : index % 3 === 1 ? "T" : "F"}｜来自 6.0.0 双语影子动作模块；原始来源图仍待补。`,
      lifecycleStatus: "shadow", sourceStatus: "source_pending", relativeManifestPath: null, thumbnailPath: null,
      tags: [isBack ? "B" : index % 3 === 0 ? "H" : index % 3 === 1 ? "T" : "F", "MP-ECOM-TOPS-001@6.0.0"],
      versionCount: 1, availableVersions: [], actionSetReferences: [], duplicateSourceCount: 1, shadow: true, sensitive: false,
    };
  }) : [];
  const normalized = query.trim().toLowerCase();
  const filtered = shadowItems.filter((item) => actionCardSearchMatches(item, normalized));
  return {
    categories: categories.map((category) => ({ resourceType: category.value, formalCount: 0, shadowCount: category.value === "action_card" ? 41 : 0, draftCount: 0 })),
    resourceType, page, pageSize: 60, total: filtered.length, items: filtered.slice(page * 60, page * 60 + 60), drafts: [],
    policies: { registrationState: "unregistered", mayUpdateRegistry: false, mayWriteFormalResources: false, mayBuildPrompt: false, mayPublish: false },
  };
}

function previewDraftResult(resourceType: ResourceType, request: { displayName: string; description: string }, inputCount: number): DraftResult {
  const draftId = `RDRAFT-${resourceType.toUpperCase()}-PREVIEW`;
  const missingFields = ["正式稳定 ID", resourceType === "action_set" ? "确定性轮换策略" : "双语与来源复核"];
  return {
    draft: { draftId, targetResourceType: resourceType, displayName: request.displayName, description: request.description, createdAt: new Date().toISOString(), updatedAt: new Date().toISOString(), inputCount, missingFields, taskReady: false, workspaceRelativePath: `.fr-meta-prompt/yuancipu/workspaces/resources/${draftId}` },
    copiedInputs: [], registrationState: "unregistered", registryChanged: false, formalResourcesChanged: false, promptBuilt: false, published: false,
  };
}

function previewSelectableActionCards(): ResourceItem[] {
  return Array.from({ length: 41 }, (_, index) => {
    const back = index >= 33;
    const number = back ? index - 32 : index + 1;
    const legacy = `${back ? "B" : "P"}${String(number).padStart(2, "0")}`;
    const ordinal = index + 1;
    return {
      key: `preview-action:${legacy}`,
      resourceType: "action_card",
      id: `ACT-POSE-${String(ordinal).padStart(4, "0")}`,
      version: "1.0.0",
      stableReference: `ACT-POSE-${String(ordinal).padStart(4, "0")}@1.0.0`,
      displayName: `${legacy} 动作卡`,
      description: "可复用女装电商动作卡。",
      lifecycleStatus: "verified",
      sourceStatus: "complete",
      relativeManifestPath: null,
      thumbnailPath: `preview:${legacy}`,
      tags: [back ? "back" : index % 4 === 3 ? "side" : "front", index % 3 === 0 ? "half-body" : "full-body", "women-tops"],
      versionCount: 1,
      availableVersions: [],
      actionSetReferences: ["ASET-TOPS-001@1.1.0"],
      duplicateSourceCount: 1,
      shadow: false,
      sensitive: false,
    };
  });
}

function previewActionCardImage(label: string) {
  const hue = [...label].reduce((sum, character) => sum + character.charCodeAt(0), 220) % 360;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="720" height="960" viewBox="0 0 720 960"><rect width="720" height="960" fill="hsl(${hue} 28% 91%)"/><circle cx="360" cy="184" r="82" fill="#d6ab91"/><path d="M248 300 Q360 250 472 300 L522 610 Q430 665 360 650 Q290 665 198 610Z" fill="hsl(${hue} 38% 62%)"/><path d="M230 585 Q360 635 490 585 L555 910 H400 L360 690 L320 910 H165Z" fill="#29304a"/><path d="M248 335 L150 610 M472 335 L570 610" stroke="#d6ab91" stroke-width="46" stroke-linecap="round"/><text x="36" y="64" fill="#33384a" font-family="Segoe UI,Arial" font-size="34" font-weight="700">${label}</text></svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

function actionCardTypeMatches(item: ResourceItem, type: ActionCardType) {
  if (type === "all") return true;
  const tags = item.tags.map((tag) => tag.trim().toLowerCase());
  const has = (...aliases: string[]) => tags.some((tag) => aliases.includes(tag));
  const legacyLabels = `${item.displayName} ${item.description}`;
  if (type === "back") return has("b", "back", "back-view", "rear") || /\bB\d{2}\b/i.test(legacyLabels);
  if (type === "side") return has("side", "side-view", "profile", "side-profile");
  if (type === "half-body") return has("h", "half-body", "half body", "waist-up");
  return has("p", "front", "front-view") || /\bP\d{2}\b/i.test(legacyLabels);
}

function actionCardSearchMatches(item: ResourceItem, query: string) {
  if (!query) return true;
  const aliasType = ({ b: "back", back: "back", 背面: "back", p: "front", front: "front", 正面: "front", side: "side", 侧面: "side", h: "half-body", "half-body": "half-body", 半身: "half-body" } as Record<string, ActionCardType>)[query];
  if (aliasType) return actionCardTypeMatches(item, aliasType);
  return [item.id, item.displayName, item.description, item.stableReference ?? "", ...item.tags, ...item.actionSetReferences]
    .some((value) => value.toLowerCase().includes(query));
}

function materializeResourceVersion(parent: ResourceItem, version: ResourceVersion): ResourceItem {
  return {
    ...parent,
    key: version.stableReference,
    version: version.version,
    stableReference: version.stableReference,
    displayName: version.displayName,
    description: version.description,
    lifecycleStatus: version.lifecycleStatus,
    sourceStatus: version.sourceStatus,
    relativeManifestPath: version.relativeManifestPath,
    thumbnailPath: version.thumbnailPath,
    tags: version.tags,
    actionSetReferences: version.actionSetReferences,
  };
}

function sortMemberReferences(references: string[], actionCards: ResourceItem[]) {
  const order = new Map(actionCards.flatMap((item, index) => item.stableReference ? [[item.stableReference, index] as const] : []));
  return [...references].sort((left, right) => (order.get(left) ?? Number.MAX_SAFE_INTEGER) - (order.get(right) ?? Number.MAX_SAFE_INTEGER));
}

function previewTask(draft: Draft): DraftTask {
  return {
    draftId: draft.draftId, workspaceRelativePath: draft.workspaceRelativePath, taskRelativePath: `${draft.workspaceRelativePath}/codex-task.md`, sent: false,
    body: `请在当前 FR_Meta_prompt 仓库中核对并正式落库资源草稿。\n\n- 工作台：${draft.workspaceRelativePath}\n- 类型：${resourceTypeLabel(draft.targetResourceType)}\n- 名称：${draft.displayName}\n\n请重新计算来源哈希、核对稳定 ID 与双语，不得把未登记工作台当作稳定引用。本任务不授权 canonical、Prompt 发布或删除历史资源。`,
  };
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "未知错误";
}
