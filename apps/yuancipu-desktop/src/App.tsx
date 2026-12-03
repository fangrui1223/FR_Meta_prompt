import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Button,
  Card,
  Input,
  MessageBar,
  MessageBarBody,
  MessageBarTitle,
  Spinner,
} from "@fluentui/react-components";
import {
  BranchCompareRegular,
  BranchForkRegular,
  AddRegular,
  BoxMultipleRegular,
  DesktopPulseRegular,
  DocumentEditRegular,
  EditRegular,
  FolderOpenRegular,
  GridRegular,
  InfoRegular,
  SearchRegular,
  TrayItemAddRegular,
} from "@fluentui/react-icons";
import "./App.css";
import "./usage-guide.css";
import "./workspace-shell.css";
import "./workspace-panels.css";
import { versionIsVisible } from "./versionVisibility";
import { VersionTree } from "./components/VersionTree";
import { FamilyWorkspaceTree } from "./components/FamilyWorkspaceTree";
import { NewFamilyWizard } from "./components/NewFamilyWizard";
import { VersionQuickView } from "./components/VersionQuickView";
import { VersionDetailDialog } from "./components/VersionDetailDialog";
import { VersionManagementDialog, type ManagementSaveResult } from "./components/VersionManagementDialog";
import { FamilyManagementDialog, type FamilyManagementSaveResult } from "./components/FamilyManagementDialog";
import type { RecommendationResult } from "./components/RecommendationDialog";
import type { PublicationResult } from "./components/PublicationDialog";
import type { UsageGuide } from "./components/VersionUsageGuide";
import { DiagnosticsWorkspace } from "./components/DiagnosticsWorkspace";

type HealthStatus = {
  app: string;
  version: string;
  backend: string;
};

type EnvironmentDiagnosticsResult = {
  generatedAtEpochMs: number;
  overallStatus: "passed" | "needs_attention";
  checks: Array<{ id: string; label: string; status: "passed" | "failed"; summary: string; details: string; durationMs: number }>;
};

type RepositorySummary = {
  path: string;
  name: string;
  repositoryId: string;
  schemaVersion: number;
  updatedAt: string | null;
  promptFamilyCount: number;
  caseCount: number;
  runCount: number;
  comparisonCount: number;
};

type RepositorySelectionState = {
  status: "ready" | "missing" | "unavailable";
  repository: RepositorySummary | null;
  path: string | null;
  error: string | null;
};

type RepositoryUiStatus = RepositorySelectionState["status"] | "loading" | "browser";

type RepositoryIndex = {
  status: "ready" | "needs_attention";
  families: FamilyIndex[];
  diagnostics: Array<{ severity: string; message: string }>;
};

type FamilyWorkspaceIndex = {
  workspaces: FamilyWorkspaceSummary[];
  diagnostics: string[];
};

export type FamilyWorkspaceSummary = {
  workspaceId: string;
  promptId: string;
  displayName: string;
  initialVersion: string;
  contentType: string;
  createdAt: string;
  updatedAt: string;
  chineseState: string;
  englishState: string;
  publishBlockers: string[];
  stableReferenceAvailable: false;
};

export type FamilyIndex = {
  promptId: string;
  titleZhCn: string;
  titleEnUs: string | null;
  path: string;
  familyStatus: string;
  sourceLanguage: string;
  languages: string[];
  latestRelease: string | null;
  recommendedVersion: string | null;
  latestDraft: string | null;
  evidenceStatus: string;
  targetModels: string[];
  tags: string[];
  caseCount: number;
  runCount: number;
  managementPresent?: boolean;
  managementUpdatedAt?: string | null;
  displayName?: string | null;
  notes?: string | null;
  coverImage?: string | null;
  coverRunId?: string | null;
  coverMode?: string | null;
  versions: VersionIndex[];
};

export type VersionIndex = {
  version: string;
  experimentId?: string | null;
  status: string;
  createdAt: string;
  parentVersion: string | null;
  titleZhCn?: string | null;
  titleEnUs?: string | null;
  contentType: string;
  contentComplete: boolean;
  outputCount?: number | null;
  referenceCount?: number | null;
  changeSummary?: string | null;
  displayName?: string | null;
  notes?: string | null;
  satisfactionGrade?: string | null;
  iterationSummary?: { reason: string; solvedIssues: string[]; remainingIssues: string[] } | null;
  iterationSummarySource?: "manifest" | "management" | null;
  usageGuide?: UsageGuide | null;
  usageGuideSource?: "contract" | "management" | null;
  representativeRun?: string | null;
  visibility?: string;
  runs: RunIndex[];
};

export type RunIndex = {
  runId: string;
  createdAt: string;
  status?: string;
  runMode?: string;
  promptReference?: string;
  primaryPromptReference?: string | null;
  executionReference?: string | null;
  executionArtifact?: Record<string, unknown> | null;
  caseReference?: string;
  generatedShots?: string[];
  coverage?: number;
  contactSheet: string | null;
};

type RepositoryChangeBatch = { paths: string[] };

type DraftSessionState = {
  target_reference: string;
  content_type: "prompt" | "skill";
  last_saved_at: string;
  recovery_directory: string;
  external_conflict: boolean;
};

type LocalUiState = {
  $schema: string;
  schema_version: number;
  repository_id: string;
  updated_at: string;
  navigation: { last_family: string | null; last_version: string | null; last_view: string; last_run: string | null };
  preferences: { theme: string; prompt_language: string; copy_action: "prompt-zh-CN" | "prompt-en-US" | "skill-master" | "exact-reference"; tree_mode: string };
  tree_layouts: Record<string, {
    scale: number;
    offset: { x: number; y: number };
    node_positions: Record<string, { x: number; y: number }>;
    collapsed_versions: string[];
    node_appearances?: Record<string, TreeNodeAppearance>;
  }>;
  intake_defaults: { reasoning_model: string; image_platform: string; image_model: string };
  draft_sessions: Record<string, DraftSessionState>;
};

export type TreeNodeAppearance = {
  color: string;
  shape: "rounded" | "pill" | "square" | "leaf";
};

type ThumbnailData = { dataUrl: string };
type ViewId = "experiments" | "families" | "tree" | "compare" | "intake" | "resources" | "drafts" | "diagnostics";
type FamilyFilter = "all" | "released" | "draft";
type ManagementLinkResult = { promptId: string; version: string | null; updatedAt: string; representativeRun: string | null; coverMode: string; coverRunId: string | null; coverImage: string | null };
type ManagementVisibilityResult = { promptId: string; version: string; updatedAt: string; visibility: "visible" | "hidden" | "archived" };

const navigation = [
  { id: "experiments" as const, label: "试验", icon: <DocumentEditRegular /> },
  { id: "families" as const, label: "家族", icon: <GridRegular /> },
  { id: "tree" as const, label: "版本树", icon: <BranchForkRegular /> },
  { id: "compare" as const, label: "对比", icon: <BranchCompareRegular /> },
  { id: "intake" as const, label: "收件", icon: <TrayItemAddRegular /> },
  { id: "resources" as const, label: "资源库", icon: <BoxMultipleRegular /> },
  { id: "drafts" as const, label: "草稿", icon: <DocumentEditRegular /> },
];

const IntakeWorkspace = lazy(() => import("./components/IntakeWorkspace").then((module) => ({ default: module.IntakeWorkspace })));
const CompareWorkspace = lazy(() => import("./components/CompareWorkspace").then((module) => ({ default: module.CompareWorkspace })));
const ResourceLibraryWorkspace = lazy(() => import("./components/ResourceLibraryWorkspace").then((module) => ({ default: module.ResourceLibraryWorkspace })));
const DraftWorkspace = lazy(() => import("./components/DraftWorkspace").then((module) => ({ default: module.DraftWorkspace })));
const ExperimentWorkspace = lazy(() => import("./components/ExperimentWorkspace").then((module) => ({ default: module.ExperimentWorkspace })));

function App() {
  const [health, setHealth] = useState<HealthStatus | null>(null);
  const [environmentDiagnostics, setEnvironmentDiagnostics] = useState<EnvironmentDiagnosticsResult | null>(null);
  const [environmentError, setEnvironmentError] = useState<string | null>(null);
  const [repository, setRepository] = useState<RepositorySummary | null>(null);
  const [repositoryStatus, setRepositoryStatus] = useState<RepositoryUiStatus>("loading");
  const [repositoryError, setRepositoryError] = useState<string | null>(null);
  const [localStateWarning, setLocalStateWarning] = useState<string | null>(null);
  const [unavailablePath, setUnavailablePath] = useState<string | null>(null);
  const [isSelecting, setIsSelecting] = useState(false);
  const [sidebarStatusOpen, setSidebarStatusOpen] = useState(false);
  const sidebarStatusRef = useRef<HTMLDivElement | null>(null);
  const [repositoryIndex, setRepositoryIndex] = useState<RepositoryIndex | null>(null);
  const [familyWorkspaceIndex, setFamilyWorkspaceIndex] = useState<FamilyWorkspaceIndex>({ workspaces: [], diagnostics: [] });
  const [indexStatus, setIndexStatus] = useState<"idle" | "loading" | "ready" | "error">("idle");
  const [refreshMessage, setRefreshMessage] = useState<string | null>(null);
  const [localUiState, setLocalUiState] = useState<LocalUiState | null>(null);
  const [activeView, setActiveView] = useState<ViewId>("experiments");
  const [experimentStart, setExperimentStart] = useState<{ promptId: string; version: string; token: number } | null>(null);
  const [selectedFamilyId, setSelectedFamilyId] = useState<string | null>(null);
  const [familyQuery, setFamilyQuery] = useState("");
  const [familyFilter, setFamilyFilter] = useState<FamilyFilter>("all");
  const [familyCovers, setFamilyCovers] = useState<Record<string, string>>({});
  const [treeMode, setTreeMode] = useState<"focus" | "full">("focus");
  const [treeScale, setTreeScale] = useState(0.8);
  const [treeOffset, setTreeOffset] = useState({ x: 0, y: 0 });
  const [treePositions, setTreePositions] = useState<Record<string, { x: number; y: number }>>({});
  const [treeNodeAppearances, setTreeNodeAppearances] = useState<Record<string, TreeNodeAppearance>>({});
  const [selectedVersionId, setSelectedVersionId] = useState<string | null>(null);
  const [detailTarget, setDetailTarget] = useState<{ family: FamilyIndex; version: VersionIndex; runId: string | null } | null>(null);
  const [managementTarget, setManagementTarget] = useState<{ family: FamilyIndex; version: VersionIndex } | null>(null);
  const [familyManagementTarget, setFamilyManagementTarget] = useState<FamilyIndex | null>(null);
  const [newFamilyOpen, setNewFamilyOpen] = useState(false);
  const handleRecoverySessionChange = useCallback((key: string, session: DraftSessionState) => {
    setLocalUiState((current) => current ? ({
      ...current,
      draft_sessions: {
        ...current.draft_sessions,
        [key]: session,
      },
    }) : current);
  }, []);
  const isTauri = "__TAURI_INTERNALS__" in window;

  useEffect(() => {
    if (!sidebarStatusOpen) return;
    const closeOnOutsidePointer = (event: PointerEvent) => {
      if (!sidebarStatusRef.current?.contains(event.target as Node)) setSidebarStatusOpen(false);
    };
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") setSidebarStatusOpen(false);
    };
    document.addEventListener("pointerdown", closeOnOutsidePointer);
    document.addEventListener("keydown", closeOnEscape);
    return () => {
      document.removeEventListener("pointerdown", closeOnOutsidePointer);
      document.removeEventListener("keydown", closeOnEscape);
    };
  }, [sidebarStatusOpen]);

  useEffect(() => {
    if (!isTauri) {
      setRepositoryStatus("browser");
      return;
    }

    invoke<HealthStatus>("health_check").then(setHealth).catch(() => setHealth(null));
    invoke<EnvironmentDiagnosticsResult>("run_environment_diagnostics")
      .then((result) => { setEnvironmentDiagnostics(result); setEnvironmentError(null); })
      .catch((error: unknown) => { setEnvironmentDiagnostics(null); setEnvironmentError(normalizeError(error)); });
    invoke<RepositorySelectionState>("load_repository_selection")
      .then((state) => {
        setRepository(state.repository);
        setRepositoryStatus(state.status);
        setRepositoryError(state.error);
        setUnavailablePath(state.path);
      })
      .catch((error: unknown) => {
        setRepositoryStatus("unavailable");
        setRepositoryError(normalizeError(error));
      });
  }, [isTauri]);

  useEffect(() => {
    if (isTauri || !import.meta.env.DEV || !new URLSearchParams(window.location.search).has("repository-preview")) return;
    let active = true;
    const previewParameters = new URLSearchParams(window.location.search);
    const requestedCount = Number(previewParameters.get("family-count") ?? "2");
    const familyCount = Number.isFinite(requestedCount) ? Math.min(30, Math.max(2, Math.round(requestedCount))) : 2;
    const requestedVersionCount = Number(previewParameters.get("version-count") ?? "0");
    const versionCount = Number.isFinite(requestedVersionCount) && requestedVersionCount > 0
      ? Math.min(80, Math.max(12, Math.round(requestedVersionCount)))
      : undefined;
    import("./previewData").then(({ createPreviewData }) => {
      if (!active) return;
      const { repository: previewRepository, index: previewRepositoryIndex } = createPreviewData(familyCount, previewParameters.has("skill-preview"), versionCount);
      if (previewParameters.has("preview-retained")) {
        for (const family of previewRepositoryIndex.families) {
          const versions: VersionIndex[] = family.versions;
          const visible = versions.filter(versionIsVisible);
          const retained = visible[visible.length - 1];
          if (retained) retained.experimentId = "EXP-PREVIEW-RETAINED";
          const hidden = versions.find((version) => version.version !== retained?.version);
          if (hidden) { hidden.experimentId = "EXP-PREVIEW-HIDDEN"; hidden.visibility = "hidden"; }
        }
      }
      setRepository(previewRepository);
      setRepositoryIndex(previewRepositoryIndex);
      setRepositoryStatus("ready");
      setIndexStatus("ready");
      setRefreshMessage("开发预览数据");
      if (previewParameters.has("workspace-preview")) {
        setFamilyWorkspaceIndex({ workspaces: [previewFamilyWorkspace()], diagnostics: [] });
        setSelectedFamilyId("MP-ECOM-DRESSES-001");
        setActiveView("tree");
      } else {
        setActiveView("experiments");
      }
    });
    return () => {
      active = false;
    };
  }, [isTauri]);

  useEffect(() => {
    if (!isTauri || !repository) return;
    const selectedRepository = repository;
    let active = true;
    let unlisten: UnlistenFn | undefined;

    async function refreshIndex(reason?: string) {
      setIndexStatus("loading");
      try {
        const [index, workspaceIndex] = await Promise.all([
          invoke<RepositoryIndex>("build_repository_index", { path: selectedRepository.path }),
          invoke<FamilyWorkspaceIndex>("list_family_workspaces", { repositoryPath: selectedRepository.path }),
        ]);
        if (!active) return;
        setRepositoryIndex(index);
        setFamilyWorkspaceIndex(workspaceIndex);
        setIndexStatus("ready");
        setRefreshMessage(reason ?? "真实仓库索引已建立");
      } catch (error) {
        if (!active) return;
        setIndexStatus("error");
        setRepositoryError(normalizeError(error));
      }
    }

    async function connectIndex() {
      invoke<LocalUiState>("load_local_ui_state", {
        repositoryPath: selectedRepository.path,
      })
        .then((state) => {
          if (!active) return;
          setLocalStateWarning(null);
          setLocalUiState(state);
          // Daily work opens on the current experiment; tree positions are restored separately.
          setActiveView("experiments");
          setSelectedFamilyId(state.navigation.last_family);
          setSelectedVersionId(state.navigation.last_version);
          setTreeMode(state.preferences.tree_mode === "full" ? "full" : "focus");
          if (state.navigation.last_family && state.tree_layouts[state.navigation.last_family]) {
            setTreeScale(state.tree_layouts[state.navigation.last_family].scale);
          }
        })
        .catch((error: unknown) => {
          if (active) setLocalStateWarning(`界面偏好已安全恢复为默认值：${normalizeError(error)}`);
        });
      await refreshIndex();
      if (!active) return;
      const dispose = await listen<RepositoryChangeBatch>("repository-files-changed", (event) => {
        void refreshIndex(`检测到 ${event.payload.paths.length} 个文件变化，已合并刷新`);
      });
      if (!active) {
        dispose();
        return;
      }
      unlisten = dispose;
      await invoke("start_repository_watch", { path: selectedRepository.path });
    }

    connectIndex().catch((error: unknown) => {
      if (!active) return;
      setIndexStatus("error");
      setRepositoryError(normalizeError(error));
    });

    return () => {
      active = false;
      unlisten?.();
    };
  }, [isTauri, repository]);

  useEffect(() => {
    if (!isTauri || !repository || !repositoryIndex) return;
    const selectedRepository = repository;
    let active = true;
    let cursor = 0;
    const jobs = repositoryIndex.families
      .map((family) => ({ family, source: chooseFamilyCover(family) }))
      .filter((job): job is { family: FamilyIndex; source: string } => Boolean(job.source));
    setFamilyCovers({});

    async function worker() {
      while (active && cursor < jobs.length) {
        const job = jobs[cursor++];
        try {
          const thumbnail = await invoke<ThumbnailData>("get_or_create_thumbnail", {
            repositoryPath: selectedRepository.path,
            relativeImagePath: job.source,
            maxEdge: 560,
          });
          if (active) {
            setFamilyCovers((current) => ({ ...current, [job.family.promptId]: thumbnail.dataUrl }));
          }
        } catch {
          // A missing or unsupported cover is represented by the built-in branch placeholder.
        }
      }
    }

    void Promise.all(Array.from({ length: Math.min(4, jobs.length) }, () => worker()));
    return () => {
      active = false;
    };
  }, [isTauri, repository, repositoryIndex]);

  useEffect(() => {
    if (!isTauri || !repository || !localUiState) return;
    const timer = window.setTimeout(() => {
      const nextState: LocalUiState = {
        ...localUiState,
        navigation: {
          ...localUiState.navigation,
          last_family: selectedFamilyId,
          last_version: selectedVersionId,
          last_view: activeView,
        },
        preferences: {
          ...localUiState.preferences,
          tree_mode: treeMode,
        },
        tree_layouts: selectedFamilyId ? {
          ...localUiState.tree_layouts,
          [selectedFamilyId]: {
            ...(localUiState.tree_layouts[selectedFamilyId] ?? { offset: { x: 0, y: 0 }, node_positions: {}, collapsed_versions: [], node_appearances: {} }),
            scale: treeScale,
            offset: treeOffset,
            node_positions: treePositions,
            node_appearances: treeNodeAppearances,
          },
        } : localUiState.tree_layouts,
      };
      invoke("save_local_ui_state", {
        repositoryPath: repository.path,
        state: nextState,
      }).then(() => setLocalStateWarning(null))
        .catch((error: unknown) => setLocalStateWarning(`界面偏好暂未保存：${normalizeError(error)}`));
    }, 350);
    return () => window.clearTimeout(timer);
  }, [activeView, isTauri, localUiState, repository, selectedFamilyId, selectedVersionId, treeMode, treeNodeAppearances, treeOffset, treePositions, treeScale]);

  useEffect(() => {
    document.querySelector<HTMLElement>(".workspace")?.scrollTo({ top: 0, left: 0 });
  }, [activeView]);

  async function chooseRepository() {
    if (!isTauri || isSelecting) return;
    setIsSelecting(true);
    setRepositoryError(null);
    setLocalStateWarning(null);

    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "选择 FR_Meta_prompt 仓库",
      });
      if (!selected) return;

      const state = await invoke<RepositorySelectionState>("save_repository_selection", {
        path: selected,
      });
      setRepository(state.repository);
      setRepositoryIndex(null);
      setFamilyWorkspaceIndex({ workspaces: [], diagnostics: [] });
      setIndexStatus("idle");
      setRepositoryStatus(state.status);
      setRepositoryError(state.error);
      setUnavailablePath(null);
    } catch (error) {
      setRepositoryStatus("unavailable");
      setRepositoryError(normalizeError(error));
    } finally {
      setIsSelecting(false);
    }
  }

  const filteredFamilies = useMemo(() => {
    const query = familyQuery.trim().toLocaleLowerCase("zh-CN");
    return (repositoryIndex?.families ?? []).filter((family) => {
      if (familyFilter === "released" && !family.latestRelease) return false;
      if (familyFilter === "draft" && family.latestRelease) return false;
      if (!query) return true;
      return [
        family.promptId,
        family.displayName ?? "",
        family.titleZhCn,
        family.titleEnUs ?? "",
        ...family.tags,
        ...family.targetModels,
      ].some((value) => value.toLocaleLowerCase("zh-CN").includes(query));
    });
  }, [familyFilter, familyQuery, repositoryIndex]);

  const selectedFamily = repositoryIndex?.families.find((family) => family.promptId === selectedFamilyId) ?? null;
  const selectedWorkspace = familyWorkspaceIndex.workspaces.find((workspace) => workspace.promptId === selectedFamilyId) ?? null;
  const selectedVersion = selectedFamily?.versions.find((version) => version.version === selectedVersionId) ?? null;
  const diagnosticsFamily = selectedFamily ?? repositoryIndex?.families[0] ?? null;
  const diagnosticsVersion = diagnosticsFamily?.versions.find((version) => version.version === selectedVersionId)
    ?? diagnosticsFamily?.versions.find((version) => version.version === diagnosticsFamily.latestDraft)
    ?? diagnosticsFamily?.versions.find((version) => version.version === diagnosticsFamily.recommendedVersion)
    ?? diagnosticsFamily?.versions[diagnosticsFamily.versions.length - 1]
    ?? null;
  const viewHeading = getViewHeading(activeView, selectedFamily, selectedWorkspace);
  const failedEnvironmentChecks = environmentDiagnostics?.checks.filter((check) => check.status === "failed") ?? [];
  const environmentNeedsAttention = Boolean(environmentError || failedEnvironmentChecks.length);

  useEffect(() => {
    if (!selectedFamily) return;
    if (!selectedFamily.versions.some((version) => version.version === selectedVersionId)) {
      setSelectedVersionId(selectedFamily.latestDraft ?? selectedFamily.recommendedVersion ?? selectedFamily.versions[selectedFamily.versions.length - 1]?.version ?? null);
    }
  }, [selectedFamily, selectedVersionId]);

  useEffect(() => {
    if (!selectedFamilyId) return;
    const savedLayout = localUiState?.tree_layouts[selectedFamilyId];
    const savedScale = savedLayout?.scale;
    if (savedScale) setTreeScale(savedScale);
    setTreeOffset(savedLayout?.offset ?? { x: 0, y: 0 });
    setTreePositions(savedLayout?.node_positions ?? {});
    setTreeNodeAppearances(savedLayout?.node_appearances ?? {});
  }, [localUiState?.repository_id, selectedFamilyId]);

  return (
    <div className="app-shell">
      <aside className="sidebar" aria-label="主导航">
        <div className="sidebar-brand" aria-label="元词谱">
          <div className="brand-mark" aria-hidden="true">
            <svg viewBox="0 0 40 40"><path d="M8 31 18 20m0 0 8-11m-8 11 13 4M18 20l-8-4"/><circle cx="8" cy="31" r="3"/><circle cx="26" cy="9" r="3"/><circle cx="31" cy="24" r="3"/><circle cx="10" cy="16" r="3"/></svg>
          </div>
          <strong>元词谱</strong>
        </div>
        <nav className="sidebar-nav" aria-label="工作区">
          {navigation.map((item) => (
            <Button
              key={item.id}
              appearance="subtle"
              className={activeView === item.id ? "nav-item active" : "nav-item"}
              icon={item.icon}
              aria-label={item.label}
              aria-current={activeView === item.id ? "page" : undefined}
              onClick={() => setActiveView(item.id)}
            >
              {item.label}
            </Button>
          ))}
        </nav>
        <div className="sidebar-footer">
          <Button appearance="subtle" className={activeView === "diagnostics" ? "nav-item diagnostics active" : "nav-item diagnostics"} icon={<DesktopPulseRegular />} aria-label="诊断" aria-current={activeView === "diagnostics" ? "page" : undefined} onClick={() => setActiveView("diagnostics")}>诊断</Button>
          <div className="sidebar-status-shell" ref={sidebarStatusRef}>
            <Button
              appearance="subtle"
              className={`sidebar-status-trigger${environmentNeedsAttention || !repository ? " warning" : ""}`}
              icon={<FolderOpenRegular />}
              aria-label="查看仓库与环境状态"
              aria-expanded={sidebarStatusOpen}
              onClick={() => setSidebarStatusOpen((current) => !current)}
            >
              <span className="sidebar-status-label">{repository ? "本机仓库" : "选择仓库"}</span>
            </Button>
            {sidebarStatusOpen && (
              <section className="sidebar-status-popover" role="dialog" aria-label="仓库与环境状态">
                <header><div><span className="status-dot" /><strong>仓库与环境</strong></div><Button appearance="subtle" size="small" onClick={() => setSidebarStatusOpen(false)}>关闭</Button></header>
                <dl>
                  <div><dt>仓库</dt><dd>{repository?.name ?? "尚未选择"}</dd></div>
                  <div><dt>家族</dt><dd>{repository ? `${repository.promptFamilyCount} 个` : "—"}</dd></div>
                  <div><dt>环境</dt><dd>{environmentNeedsAttention ? "需要检查" : environmentDiagnostics ? "已就绪" : "正在检查"}</dd></div>
                  <div><dt>版本</dt><dd>{health ? `v${health.version}` : "界面预览"}</dd></div>
                </dl>
                <p title={repository?.path}>{repository?.path ?? unavailablePath ?? "请选择 FR_Meta_prompt 仓库"}</p>
                <footer>
                  <Button appearance="primary" icon={<FolderOpenRegular />} disabled={!isTauri || isSelecting} onClick={() => { setSidebarStatusOpen(false); void chooseRepository(); }}>{isSelecting ? "正在校验…" : repository ? "更换仓库" : "选择仓库"}</Button>
                  <Button onClick={() => { setSidebarStatusOpen(false); setActiveView("diagnostics"); }}>打开诊断</Button>
                </footer>
              </section>
            )}
          </div>
        </div>
      </aside>
      <main data-view={activeView} className={`workspace${activeView === "tree" && selectedFamily && !selectedWorkspace ? " tree-view-workspace" : ""}`}>
        <section className="workspace-heading">
          <div className="workspace-heading-main"><h1>{viewHeading.title}</h1><p className="eyebrow" title={viewHeading.eyebrow}>{viewHeading.eyebrow}</p></div>
          <details className="workspace-help" key={activeView}>
            <summary aria-label={`${viewHeading.title}说明`} title="查看页面说明"><InfoRegular /><span>说明</span></summary>
            <p>{viewHeading.description}</p>
          </details>
        </section>
        {environmentNeedsAttention && (
          <MessageBar intent="warning" className="environment-message">
            <MessageBarBody>
              <MessageBarTitle>便携环境需要处理</MessageBarTitle>
              {environmentError ?? `未通过：${failedEnvironmentChecks.map((check) => check.label).join("、")}。浏览仍可继续；相关校验、图片同步或本地历史功能可能不可用。`}
              {repositoryIndex && <Button appearance="transparent" size="small" onClick={() => setActiveView("diagnostics")}>打开诊断</Button>}
            </MessageBarBody>
          </MessageBar>
        )}
        {repositoryError && (
          <MessageBar intent="error" className="repository-message">
            <MessageBarBody>
              <MessageBarTitle>仓库未连接</MessageBarTitle>
              {repositoryError}{unavailablePath ? ` 上次路径：${unavailablePath}` : ""}
            </MessageBarBody>
          </MessageBar>
        )}
        {localStateWarning && (
          <MessageBar intent="warning" className="local-state-message">
            <MessageBarBody>
              <MessageBarTitle>界面偏好已恢复</MessageBarTitle>
              {localStateWarning}
            </MessageBarBody>
          </MessageBar>
        )}
        {repositoryIndex && activeView === "experiments" ? (
          <Suspense fallback={<section className="empty-canvas"><Spinner label="正在打开试验工作台" /></section>}>
            <ExperimentWorkspace families={repositoryIndex.families} repositoryPath={repository?.path ?? null} isTauri={isTauri} startFrom={experimentStart}
              onRepositoryChanged={() => { if (isTauri && repository) void invoke<RepositoryIndex>("build_repository_index", { path: repository.path }).then(setRepositoryIndex).catch((error: unknown) => setRefreshMessage(normalizeError(error))); }}
              onViewVersion={(promptId, version) => { setSelectedFamilyId(promptId); setSelectedVersionId(version); setActiveView("tree"); }} />
          </Suspense>
        ) : repositoryIndex && activeView === "families" ? (
          <>
            <section className="family-toolbar" aria-label="家族搜索与筛选">
              <Input
                className="family-search"
                contentBefore={<SearchRegular />}
                value={familyQuery}
                onChange={(_, data) => setFamilyQuery(data.value)}
                placeholder="搜索名称、ID、标签或目标模型"
                aria-label="搜索 Prompt 家族"
              />
              <div className="family-filters" role="group" aria-label="家族状态筛选">
                {([['all', '全部'], ['released', '有正式版'], ['draft', '仅草稿']] as const).map(([value, label]) => (
                  <Button key={value} appearance={familyFilter === value ? "primary" : "subtle"} onClick={() => setFamilyFilter(value)} aria-pressed={familyFilter === value}>{label}</Button>
                ))}
              </div>
              <Button appearance="primary" icon={<AddRegular />} aria-label="新建 Prompt 家族" onClick={() => setNewFamilyOpen(true)}>新建家族</Button>
            </section>
            <section className="family-summary" aria-live="polite">
              <span>显示 {filteredFamilies.length} / {repositoryIndex.families.length} 个家族</span>
              <span>{familyWorkspaceIndex.workspaces.length ? `${familyWorkspaceIndex.workspaces.length} 个未登记工作台 · ` : ""}{indexStatus === "loading" ? "正在刷新" : repositoryIndex.status === "ready" ? "索引正常" : `${repositoryIndex.diagnostics.length} 项诊断`}</span>
            </section>
            {familyWorkspaceIndex.workspaces.length > 0 && <section className="family-workspace-shelf" aria-label="未登记家族工作台">
              <header><div><span>本机工作区</span><h2>内容不完整的家族草稿</h2><p>可浏览编辑；没有稳定引用，也不会进入正式索引。</p></div><strong>{familyWorkspaceIndex.workspaces.length}</strong></header>
              <div>{familyWorkspaceIndex.workspaces.map((workspace) => <button key={workspace.workspaceId} className="family-workspace-card" onClick={() => { setSelectedFamilyId(workspace.promptId); setActiveView("tree"); }}>
                <span className="workspace-card-branch" aria-hidden="true"><i /><i /></span>
                <span><strong>{workspace.displayName}</strong><small>{workspace.workspaceId}</small></span>
                <em>拟用 {workspace.initialVersion}</em><b>内容不完整</b>
              </button>)}</div>
            </section>}
            <section className="family-grid" aria-label="Prompt 家族列表">
              {filteredFamilies.map((family) => {
                const familyLabel = family.displayName || family.titleZhCn;
                return (
                  <article className="family-card" key={family.promptId}>
                    <button type="button" className="family-card-open" onClick={() => { setSelectedFamilyId(family.promptId); setActiveView("tree"); }} aria-label={`打开 ${familyLabel} 的版本树`}>
                      <div className="family-cover">
                        {familyCovers[family.promptId] ? <img src={familyCovers[family.promptId]} alt={`${familyLabel} 代表结果`} loading="lazy" /> : <div className="cover-placeholder" aria-hidden="true"><div className="branch-preview"><i/><i/><i/><i/></div></div>}
                        <span className={`family-status ${family.latestRelease ? "released" : "draft"}`}>{family.latestRelease ? "有正式版" : "仅草稿"}</span>
                      </div>
                      <div className="family-card-body">
                        <div className="family-title"><span>{familyLabel}</span><small>{family.promptId}</small></div>
                        <div className="family-tags">{family.tags.slice(0, 3).map((tag) => <span key={tag}>{tag}</span>)}</div>
                        <div className="family-metrics"><span><strong>{family.versions.length}</strong> 版本</span><span><strong>{family.runCount}</strong> Run</span><span><strong>{family.caseCount}</strong> Case</span></div>
                        <div className="family-refs"><span>推荐 {family.recommendedVersion ?? "未设置"}</span><span>最新草稿 {family.latestDraft ?? "无"}</span></div>
                      </div>
                    </button>
                    <div className="family-card-actions"><Button appearance="subtle" icon={<EditRegular />} aria-label={`编辑 ${familyLabel} 家族信息`} onClick={() => setFamilyManagementTarget(family)}>编辑家族信息</Button></div>
                  </article>
                );
              })}
              {filteredFamilies.length === 0 && <div className="family-empty"><h2>没有匹配的家族</h2><p>调整关键词或筛选条件后再试。</p></div>}
            </section>
          </>
        ) : repositoryIndex && activeView === "tree" ? (
          selectedWorkspace ? (
            <FamilyWorkspaceTree
              workspace={selectedWorkspace}
              repositoryPath={repository?.path ?? null}
              isTauri={isTauri}
              onSaved={(saved) => {
                setFamilyWorkspaceIndex((current) => ({ ...current, workspaces: current.workspaces.map((item) => item.workspaceId === saved.workspaceId ? saved : item) }));
                setRefreshMessage(saved.workspaceId + " 已保存到本机工作台");
              }}
            />
          ) : selectedFamily ? (
            <div className="tree-browser-layout">
              <VersionTree
                family={selectedFamily}
                families={repositoryIndex.families}
                mode={treeMode}
                scale={treeScale}
                offset={treeOffset}
                customPositions={treePositions}
                nodeAppearances={treeNodeAppearances}
                selectedVersion={selectedVersionId}
                onFamilyChange={(promptId) => setSelectedFamilyId(promptId)}
                onModeChange={setTreeMode}
                onScaleChange={setTreeScale}
                onOffsetChange={setTreeOffset}
                onPositionsChange={setTreePositions}
                onNodeAppearancesChange={setTreeNodeAppearances}
                onVersionChange={setSelectedVersionId}
              />
              {selectedVersion && (
                <VersionQuickView
                  family={selectedFamily}
                  version={selectedVersion}
                  repositoryPath={repository?.path ?? null}
                  isTauri={isTauri}
                  promptLanguage={localUiState?.preferences.prompt_language === "en-US" ? "en-US" : "zh-CN"}
                  onPromptLanguageChange={(language) => setLocalUiState((current) => current ? ({
                    ...current,
                    preferences: { ...current.preferences, prompt_language: language, copy_action: `prompt-${language}` },
                  }) : current)}
                  onOpenDetails={(runId) => setDetailTarget({ family: selectedFamily, version: selectedVersion, runId })}
                  onEditManagement={() => setManagementTarget({ family: selectedFamily, version: selectedVersion })}
                  onContinueExperiment={selectedVersion.contentType === "prompt" ? () => { setExperimentStart({ promptId: selectedFamily.promptId, version: selectedVersion.version, token: Date.now() }); setActiveView("experiments"); } : undefined}
                  onSetRepresentative={(runId) => setRepresentativeRun(selectedFamily, selectedVersion, runId)}
                  onSetFamilyCover={(runId) => setFamilyCoverRun(selectedFamily, runId)}
                  onSetVisibility={(visibility) => setVersionVisibility(selectedFamily, selectedVersion, visibility)}
                  onRecommendationApplied={applyRecommendationResult}
                  onPublicationApplied={applyPublicationResult}
                />
              )}
            </div>
          ) : (
            <section className="empty-canvas" aria-label="版本树空状态"><div className="branch-preview"><i/><i/><i/><i/></div><h2>先从家族页选择一个家族</h2><p>每个家族拥有独立版本树。</p></section>
          )
        ) : activeView === "compare" && repositoryIndex ? (
          <Suspense fallback={<section className="empty-canvas"><Spinner size="medium" label="正在打开 A/B 选择" /></section>}>
            <CompareWorkspace
              families={repositoryIndex.families.map((family) => ({ ...family, versions: family.versions.filter(versionIsVisible) })).filter((family) => family.versions.length > 0)}
              repositoryPath={repository?.path ?? null}
              isTauri={isTauri}
              initialFamilyId={selectedFamilyId}
              initialVersionId={selectedVersionId}
            />
          </Suspense>
        ) : activeView === "intake" && repositoryIndex ? (
          <Suspense fallback={<section className="empty-canvas"><Spinner size="medium" label="正在打开收件工作区" /></section>}>
            <IntakeWorkspace
              families={repositoryIndex.families.map((family) => ({ ...family, versions: family.versions.filter(versionIsVisible) })).filter((family) => family.versions.length > 0)}
              repositoryPath={repository?.path ?? null}
              isTauri={isTauri}
              initialFamilyId={selectedFamilyId}
              promptLanguage={localUiState?.preferences.prompt_language === "en-US" ? "en-US" : "zh-CN"}
              intakeDefaults={{
                reasoningModel: localUiState?.intake_defaults.reasoning_model || "gpt5.6",
                imagePlatform: localUiState?.intake_defaults.image_platform || "runninghub.cn",
                imageModel: localUiState?.intake_defaults.image_model || "gpt image 2",
              }}
              onIntakeDefaultsChange={(defaults) => setLocalUiState((current) => current ? ({ ...current, intake_defaults: { reasoning_model: defaults.reasoningModel, image_platform: defaults.imagePlatform, image_model: defaults.imageModel } }) : current)}
            />
          </Suspense>
        ) : activeView === "resources" && repositoryIndex ? (
          <Suspense fallback={<section className="empty-canvas"><Spinner size="medium" label="正在打开资源库" /></section>}>
            <ResourceLibraryWorkspace repositoryPath={repository?.path ?? null} isTauri={isTauri} />
          </Suspense>
        ) : activeView === "drafts" && repositoryIndex ? (
          <Suspense fallback={<section className="empty-canvas"><Spinner size="medium" label="正在打开草稿编辑器" /></section>}>
            <DraftWorkspace
              families={repositoryIndex.families}
              repositoryPath={repository?.path ?? null}
              isTauri={isTauri}
              initialFamilyId={selectedFamilyId}
              initialVersionId={selectedVersionId}
              onRecoverySessionChange={handleRecoverySessionChange}
              onRestoreVisibility={(family, version) => setVersionVisibility(family, version, "visible")}
            />
          </Suspense>
        ) : activeView === "diagnostics" && repositoryIndex ? (
          <DiagnosticsWorkspace
            repositoryPath={repository?.path ?? null}
            isTauri={isTauri}
            family={diagnosticsFamily}
            version={diagnosticsVersion}
          />
        ) : repositoryIndex ? (
          <section className="empty-canvas" aria-label={`${viewHeading.title}占位`}>
            <div className="branch-preview"><i/><i/><i/><i/></div>
            <h2>{viewHeading.title}正在接入真实对象</h2>
            <p>核心索引与安全命令已经就绪，此页面按项目计划继续实现。</p>
          </section>
        ) : (
          <>
            <section className="foundation-grid">
              <Card className="foundation-card"><span className="step">01</span><div><h2>桌面核心</h2><p>Tauri 2 与 Rust 最小权限命令桥已就绪。</p></div><span className="state ready">已连接</span></Card>
              <Card className="foundation-card"><span className="step">02</span><div><h2>设计系统</h2><p>Fluent 2 组件、SVG 图标与 Windows 主题已接入。</p></div><span className="state ready">已连接</span></Card>
              <Card className="foundation-card"><span className="step">03</span><div><h2>仓库索引</h2><p>{repository ? "仓库已验证，正在建立真实对象索引。" : "选择并验证当前 FR_Meta_prompt 仓库。"}</p></div><span className="state">{indexStatus === "loading" ? "刷新中" : repository ? "待索引" : "待选择"}</span></Card>
            </section>
            <section className="empty-canvas" aria-label="仓库连接状态">
              {repositoryStatus === "loading" ? <Spinner size="medium" label="正在恢复上次仓库" /> : <><div className="branch-preview"><i/><i/><i/><i/></div><h2>{repository ? "仓库已通过结构校验" : "先连接你的本机仓库"}</h2><p>{repository ? `${repository.promptFamilyCount} 个家族 · ${repository.caseCount} 个 Case · ${repository.runCount} 个 Run${refreshMessage ? ` · ${refreshMessage}` : ""}` : isTauri ? "选择后会记住路径，下次启动自动恢复。" : "浏览器仅用于界面预览，请在桌面版中选择仓库。"}</p>{repository && <code className="repository-path">{repository.path}</code>}</>}
            </section>
          </>
        )}
      </main>
      {detailTarget && (
        <VersionDetailDialog
          family={detailTarget.family}
          version={detailTarget.version}
          runId={detailTarget.runId}
          repositoryPath={repository?.path ?? null}
          isTauri={isTauri}
          onClose={() => setDetailTarget(null)}
        />
      )}
      {familyManagementTarget && (
        <FamilyManagementDialog
          family={familyManagementTarget}
          repositoryPath={repository?.path ?? null}
          isTauri={isTauri}
          onSaved={applyFamilyManagementResult}
          onClose={() => setFamilyManagementTarget(null)}
        />
      )}
      {managementTarget && (
        <VersionManagementDialog
          family={managementTarget.family}
          version={managementTarget.version}
          repositoryPath={repository?.path ?? null}
          isTauri={isTauri}
          onSaved={applyManagementResult}
          onClose={() => setManagementTarget(null)}
        />
      )}
      {newFamilyOpen && repositoryIndex && (
        <NewFamilyWizard
          repositoryPath={repository?.path ?? null}
          isTauri={isTauri}
          existingPromptIds={[...repositoryIndex.families.map((family) => family.promptId), ...familyWorkspaceIndex.workspaces.map((workspace) => workspace.promptId)]}
          onCreated={(workspace) => {
            setFamilyWorkspaceIndex((current) => ({ ...current, workspaces: [workspace, ...current.workspaces] }));
            setSelectedFamilyId(workspace.promptId);
            setNewFamilyOpen(false);
            setActiveView("tree");
            setRefreshMessage(workspace.workspaceId + " 已创建；registry.json 未改变");
          }}
          onClose={() => setNewFamilyOpen(false)}
        />
      )}
    </div>
  );

  function applyFamilyManagementResult(result: FamilyManagementSaveResult) {
    setRepositoryIndex((current) => current ? ({
      ...current,
      families: current.families.map((family) => family.promptId !== result.promptId ? family : ({
        ...family,
        managementPresent: true,
        managementUpdatedAt: result.updatedAt,
        displayName: result.displayName || null,
        notes: result.notes || null,
      })),
    }) : current);
    setRefreshMessage(`${result.promptId} 家族信息已保存`);
  }

  function applyManagementResult(result: ManagementSaveResult) {
    setRepositoryIndex((current) => current ? ({
      ...current,
      families: current.families.map((family) => family.promptId !== result.promptId ? family : ({
        ...family,
        managementPresent: true,
        managementUpdatedAt: result.updatedAt,
        versions: family.versions.map((item) => item.version !== result.version ? item : ({
          ...item,
          displayName: result.displayName || null,
          notes: result.notes || null,
          satisfactionGrade: result.satisfactionGrade,
          iterationSummary: result.iterationSummary,
          iterationSummarySource: "management",
          usageGuide: result.usageGuide,
          usageGuideSource: result.usageGuideSource,
        })),
      })),
    }) : current);
    setRefreshMessage(`${result.promptId}@${result.version} 管理信息已保存`);
  }

  function applyRecommendationResult(result: RecommendationResult) {
    setRepositoryIndex((current) => current ? ({
      ...current,
      families: current.families.map((family) => family.promptId !== result.promptId ? family : ({
        ...family,
        recommendedVersion: result.version,
        managementPresent: true,
        managementUpdatedAt: result.managementUpdatedAt,
      })),
    }) : current);
    setRefreshMessage(`${result.promptId}@${result.version} 已设为推荐版本`);
  }

  function applyPublicationResult(result: PublicationResult) {
    setRepositoryIndex((current) => current ? ({
      ...current,
      families: current.families.map((family) => family.promptId !== result.promptId ? family : ({
        ...family,
        latestRelease: result.latestRelease,
        latestDraft: result.latestDraft,
        recommendedVersion: result.recommendedVersion,
        familyStatus: result.latestRelease ? "released" : family.familyStatus,
        versions: family.versions.map((version) => version.version === result.version ? ({ ...version, status: "released" }) : version),
      })),
    }) : current);
    setRefreshMessage(`${result.promptId}@${result.version} 已发布；推荐版本保持${result.recommendedVersion ?? "未设置"}`);
  }

  async function setRepresentativeRun(family: FamilyIndex, version: VersionIndex, runId: string | null) {
    const result = isTauri && repository
      ? await invoke<ManagementLinkResult>("set_version_representative_run", { repositoryPath: repository.path, promptId: family.promptId, version: version.version, runId, expectedUpdatedAt: family.managementUpdatedAt ?? null })
      : { promptId: family.promptId, version: version.version, updatedAt: new Date().toISOString(), representativeRun: runId, coverMode: family.coverMode ?? "auto", coverRunId: family.coverRunId ?? null, coverImage: family.coverImage ?? null };
    applyManagementLink(result);
  }

  async function setFamilyCoverRun(family: FamilyIndex, runId: string | null) {
    const selectedRun = family.versions.flatMap((item) => item.runs).find((item) => item.runId === runId);
    const result = isTauri && repository
      ? await invoke<ManagementLinkResult>("set_family_cover_run", { repositoryPath: repository.path, promptId: family.promptId, runId, expectedUpdatedAt: family.managementUpdatedAt ?? null })
      : { promptId: family.promptId, version: null, updatedAt: new Date().toISOString(), representativeRun: null, coverMode: runId ? "manual" : "auto", coverRunId: runId, coverImage: runId ? selectedRun?.contactSheet ?? null : null };
    applyManagementLink(result);
  }

  function applyManagementLink(result: ManagementLinkResult) {
    setRepositoryIndex((current) => current ? ({ ...current, families: current.families.map((family) => family.promptId !== result.promptId ? family : ({
      ...family, managementPresent: true, managementUpdatedAt: result.updatedAt, coverMode: result.coverMode, coverRunId: result.coverRunId, coverImage: result.coverImage,
      versions: family.versions.map((version) => result.version !== version.version ? version : ({ ...version, representativeRun: result.representativeRun })),
    })) }) : current);
    setRefreshMessage(`${result.promptId} 的${result.version ? "代表 Run" : "家族封面"}已更新`);
  }

  async function setVersionVisibility(family: FamilyIndex, version: VersionIndex, visibility: "visible" | "hidden" | "archived") {
    const result = isTauri && repository
      ? await invoke<ManagementVisibilityResult>("set_version_visibility", { repositoryPath: repository.path, promptId: family.promptId, version: version.version, visibility, expectedUpdatedAt: family.managementUpdatedAt ?? null })
      : { promptId: family.promptId, version: version.version, updatedAt: new Date().toISOString(), visibility };
    setRepositoryIndex((current) => current ? ({ ...current, families: current.families.map((candidate) => candidate.promptId !== result.promptId ? candidate : ({
      ...candidate, managementPresent: true, managementUpdatedAt: result.updatedAt,
      versions: candidate.versions.map((item) => item.version === result.version ? ({ ...item, visibility: result.visibility }) : item),
    })) }) : current);
    setRefreshMessage(`${result.promptId}@${result.version} 已${result.visibility === "visible" ? "恢复显示" : result.visibility === "hidden" ? "隐藏" : "归档"}`);
    if (result.visibility !== "visible" && selectedFamilyId === result.promptId && selectedVersionId === result.version) {
      const remaining = family.versions.filter((item) => item.version !== result.version && versionIsVisible(item));
      setSelectedVersionId(remaining[remaining.length - 1]?.version ?? null);
    }
  }
}

export default App;

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error && typeof error.message === "string") {
    return error.message;
  }
  return "发生未知错误，请重新选择仓库。";
}

function chooseFamilyCover(family: FamilyIndex) {
  if (family.coverImage) return family.coverImage;
  const priorityVersions = [family.recommendedVersion, family.latestDraft]
    .filter((version): version is string => Boolean(version))
    .map((version) => family.versions.find((candidate) => candidate.version === version))
    .filter((version): version is VersionIndex => Boolean(version));

  for (const version of priorityVersions) {
    const contactSheet = [...version.runs].reverse().find((run) => run.contactSheet)?.contactSheet;
    if (contactSheet) return contactSheet;
  }

  const runs = family.versions
    .flatMap((version) => version.runs)
    .filter((run) => run.contactSheet)
    .sort((left, right) => left.createdAt.localeCompare(right.createdAt) || left.runId.localeCompare(right.runId));
  return runs.length ? runs[runs.length - 1].contactSheet : null;
}

function previewFamilyWorkspace(): FamilyWorkspaceSummary {
  return {
    workspaceId: "FAMILY-WORKSPACE-MP-ECOM-DRESSES-001",
    promptId: "MP-ECOM-DRESSES-001",
    displayName: "连衣裙电商元提示词",
    initialVersion: "1.0.0",
    contentType: "prompt",
    createdAt: "2026-08-28T08:00:00Z",
    updatedAt: "2026-08-28T08:00:00Z",
    chineseState: "draft",
    englishState: "pending_sync",
    publishBlockers: ["英文同步版待创建", "尚未登记为正式家族"],
    stableReferenceAvailable: false,
  };
}

function getViewHeading(view: ViewId, family: FamilyIndex | null, workspace: FamilyWorkspaceSummary | null = null) {
  switch (view) {
    case "experiments":
      return { eyebrow: "测试 · 讨论 · 保留成果", title: "试验工作台", description: "持续改稿和测试，满意时保留完整的一轮。" };
    case "families":
      return { eyebrow: "浏览与筛选", title: "Prompt 家族", description: "从封面、状态和标签快速找到要继续演进的家族。" };
    case "tree":
      return workspace
        ? { eyebrow: workspace.workspaceId, title: "未登记工作区树", description: workspace.displayName + " · 虚线节点仅代表本机半成品。" }
        : { eyebrow: family?.promptId ?? "Prompt · Skill 演进", title: "版本树工作区", description: family ? `${family.displayName || family.titleZhCn} · 从下往上查看 Prompt 与 Skill 演进。` : "选择家族后查看独立版本树。" };
    case "compare":
      return { eyebrow: "双版本评估", title: "版本对比", description: "每次聚焦同一机位的两版视觉差异。" };
    case "intake":
      return { eyebrow: "只整理，不评估、不提交", title: "收件与关联", description: "关联版本后导入参考图、生成图与 Run 信息。" };
    case "resources":
      return { eyebrow: "统一资源 · 组合使用 · 按规范维护", title: "资源库", description: "新增、上传和维护动作卡与版型卡，选择资源生成双语融合草稿。" };
    case "drafts":
      return { eyebrow: "自动保存与冲突保护", title: "草稿", description: "管理 Prompt 与 Skill 草稿及双语同步状态。" };
    default:
      return { eyebrow: "只诊断，不猜测修复", title: "仓库诊断", description: "查看索引、文件变化和可复制的 Codex 修复任务。" };
  }
}
