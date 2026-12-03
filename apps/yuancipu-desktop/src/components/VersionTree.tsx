import { UnifiedSelect } from "./UnifiedSelect";
import { useEffect, useMemo, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent } from "react";
import { Button } from "@fluentui/react-components";
import {
  ArrowUpRegular,
  ArrowResetRegular,
  BranchForkRegular,
  FullScreenMaximizeRegular,
  PaintBrushRegular,
  ZoomInRegular,
  ZoomOutRegular,
} from "@fluentui/react-icons";
import type { FamilyIndex, TreeNodeAppearance, VersionIndex } from "../App";
import { versionIsVisible } from "../versionVisibility";
import "./VersionTree.css";

type TreeMode = "focus" | "full";

type VersionTreeProps = {
  family: FamilyIndex;
  families: FamilyIndex[];
  mode: TreeMode;
  scale: number;
  offset: Point;
  customPositions: Record<string, Point>;
  nodeAppearances: Record<string, TreeNodeAppearance>;
  selectedVersion: string | null;
  onFamilyChange: (promptId: string) => void;
  onModeChange: (mode: TreeMode) => void;
  onScaleChange: (scale: number) => void;
  onOffsetChange: (offset: Point) => void;
  onPositionsChange: (positions: Record<string, Point>) => void;
  onNodeAppearancesChange: (appearances: Record<string, TreeNodeAppearance>) => void;
  onVersionChange: (version: string) => void;
};

type Point = { x: number; y: number };
type TreeLayout = { width: number; height: number; positions: Map<string, Point>; edges: Array<{ parent: string; child: string }> };

export function VersionTree({
  family,
  families,
  mode,
  scale,
  offset,
  customPositions,
  nodeAppearances,
  selectedVersion,
  onFamilyChange,
  onModeChange,
  onScaleChange,
  onOffsetChange,
  onPositionsChange,
  onNodeAppearancesChange,
  onVersionChange,
}: VersionTreeProps) {
  const [showManagedVersions, setShowManagedVersions] = useState(false);
  const [retainedFilter, setRetainedFilter] = useState<{ promptId: string; enabled: boolean } | null>(null);
  const hasRetained = family.versions.some((version) => Boolean(version.experimentId));
  const onlyRetained = retainedFilter?.promptId === family.promptId ? retainedFilter.enabled : family.versions.some((version) => version.experimentId && versionIsVisible(version));
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const [viewportWidth, setViewportWidth] = useState(0);
  const visibleVersions = useMemo(() => selectVisibleVersions(family, mode, showManagedVersions, onlyRetained), [family, mode, showManagedVersions, onlyRetained]);
  useEffect(() => {
    if (onlyRetained && visibleVersions.length && !visibleVersions.some((version) => version.version === selectedVersion)) onVersionChange(visibleVersions[visibleVersions.length - 1].version);
  }, [onlyRetained, visibleVersions, selectedVersion, onVersionChange]);
  const layout = useMemo(
    () => buildTreeLayout(visibleVersions, Math.max(900, viewportWidth)),
    [viewportWidth, visibleVersions],
  );
  const [draftPositions, setDraftPositions] = useState<Record<string, Point>>(customPositions);
  const [draggingVersion, setDraggingVersion] = useState<string | null>(null);
  const [panning, setPanning] = useState(false);
  const [appearancePanelOpen, setAppearancePanelOpen] = useState(false);
  const drag = useRef<{ version: string; pointerId: number; startX: number; startY: number; origin: Point; moved: boolean } | null>(null);
  const pan = useRef<{ pointerId: number; startX: number; startY: number; scrollLeft: number; scrollTop: number; moved: boolean } | null>(null);
  const draftPositionsRef = useRef(draftPositions);
  const scrollSaveTimer = useRef<number | null>(null);
  const suppressClick = useRef(false);
  useEffect(() => {
    setDraftPositions(customPositions);
    draftPositionsRef.current = customPositions;
  }, [customPositions, family.promptId]);
  useEffect(() => { setShowManagedVersions(false); setAppearancePanelOpen(false); }, [family.promptId]);
  useEffect(() => {
    const viewport = viewportRef.current;
    if (!viewport) return;
    const update = () => setViewportWidth(viewport.clientWidth);
    update();
    const observer = new ResizeObserver(update);
    observer.observe(viewport);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    const viewport = viewportRef.current;
    if (!viewport) return;
    const handleWheel = (event: WheelEvent) => zoomCanvas(event);
    viewport.addEventListener("wheel", handleWheel, { passive: false });
    return () => viewport.removeEventListener("wheel", handleWheel);
  }, [onOffsetChange, onScaleChange, scale]);
  useEffect(() => {
    const viewport = viewportRef.current;
    if (!viewport || pan.current) return;
    viewport.scrollTo({ left: CAMERA_MARGIN + offset.x, top: CAMERA_MARGIN + offset.y });
  }, [family.promptId, layout.height, layout.width, offset.x, offset.y, scale]);
  useEffect(() => () => {
    if (scrollSaveTimer.current !== null) window.clearTimeout(scrollSaveTimer.current);
  }, []);
  const positions = useMemo(() => {
    const resolved = new Map(layout.positions);
    for (const version of visibleVersions) {
      const override = draftPositions[version.version];
      if (override) resolved.set(version.version, override);
    }
    return resolved;
  }, [draftPositions, layout.positions, visibleVersions]);
  const currentBranch = useMemo(
    () => collectAncestors(family.versions, family.latestDraft),
    [family.latestDraft, family.versions],
  );
  const managedCount = family.versions.filter((version) => !versionIsVisible(version)).length;
  const shownActiveCount = visibleVersions.filter(versionIsVisible).length;
  const branchHiddenCount = family.versions.filter(versionIsVisible).length - shownActiveCount;
  const selectedAppearance = selectedVersion ? nodeAppearances[selectedVersion] : undefined;

  function updateSelectedAppearance(next: Partial<TreeNodeAppearance>) {
    if (!selectedVersion) return;
    onNodeAppearancesChange({
      ...nodeAppearances,
      [selectedVersion]: {
        color: selectedAppearance?.color ?? "#756EE8",
        shape: selectedAppearance?.shape ?? "rounded",
        ...next,
      },
    });
  }

  function resetSelectedAppearance() {
    if (!selectedVersion) return;
    const next = { ...nodeAppearances };
    delete next[selectedVersion];
    onNodeAppearancesChange(next);
  }

  function beginDrag(event: ReactPointerEvent<HTMLButtonElement>, version: string) {
    if (event.button !== 0) return;
    const origin = positions.get(version);
    if (!origin) return;
    event.stopPropagation();
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { version, pointerId: event.pointerId, startX: event.clientX, startY: event.clientY, origin, moved: false };
    setDraggingVersion(version);
  }

  function moveNode(event: ReactPointerEvent<HTMLButtonElement>) {
    const active = drag.current;
    if (!active || active.pointerId !== event.pointerId) return;
    event.stopPropagation();
    const dx = (event.clientX - active.startX) / scale;
    const dy = (event.clientY - active.startY) / scale;
    if (Math.hypot(event.clientX - active.startX, event.clientY - active.startY) <= 5) return;
    active.moved = true;
    const next = {
      x: Math.round(Math.min(layout.width - NODE_HALF_WIDTH, Math.max(NODE_HALF_WIDTH, active.origin.x + dx))),
      y: Math.round(Math.min(layout.height - NODE_HALF_HEIGHT, Math.max(NODE_HALF_HEIGHT, active.origin.y + dy))),
    };
    setDraftPositions((current) => {
      const updated = { ...current, [active.version]: next };
      draftPositionsRef.current = updated;
      return updated;
    });
  }

  function endDrag(event: ReactPointerEvent<HTMLButtonElement>) {
    const active = drag.current;
    if (!active || active.pointerId !== event.pointerId) return;
    event.stopPropagation();
    event.currentTarget.releasePointerCapture(event.pointerId);
    drag.current = null;
    setDraggingVersion(null);
    if (active.moved) {
      suppressClick.current = true;
      onPositionsChange(draftPositionsRef.current);
      window.requestAnimationFrame(() => { suppressClick.current = false; });
    }
  }

  function beginPan(event: ReactPointerEvent<HTMLDivElement>) {
    if (event.button !== 0) return;
    const viewport = viewportRef.current;
    if (!viewport) return;
    const target = event.target;
    if (target instanceof Element && target.closest("button, select, input, textarea, a, [role='button']")) return;
    const bounds = viewport.getBoundingClientRect();
    const verticalScrollbarWidth = Math.max(0, viewport.offsetWidth - viewport.clientWidth);
    const horizontalScrollbarHeight = Math.max(0, viewport.offsetHeight - viewport.clientHeight);
    if ((verticalScrollbarWidth > 0 && event.clientX >= bounds.right - verticalScrollbarWidth)
      || (horizontalScrollbarHeight > 0 && event.clientY >= bounds.bottom - horizontalScrollbarHeight)) return;
    viewport.setPointerCapture(event.pointerId);
    pan.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      scrollLeft: viewport.scrollLeft,
      scrollTop: viewport.scrollTop,
      moved: false,
    };
    setPanning(true);
    event.preventDefault();
  }

  function moveCanvas(event: ReactPointerEvent<HTMLDivElement>) {
    const active = pan.current;
    const viewport = viewportRef.current;
    if (!active || !viewport || active.pointerId !== event.pointerId) return;
    const dx = event.clientX - active.startX;
    const dy = event.clientY - active.startY;
    if (!active.moved && Math.hypot(dx, dy) <= 5) return;
    active.moved = true;
    viewport.scrollLeft = Math.max(0, active.scrollLeft - dx);
    viewport.scrollTop = Math.max(0, active.scrollTop - dy);
  }

  function endPan(event: ReactPointerEvent<HTMLDivElement>) {
    const active = pan.current;
    const viewport = viewportRef.current;
    if (!active || !viewport || active.pointerId !== event.pointerId) return;
    if (viewport.hasPointerCapture(event.pointerId)) viewport.releasePointerCapture(event.pointerId);
    pan.current = null;
    setPanning(false);
    if (active.moved) onOffsetChange({ x: viewport.scrollLeft - CAMERA_MARGIN, y: viewport.scrollTop - CAMERA_MARGIN });
  }

  function rememberViewportOffset() {
    if (pan.current || !viewportRef.current) return;
    if (scrollSaveTimer.current !== null) window.clearTimeout(scrollSaveTimer.current);
    scrollSaveTimer.current = window.setTimeout(() => {
      const viewport = viewportRef.current;
      if (viewport) onOffsetChange({ x: viewport.scrollLeft - CAMERA_MARGIN, y: viewport.scrollTop - CAMERA_MARGIN });
      scrollSaveTimer.current = null;
    }, 140);
  }

  function setScaleAt(nextScale: number, localX: number, localY: number) {
    const viewport = viewportRef.current;
    if (!viewport || nextScale === scale) return;
    const logicalOffset = {
      x: viewport.scrollLeft - CAMERA_MARGIN,
      y: viewport.scrollTop - CAMERA_MARGIN,
    };
    const ratio = nextScale / scale;
    onOffsetChange({
      x: (logicalOffset.x + localX) * ratio - localX,
      y: (logicalOffset.y + localY) * ratio - localY,
    });
    onScaleChange(nextScale);
  }

  function zoomCanvas(event: WheelEvent) {
    const viewport = viewportRef.current;
    if (!viewport || event.deltaY === 0) return;
    event.preventDefault();
    const bounds = viewport.getBoundingClientRect();
    setScaleAt(
      clampScale(scale + (event.deltaY < 0 ? 0.1 : -0.1)),
      event.clientX - bounds.left,
      event.clientY - bounds.top,
    );
  }

  function zoomAroundViewportCenter(direction: -1 | 1) {
    const viewport = viewportRef.current;
    if (!viewport) return;
    setScaleAt(clampScale(scale + direction * 0.1), viewport.clientWidth / 2, viewport.clientHeight / 2);
  }

  function fitCanvas() {
    const viewport = viewportRef.current;
    if (!viewport) return;
    const nextScale = clampScale(Math.min(1, (viewport.clientWidth - 40) / layout.width, (viewport.clientHeight - 40) / layout.height));
    onOffsetChange({
      x: layout.width * nextScale / 2 - viewport.clientWidth / 2,
      y: layout.height * nextScale / 2 - viewport.clientHeight / 2,
    });
    onScaleChange(nextScale);
  }

  return (
    <section className="tree-workspace" aria-label={`${family.displayName || family.titleZhCn} 版本树`} data-visible-node-count={visibleVersions.length} data-layout-width={layout.width} data-layout-height={layout.height}>
      <div className="tree-toolbar">
        <label className="tree-family-select">
          <span>家族</span>
          <UnifiedSelect aria-label="选择 Prompt 家族" value={family.promptId} onChange={(event) => onFamilyChange(event.target.value)}>
            {families.map((candidate) => <option key={candidate.promptId} value={candidate.promptId}>{candidate.displayName || candidate.titleZhCn}</option>)}
          </UnifiedSelect>
        </label>
        <div className="tree-mode" role="group" aria-label="版本树显示模式">
          {hasRetained && <Button appearance={onlyRetained ? "primary" : "subtle"} onClick={() => setRetainedFilter({ promptId: family.promptId, enabled: !onlyRetained })} aria-pressed={onlyRetained}>只看保留成果</Button>}
          <Button appearance={!onlyRetained && mode === "focus" ? "primary" : "subtle"} onClick={() => { setRetainedFilter({ promptId: family.promptId, enabled: false }); onModeChange("focus"); }} aria-pressed={!onlyRetained && mode === "focus"}>聚焦</Button>
          <Button appearance={!onlyRetained && mode === "full" ? "primary" : "subtle"} onClick={() => { setRetainedFilter({ promptId: family.promptId, enabled: false }); onModeChange("full"); }} aria-pressed={!onlyRetained && mode === "full"}>完整树</Button>
          {managedCount > 0 && <Button appearance={showManagedVersions ? "primary" : "subtle"} onClick={() => setShowManagedVersions((current) => !current)} aria-pressed={showManagedVersions}>{showManagedVersions ? "收起隐藏/归档" : `查看隐藏/归档 ${managedCount}`}</Button>}
        </div>
      </div>
      {appearancePanelOpen && selectedVersion && (
        <section className="node-appearance-panel" aria-label={`${selectedVersion} 节点外观`}>
          <div className="node-appearance-heading">
            <div><strong>{selectedVersion} 节点外观</strong><span>仅保存在这台电脑，不改变版本数据。</span></div>
            <Button appearance="subtle" size="small" onClick={resetSelectedAppearance}>恢复默认</Button>
          </div>
          <div className="node-appearance-controls">
            <fieldset>
              <legend>颜色</legend>
              <div className="node-color-options">
                {NODE_COLORS.map((color) => (
                  <button key={color.value} type="button" className={(selectedAppearance?.color ?? "#756EE8").toUpperCase() === color.value ? "active" : ""} style={{ "--swatch": color.value } as CSSProperties} aria-label={color.label} title={color.label} onClick={() => updateSelectedAppearance({ color: color.value })} />
                ))}
                <label className="node-custom-color" title="选择自定义颜色"><input type="color" value={selectedAppearance?.color ?? "#756EE8"} aria-label="选择任意节点颜色" onChange={(event) => updateSelectedAppearance({ color: event.target.value.toUpperCase() })} /><span>自定</span></label>
              </div>
            </fieldset>
            <fieldset>
              <legend>形状</legend>
              <div className="node-shape-options">
                {NODE_SHAPES.map((shape) => (
                  <button key={shape.value} type="button" className={`shape-preview shape-${shape.value}${(selectedAppearance?.shape ?? "rounded") === shape.value ? " active" : ""}`} aria-label={`使用${shape.label}节点`} aria-pressed={(selectedAppearance?.shape ?? "rounded") === shape.value} onClick={() => updateSelectedAppearance({ shape: shape.value })}>{shape.label}</button>
                ))}
              </div>
            </fieldset>
          </div>
        </section>
      )}
      <div className="tree-context">
        <span><BranchForkRegular /> {visibleVersions.length} 个当前展示{branchHiddenCount > 0 ? ` · 收起 ${branchHiddenCount} 个${onlyRetained ? "历史版本" : "旁支"}` : ""}{!showManagedVersions && managedCount > 0 ? ` · 隐藏/归档 ${managedCount} 个` : ""}</span>
        <span className="growth-direction"><ArrowUpRegular /> 演进方向</span>
      </div>
      <div className="tree-canvas">
      <div className="tree-zoom" role="group" aria-label="版本树缩放">
        <Button appearance={appearancePanelOpen ? "primary" : "subtle"} icon={<PaintBrushRegular />} aria-label="自定义选中节点的颜色和形状" title="节点外观" disabled={!selectedVersion} aria-expanded={appearancePanelOpen} onClick={() => setAppearancePanelOpen((current) => !current)} />
        <Button appearance="subtle" icon={<ArrowResetRegular />} aria-label="重置自定义布局" title="重置布局" onClick={() => { setDraftPositions({}); draftPositionsRef.current = {}; onPositionsChange({}); }} />
        <Button appearance="subtle" icon={<ZoomOutRegular />} aria-label="缩小版本树" title="缩小" onClick={() => zoomAroundViewportCenter(-1)} />
        <span>{Math.round(scale * 100)}%</span>
        <Button appearance="subtle" icon={<FullScreenMaximizeRegular />} aria-label="适合窗口" title="适合窗口" onClick={fitCanvas} />
        <Button appearance="subtle" icon={<ZoomInRegular />} aria-label="放大版本树" title="放大" onClick={() => zoomAroundViewportCenter(1)} />
      </div>
      <div
        className={`tree-viewport${panning ? " panning" : ""}`}
        ref={viewportRef}
        onPointerDown={beginPan}
        onPointerMove={moveCanvas}
        onPointerUp={endPan}
        onPointerCancel={endPan}
        onScroll={rememberViewportOffset}
        data-tree-scale={scale}
      >
        <div className="tree-scaled-area" style={{ width: layout.width * scale + CAMERA_MARGIN * 2, height: layout.height * scale + CAMERA_MARGIN * 2 }}>
          <div className="tree-stage" style={{ left: CAMERA_MARGIN, top: CAMERA_MARGIN, width: layout.width, height: layout.height, transform: `scale(${scale})` }}>
            <svg className="tree-edges" width={layout.width} height={layout.height} aria-hidden="true">
              {layout.edges.map(({ parent, child }) => {
                const start = positions.get(parent)!;
                const end = positions.get(child)!;
                const middle = (start.y + end.y) / 2;
                return <path key={`${parent}-${child}`} d={`M ${start.x} ${start.y - NODE_HALF_HEIGHT} C ${start.x} ${middle}, ${end.x} ${middle}, ${end.x} ${end.y + NODE_HALF_HEIGHT}`} />;
              })}
            </svg>
            {visibleVersions.map((version) => {
              const point = positions.get(version.version)!;
              const isRecommended = family.recommendedVersion === version.version;
              const isLatestDraft = family.latestDraft === version.version;
              const appearance = nodeAppearances[version.version];
              return (
                <button
                  key={version.version}
                  className={`version-node${selectedVersion === version.version ? " selected" : ""}${currentBranch.has(version.version) ? " current-branch" : ""}${draggingVersion === version.version ? " dragging" : ""}${version.visibility === "hidden" ? " managed-hidden" : ""}${version.visibility === "archived" ? " managed-archived" : ""}${appearance ? ` custom-appearance shape-${appearance.shape}` : ""}`}
                  style={{ left: point.x, top: point.y, ...(appearance ? { "--node-color": appearance.color } : {}) } as CSSProperties}
                  onPointerDown={(event) => beginDrag(event, version.version)}
                  onPointerMove={moveNode}
                  onPointerUp={endDrag}
                  onPointerCancel={endDrag}
                  onClick={() => { if (!suppressClick.current) onVersionChange(version.version); }}
                  title="点击选择；拖动可永久保存自定义位置；工具栏可修改颜色和形状"
                  aria-label={`${version.version}${version.experimentId ? " 已保留" : ""} ${version.status === "released" ? "正式版" : "草稿"}${isRecommended ? " 推荐版本" : ""}${isLatestDraft ? " 最新草稿" : ""}${version.visibility === "hidden" ? " 已隐藏" : version.visibility === "archived" ? " 已归档" : ""}`}
                  aria-pressed={selectedVersion === version.version}
                >
                  <span className="version-node-head"><strong>{version.version}</strong><i className={version.status === "released" ? "released" : "draft"} /></span>
                  <span className="version-node-kind">{version.displayName ?? version.titleZhCn ?? (version.contentType === "skill" ? "Skill 版本" : "Prompt 版本")}</span>
                  <span className="version-node-meta">{version.contentType === "skill" ? "Skill" : "Prompt"} · {version.runs.length} Run</span>
                  <span className="version-node-flags">{version.experimentId && <em>已保留</em>}{version.satisfactionGrade && <em className="satisfaction">{version.satisfactionGrade}</em>}{isRecommended && <em>推荐</em>}{isLatestDraft && <em>当前</em>}{version.visibility === "hidden" && <em className="muted">隐藏</em>}{version.visibility === "archived" && <em className="muted">归档</em>}{!version.contentComplete && <em className="warning">不完整</em>}</span>
                </button>
              );
            })}
          </div>
        </div>
      </div>
      </div>
      <div className="tree-legend" aria-label="版本树图例"><span>空白拖动画布 · 滚轮缩放 · 拖动节点保存位置</span><span><i className="recommended" /> 推荐版本</span><span><i className="branch" /> 当前工作分支</span><span><i className="released" /> 正式版</span></div>
    </section>
  );
}

const NODE_COLORS = [
  { value: "#756EE8", label: "蓝紫" },
  { value: "#2F80ED", label: "湖蓝" },
  { value: "#159A80", label: "青绿" },
  { value: "#6E9E35", label: "叶绿" },
  { value: "#D28B25", label: "琥珀" },
  { value: "#D05C62", label: "珊瑚" },
  { value: "#B15BB5", label: "莓紫" },
  { value: "#687080", label: "石墨" },
];

const NODE_SHAPES: Array<{ value: TreeNodeAppearance["shape"]; label: string }> = [
  { value: "rounded", label: "圆角" },
  { value: "pill", label: "胶囊" },
  { value: "square", label: "方角" },
  { value: "leaf", label: "叶片" },
];

function selectVisibleVersions(family: FamilyIndex, mode: TreeMode, showManagedVersions: boolean, onlyRetained: boolean) {
  const available = showManagedVersions ? family.versions : family.versions.filter(versionIsVisible);
  if (onlyRetained) return available.filter((version) => Boolean(version.experimentId)).sort(compareVersions);
  if (mode === "full") return [...available].sort(compareVersions);
  const visible = new Set<string>();
  for (const target of [family.recommendedVersion, family.latestRelease, family.latestDraft]) {
    collectAncestors(family.versions, target).forEach((version) => visible.add(version));
  }
  return available.filter((version) => visible.has(version.version) || (showManagedVersions && !versionIsVisible(version))).sort(compareVersions);
}

function collectAncestors(versions: VersionIndex[], start: string | null) {
  const result = new Set<string>();
  const byVersion = new Map(versions.map((version) => [version.version, version]));
  let current = start ? byVersion.get(start) : undefined;
  while (current && !result.has(current.version)) {
    result.add(current.version);
    current = current.parentVersion ? byVersion.get(current.parentVersion) : undefined;
  }
  return result;
}

const NODE_HALF_WIDTH = 115;
const NODE_HALF_HEIGHT = 63;
const CAMERA_MARGIN = 2048;

function buildTreeLayout(versions: VersionIndex[], minimumWidth = 900): TreeLayout {
  const byVersion = new Map(versions.map((version) => [version.version, version]));
  const children = new Map<string, VersionIndex[]>();
  for (const version of versions) {
    if (version.parentVersion && byVersion.has(version.parentVersion)) {
      const siblings = children.get(version.parentVersion) ?? [];
      siblings.push(version);
      children.set(version.parentVersion, siblings);
    }
  }
  children.forEach((siblings) => siblings.sort(compareVersions));
  const roots = versions
    .filter((version) => !version.parentVersion || !byVersion.has(version.parentVersion))
    .sort(compareVersions);
  const depths = new Map<string, number>();
  const assignDepth = (version: VersionIndex, depth: number) => {
    depths.set(version.version, depth);
    for (const child of children.get(version.version) ?? []) assignDepth(child, depth + 1);
  };
  roots.forEach((root) => assignDepth(root, 0));
  const maxDepth = Math.max(0, ...depths.values());
  const rawX = new Map<string, number>();
  let leaf = 0;
  const assignX = (version: VersionIndex): number => {
    const descendants = children.get(version.version) ?? [];
    const x = descendants.length ? descendants.map(assignX).reduce((sum, value) => sum + value, 0) / descendants.length : leaf++;
    rawX.set(version.version, x);
    return x;
  };
  roots.forEach(assignX);
  const width = Math.max(minimumWidth, Math.max(1, leaf) * 320 + NODE_HALF_WIDTH * 2);
  const height = Math.max(680, (maxDepth + 1) * 154 + 190);
  const positions = new Map<string, Point>();
  const laneWidth = leaf <= 1 ? 0 : (width - NODE_HALF_WIDTH * 2 - 40) / (leaf - 1);
  for (const version of versions) {
    const x = leaf <= 1 ? width / 2 : NODE_HALF_WIDTH + 20 + (rawX.get(version.version) ?? 0) * laneWidth;
    const depth = depths.get(version.version) ?? 0;
    const y = 92 + (maxDepth - depth) * 154;
    positions.set(version.version, { x, y });
  }
  const edges = versions
    .filter((version) => version.parentVersion && byVersion.has(version.parentVersion))
    .map((version) => ({ parent: version.parentVersion!, child: version.version }));
  return { width, height, positions, edges };
}

function compareVersions(left: VersionIndex, right: VersionIndex) {
  return compareSemanticVersions(left.version, right.version);
}

function compareSemanticVersions(left: string, right: string) {
  const leftParts = left.split(/[.-]/).map((part) => Number(part) || 0);
  const rightParts = right.split(/[.-]/).map((part) => Number(part) || 0);
  for (let index = 0; index < Math.max(leftParts.length, rightParts.length); index++) {
    const difference = (leftParts[index] ?? 0) - (rightParts[index] ?? 0);
    if (difference) return difference;
  }
  return left.localeCompare(right);
}

function clampScale(value: number) {
  return Math.round(Math.min(1.6, Math.max(0.3, value)) * 10) / 10;
}
