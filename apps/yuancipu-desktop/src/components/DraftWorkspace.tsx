import { UnifiedSelect } from "./UnifiedSelect";
import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type MutableRefObject,
  type ReactNode,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Button,
  MessageBar,
  MessageBarBody,
  MessageBarTitle,
  Spinner,
} from "@fluentui/react-components";
import { WarningRegular } from "@fluentui/react-icons";
import type { FamilyIndex, VersionIndex } from "../App";
import { versionIsVisible } from "../versionVisibility";
import {
  changeMarkdownBlockKind,
  createMarkdownBlock,
  dominantLineEnding,
  parseMarkdownDocument,
  serializeMarkdownDocument,
  type MarkdownBlock,
  type MarkdownBlockKind,
} from "./markdownDocumentModel";

type DraftSelector = "zh-CN" | "en-US" | "skill" | "skill-review-zh-CN";

type PromptDraftContent = {
  stableReference: string;
  promptId: string;
  version: string;
  contentType: "prompt" | "skill";
  language: DraftSelector;
  body: string;
  contentSha256: string;
  manifestSha256: string;
  bytes: number;
  utf8Bom: boolean;
  trailingNewline: boolean;
  lineEndings: { lf: number; crlf: number; cr: number };
  englishSynced: boolean;
  staticValidationState: string | null;
  semanticReviewState: string | null;
  savedAt: string | null;
};

type PromptDraftRecoverySummary = {
  recoveryId: string;
  savedAt: string;
  kind: "automatic";
  bytes: number;
  bodySha256: string;
  sourceContentSha256: string;
  sourceManifestSha256: string;
  matchesRepository: boolean;
};

type PromptDraftRecoveryList = {
  stableReference: string;
  recoveryDirectory: string;
  snapshots: PromptDraftRecoverySummary[];
};

type PromptDraftRecoveryContent = {
  recoveryId: string;
  stableReference: string;
  savedAt: string;
  kind: "automatic";
  body: string;
  bodySha256: string;
  utf8Bom: boolean;
  sourceContentSha256: string;
  sourceManifestSha256: string;
};

type PromptDraftConflict = {
  localBody: string;
  repository: PromptDraftContent;
  source: "manual" | "automatic";
  detectedAt: string;
};

type DraftWorkspaceProps = {
  families: FamilyIndex[];
  repositoryPath: string | null;
  isTauri: boolean;
  initialFamilyId: string | null;
  initialVersionId: string | null;
  onRestoreVisibility?: (family: FamilyIndex, version: VersionIndex) => Promise<void>;
  onRecoverySessionChange?: (key: string, session: {
    target_reference: string;
    content_type: "prompt" | "skill";
    last_saved_at: string;
    recovery_directory: string;
    external_conflict: boolean;
  }) => void;
};

const kindOptions: Array<{ value: MarkdownBlockKind; label: string }> = [
  { value: "paragraph", label: "正文" },
  { value: "heading-1", label: "一级标题" },
  { value: "heading-2", label: "二级标题" },
  { value: "heading-3", label: "三级标题" },
  { value: "unordered", label: "项目列表" },
  { value: "ordered", label: "编号列表" },
  { value: "quote", label: "引用" },
  { value: "divider", label: "分隔线" },
  { value: "fence", label: "代码围栏" },
];

export function DraftWorkspace({
  families,
  repositoryPath,
  isTauri,
  initialFamilyId,
  initialVersionId,
  onRestoreVisibility,
  onRecoverySessionChange,
}: DraftWorkspaceProps) {
  const [showManagedVersions, setShowManagedVersions] = useState(false);
  const editableFamilies = useMemo(
    () => families
      .map((family) => ({
        ...family,
        versions: family.versions.filter((version) => ["prompt", "skill"].includes(version.contentType) && version.status === "draft" && (showManagedVersions || versionIsVisible(version))),
      }))
      .filter((family) => family.versions.length > 0),
    [families, showManagedVersions],
  );
  const initialFamily = chooseInitialFamily(editableFamilies, initialFamilyId);
  const [familyId, setFamilyId] = useState(initialFamily?.promptId ?? "");
  const selectedFamily = editableFamilies.find((family) => family.promptId === familyId) ?? editableFamilies[0] ?? null;
  const editableVersions = selectedFamily?.versions ?? [];
  const initialVersion = selectedFamily ? chooseVersion(selectedFamily, initialVersionId) : null;
  const [versionId, setVersionId] = useState(initialVersion?.version ?? "");
  const selectedVersion = editableVersions.find((version) => version.version === versionId) ?? editableVersions[0] ?? null;
  const [language, setLanguage] = useState<DraftSelector>(defaultDraftSelector(initialVersion));
  const [draft, setDraft] = useState<PromptDraftContent | null>(null);
  const [blocks, setBlocks] = useState<MarkdownBlock[]>([]);
  const [activeBlockId, setActiveBlockId] = useState<string | null>(null);
  const [loadState, setLoadState] = useState<"idle" | "loading" | "ready" | "error">("idle");
  const [saveState, setSaveState] = useState<"idle" | "saving">("idle");
  const [recoveryState, setRecoveryState] = useState<"idle" | "loading" | "saving" | "restoring" | "error">("idle");
  const [recoveries, setRecoveries] = useState<PromptDraftRecoveryList | null>(null);
  const [recoveryNotice, setRecoveryNotice] = useState<string | null>(null);
  const [recoveryError, setRecoveryError] = useState<string | null>(null);
  const [conflict, setConflict] = useState<PromptDraftConflict | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  useEffect(() => {
    if (!editableFamilies.length) {
      setFamilyId("");
      setVersionId("");
      return;
    }
    if (!editableFamilies.some((family) => family.promptId === familyId)) {
      setFamilyId(chooseInitialFamily(editableFamilies, initialFamilyId)?.promptId ?? editableFamilies[0].promptId);
    }
  }, [editableFamilies, familyId, initialFamilyId]);

  useEffect(() => {
    if (!selectedFamily) {
      setVersionId("");
      return;
    }
    if (!editableVersions.some((version) => version.version === versionId)) {
      setVersionId(
        chooseVersion(selectedFamily, initialVersionId)?.version
          ?? selectedFamily.latestDraft
          ?? editableVersions[editableVersions.length - 1]?.version
          ?? "",
      );
    }
  }, [editableVersions, initialVersionId, selectedFamily, versionId]);

  useEffect(() => {
    if (!selectedVersion) return;
    const valid = selectedVersion.contentType === "skill"
      ? language === "skill" || language === "skill-review-zh-CN"
      : language === "zh-CN" || language === "en-US";
    if (!valid) setLanguage(defaultDraftSelector(selectedVersion));
  }, [language, selectedVersion]);

  useEffect(() => {
    if (!selectedFamily || !selectedVersion || !repositoryPath) return;
    if (!selectorMatchesVersion(language, selectedVersion)) return;
    let active = true;
    setLoadState("loading");
    setError(null);
    setNotice(null);
    setConflict(null);
    setActiveBlockId(null);
    const load = isTauri
      ? invoke<PromptDraftContent>("read_prompt_draft", {
        repositoryPath,
        promptId: selectedFamily.promptId,
        version: selectedVersion.version,
        language,
      })
      : Promise.resolve(previewDraft(selectedFamily.promptId, selectedVersion.version, language, selectedVersion.contentType));
    load.then((content) => {
      if (!active) return;
      const parsed = parseMarkdownDocument(content.body);
      if (serializeMarkdownDocument(parsed) !== content.body) {
        throw new Error("Markdown 块解析往返不一致，已停止进入编辑模式。");
      }
      setDraft(content);
      setBlocks(parsed);
      setLoadState("ready");
    }).catch((reason: unknown) => {
      if (!active) return;
      setLoadState("error");
      setDraft(null);
      setBlocks([]);
      setError(normalizeError(reason));
    });
    return () => { active = false; };
  }, [isTauri, language, repositoryPath, selectedFamily, selectedVersion]);

  useLayoutEffect(() => {
    const textarea = textareaRef.current;
    if (!textarea) return;
    textarea.style.height = "0px";
    textarea.style.height = String(Math.max(34, textarea.scrollHeight)) + "px";
  }, [activeBlockId, blocks]);

  const body = useMemo(() => serializeMarkdownDocument(blocks), [blocks]);
  const dirty = Boolean(draft && body !== draft.body);
  const activeBlock = blocks.find((block) => block.id === activeBlockId) ?? null;
  const defaultEnding = dominantLineEnding(blocks);
  const roundTripSafe = Boolean(draft && serializeMarkdownDocument(parseMarkdownDocument(draft.body)) === draft.body);
  const lineEndingLabel = draft ? formatLineEndings(draft.lineEndings) : "—";
  const restorableSnapshots = recoveries?.snapshots.filter((snapshot) => !snapshot.matchesRepository) ?? [];

  useEffect(() => {
    if (!draft || !repositoryPath) {
      setRecoveries(null);
      return;
    }
    let active = true;
    setRecoveryState("loading");
    setRecoveryError(null);
    const load = isTauri
      ? invoke<PromptDraftRecoveryList>("list_prompt_draft_recoveries", {
        repositoryPath,
        promptId: draft.promptId,
        version: draft.version,
        language: draft.language,
      })
      : Promise.resolve(previewRecoveryList(draft));
    load.then((result) => {
      if (!active) return;
      setRecoveries(result);
      setRecoveryState("idle");
    }).catch((reason: unknown) => {
      if (!active) return;
      setRecoveryState("error");
      setRecoveryError(normalizeError(reason));
    });
    return () => { active = false; };
  }, [
    draft?.contentSha256,
    draft?.language,
    draft?.manifestSha256,
    draft?.promptId,
    draft?.version,
    isTauri,
    repositoryPath,
  ]);

  useEffect(() => {
    if (!draft || !dirty || !repositoryPath || !body.trim() || saveState === "saving" || conflict) return;
    let active = true;
    const timer = window.setTimeout(() => {
      if (!active) return;
      setRecoveryState("saving");
      setRecoveryError(null);
      const save = isTauri
        ? invoke<PromptDraftRecoveryList>("save_prompt_draft_recovery", {
          repositoryPath,
          promptId: draft.promptId,
          version: draft.version,
          language: draft.language,
          body,
          expectedContentSha256: draft.contentSha256,
          expectedManifestSha256: draft.manifestSha256,
          utf8Bom: draft.utf8Bom,
        })
        : Promise.resolve(previewSavedRecovery(draft, body, recoveries));
      save.then((result) => {
        if (!active) return;
        setRecoveries(result);
        setRecoveryState("idle");
        setRecoveryNotice("未保存修改已自动备份到本机恢复区，不会进入 Git。");
        const latest = result.snapshots[0];
        if (latest) {
          onRecoverySessionChange?.(
            recoverySessionKey(draft),
            {
              target_reference: draft.stableReference,
              content_type: draft.contentType,
              last_saved_at: latest.savedAt,
              recovery_directory: result.recoveryDirectory,
              external_conflict: false,
            },
          );
        }
      }).catch((reason: unknown) => {
        if (!active) return;
        if (errorCode(reason) === "prompt_draft_conflict") {
          void openConflict(body, "automatic");
          return;
        }
        setRecoveryState("error");
        setRecoveryError(normalizeError(reason));
      });
    }, 1800);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [
    body,
    conflict,
    dirty,
    draft,
    isTauri,
    onRecoverySessionChange,
    repositoryPath,
    saveState,
  ]);

  function resetChanges() {
    if (!draft) return;
    setBlocks(parseMarkdownDocument(draft.body));
    setActiveBlockId(null);
    setNotice("已放弃本次未保存修改。");
    setError(null);
  }

  async function openConflict(localBody: string, source: "manual" | "automatic") {
    if (!draft || !repositoryPath) return;
    setRecoveryState("error");
    setRecoveryError("检测到 Codex 或其他外部修改，自动恢复与正式保存均已暂停。");
    try {
      const latest = isTauri
        ? await invoke<PromptDraftContent>("read_prompt_draft", {
          repositoryPath,
          promptId: draft.promptId,
          version: draft.version,
          language: draft.language,
        })
        : previewExternalDraft(draft);
      const parsed = parseMarkdownDocument(latest.body);
      if (serializeMarkdownDocument(parsed) !== latest.body) {
        throw new Error("仓库当前正文无法无损往返，冲突已保留但不能进入编辑器。");
      }
      const detectedAt = new Date().toISOString();
      setConflict({ localBody, repository: latest, source, detectedAt });
      setError(null);
      setNotice(null);
      onRecoverySessionChange?.(
        recoverySessionKey(draft),
        {
          target_reference: draft.stableReference,
          content_type: draft.contentType,
          last_saved_at: recoveries?.snapshots[0]?.savedAt ?? detectedAt,
          recovery_directory: recoveries?.recoveryDirectory ?? recoveryDirectoryForDraft(draft),
          external_conflict: true,
        },
      );
    } catch (reason) {
      setError("检测到外部修改，但读取仓库当前正文失败：" + normalizeError(reason));
    }
  }

  function resolveConflictWithRepository() {
    if (!conflict) return;
    setDraft(conflict.repository);
    setBlocks(parseMarkdownDocument(conflict.repository.body));
    setActiveBlockId(null);
    setConflict(null);
    setRecoveryState("idle");
    setRecoveryError(null);
    setNotice("已明确改用仓库/Codex 当前内容；没有执行额外保存。");
    markConflictResolved(conflict.repository);
  }

  function resolveConflictWithLocal() {
    if (!conflict) return;
    const localBody = conflict.localBody;
    const latest = conflict.repository;
    setDraft(latest);
    setBlocks(parseMarkdownDocument(localBody));
    setActiveBlockId(null);
    setConflict(null);
    setRecoveryState("idle");
    setRecoveryError(null);
    setNotice("已用仓库当前指纹作为新基线并保留软件内修改；请复核后手动保存。");
    markConflictResolved(latest);
  }

  function markConflictResolved(latest: PromptDraftContent) {
    const now = new Date().toISOString();
    onRecoverySessionChange?.(
      recoverySessionKey(latest),
      {
        target_reference: latest.stableReference,
        content_type: latest.contentType,
        last_saved_at: recoveries?.snapshots[0]?.savedAt ?? now,
        recovery_directory: recoveries?.recoveryDirectory ?? recoveryDirectoryForDraft(latest),
        external_conflict: false,
      },
    );
  }

  function restoreRepositoryContent() {
    if (!draft) return;
    setBlocks(parseMarkdownDocument(draft.body));
    setActiveBlockId(null);
    setRecoveryNotice("已载入上次仓库保存内容；仓库没有被改写。");
    setRecoveryError(null);
  }

  async function restoreRecovery(recoveryId: string) {
    if (!draft || !repositoryPath || recoveryState === "restoring") return;
    setRecoveryState("restoring");
    setRecoveryError(null);
    try {
      const recovered = isTauri
        ? await invoke<PromptDraftRecoveryContent>("read_prompt_draft_recovery", {
          repositoryPath,
          promptId: draft.promptId,
          version: draft.version,
          language: draft.language,
          recoveryId,
        })
        : previewRecoveredContent(draft, recoveries, recoveryId);
      if (recovered.stableReference !== draft.stableReference || recovered.utf8Bom !== draft.utf8Bom) {
        throw new Error("恢复点身份或编码与当前草稿不一致。");
      }
      const parsed = parseMarkdownDocument(recovered.body);
      if (serializeMarkdownDocument(parsed) !== recovered.body) {
        throw new Error("恢复点 Markdown 无法无损往返，已停止载入。");
      }
      setBlocks(parsed);
      setActiveBlockId(null);
      setRecoveryNotice("已把所选恢复点载入编辑器；请检查后再手动保存到仓库。");
    } catch (reason) {
      setRecoveryError(normalizeError(reason));
    } finally {
      setRecoveryState("idle");
    }
  }

  async function saveDraft() {
    if (!draft || !dirty || saveState === "saving" || !repositoryPath) return;
    if (!body.trim()) {
      setError("版本草稿不能保存为空内容。");
      return;
    }
    setSaveState("saving");
    setError(null);
    setNotice(null);
    try {
      if (!isTauri && new URLSearchParams(window.location.search).has("draft-conflict-preview")) {
        throw {
          code: "prompt_draft_conflict",
          message: "检测到外部修改：浏览器冲突预览。",
          recoverable: true,
        };
      }
      const saved = isTauri
        ? await invoke<PromptDraftContent>("save_prompt_draft", {
          repositoryPath,
          promptId: draft.promptId,
          version: draft.version,
          language: draft.language,
          body,
          expectedContentSha256: draft.contentSha256,
          expectedManifestSha256: draft.manifestSha256,
          utf8Bom: draft.utf8Bom,
        })
        : previewSavedDraft(draft, body);
      setDraft(saved);
      setBlocks(parseMarkdownDocument(saved.body));
      setActiveBlockId(null);
      setNotice(saved.contentType === "skill"
        ? "Skill 草稿已保存；静态检查和中文语义复核已重置为待处理，重新通过前不能发布。"
        : language === "zh-CN"
          ? "中文母版已保存；英文同步状态已立即失效，后续必须补齐英文并完成语义复核后才能发布。"
          : "英文草稿已保存；当前仍是待语义复核状态，复核完成前不能发布。");
    } catch (reason) {
      if (errorCode(reason) === "prompt_draft_conflict") {
        await openConflict(body, "manual");
        return;
      }
      setError(normalizeError(reason));
    } finally {
      setSaveState("idle");
    }
  }

  function updateBlock(blockId: string, text: string) {
    setBlocks((current) => current.map((block) => block.id === blockId ? { ...block, text } : block));
  }

  function setBlockKind(kind: MarkdownBlockKind) {
    if (!activeBlock) return;
    setBlocks((current) => current.map((block) => block.id === activeBlock.id ? changeMarkdownBlockKind(block, kind) : block));
  }

  function handleBlockKeyDown(event: KeyboardEvent<HTMLTextAreaElement>, block: MarkdownBlock) {
    const target = event.currentTarget;
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      const before = block.text.slice(0, target.selectionStart);
      const after = block.text.slice(target.selectionEnd);
      const nextKind = block.kind.startsWith("heading-") || block.kind === "divider" || block.kind === "fence"
        ? "paragraph"
        : block.kind;
      const next = createMarkdownBlock(nextKind, after, block.ending);
      setBlocks((current) => {
        const index = current.findIndex((candidate) => candidate.id === block.id);
        const left = { ...block, text: before, ending: defaultEnding };
        return [...current.slice(0, index), left, next, ...current.slice(index + 1)];
      });
      focusBlock(next.id, 0);
      return;
    }
    if (event.key === "Backspace" && target.selectionStart === 0 && target.selectionEnd === 0) {
      const index = blocks.findIndex((candidate) => candidate.id === block.id);
      if (index <= 0) return;
      event.preventDefault();
      const previous = blocks[index - 1];
      const cursor = previous.text.length;
      setBlocks((current) => [
        ...current.slice(0, index - 1),
        { ...previous, text: previous.text + block.text, ending: block.ending },
        ...current.slice(index + 1),
      ]);
      focusBlock(previous.id, cursor);
    }
  }

  function focusBlock(blockId: string, cursor?: number) {
    setActiveBlockId(blockId);
    window.requestAnimationFrame(() => {
      const selector = 'textarea[data-block-id="' + blockId + '"]';
      const textarea = document.querySelector<HTMLTextAreaElement>(selector);
      textarea?.focus();
      if (textarea && cursor !== undefined) textarea.setSelectionRange(cursor, cursor);
    });
  }

  function insertAfterActive() {
    const anchor = activeBlock ?? blocks[blocks.length - 1];
    const next = createMarkdownBlock("paragraph", "", anchor?.ending || defaultEnding);
    setBlocks((current) => {
      const index = anchor ? current.findIndex((candidate) => candidate.id === anchor.id) : current.length - 1;
      return [...current.slice(0, index + 1), next, ...current.slice(index + 1)];
    });
    focusBlock(next.id, 0);
  }

  function wrapSelection(left: string, right = left) {
    const textarea = textareaRef.current;
    if (!activeBlock || !textarea) return;
    const start = textarea.selectionStart;
    const end = textarea.selectionEnd;
    const selected = activeBlock.text.slice(start, end);
    const text = activeBlock.text.slice(0, start) + left + selected + right + activeBlock.text.slice(end);
    updateBlock(activeBlock.id, text);
    window.requestAnimationFrame(() => {
      textareaRef.current?.focus();
      textareaRef.current?.setSelectionRange(start + left.length, end + left.length);
    });
  }

  if (!editableFamilies.length) {
    return (
      <section className="empty-canvas" aria-label="草稿编辑空状态">
        <h2>当前没有可直接编辑的 Prompt 或 Skill 草稿</h2>
        <p>正式版本保持不可变；只有已登记且 lifecycle 为 draft 的内容可进入编辑器。</p>
        <Button onClick={() => setShowManagedVersions(!showManagedVersions)}>{showManagedVersions ? "收起隐藏与归档" : "查看隐藏与归档草稿"}</Button>
      </section>
    );
  }

  return (
    <section className="draft-workspace" aria-label="Prompt 与 Skill Markdown 文档编辑器">
      <header className="draft-selector-card">
        <div className="draft-selector-copy">
          <p className="panel-step">01 · 选择可编辑对象</p>
          <h2>只编辑已登记的 Prompt / Skill 草稿</h2>
          <p>正式版本不可编辑；Skill 只管理迭代，不安装、不调用、不执行脚本。</p>
          <label><input type="checkbox" checked={showManagedVersions} disabled={dirty || saveState === "saving"} onChange={(event) => setShowManagedVersions(event.target.checked)} />显示隐藏与归档草稿</label>
          {selectedFamily && selectedVersion && !versionIsVisible(selectedVersion) && onRestoreVisibility && <Button size="small" disabled={dirty || saveState === "saving"} onClick={() => void onRestoreVisibility(selectedFamily, selectedVersion).catch((reason: unknown) => setError(normalizeError(reason)))}>恢复正常显示</Button>}
        </div>
        <div className="draft-selectors">
          <label>
            <span>Prompt 家族</span>
            <UnifiedSelect aria-label="草稿 Prompt 家族" value={selectedFamily?.promptId ?? ""} disabled={dirty || saveState === "saving"} onChange={(event) => setFamilyId(event.target.value)}>
              {editableFamilies.map((family) => <option key={family.promptId} value={family.promptId}>{family.displayName || family.titleZhCn}</option>)}
            </UnifiedSelect>
          </label>
          <label>
            <span>草稿版本</span>
            <UnifiedSelect aria-label="草稿版本" value={versionId} disabled={dirty || saveState === "saving"} onChange={(event) => setVersionId(event.target.value)}>
              {editableVersions.map((version) => <option key={version.version} value={version.version}>{version.version + " · " + (version.displayName || version.titleZhCn || "未命名草稿")}</option>)}
            </UnifiedSelect>
          </label>
          <label>
            <span>{selectedVersion?.contentType === "skill" ? "编辑文件" : "编辑语言"}</span>
            <UnifiedSelect aria-label="草稿内容选择器" value={language} disabled={dirty || saveState === "saving"} onChange={(event) => setLanguage(event.target.value as DraftSelector)}>
              {selectedVersion?.contentType === "skill" ? <>
                <option value="skill">英文母版 · SKILL.md</option>
                <option value="skill-review-zh-CN">中文语义审阅版</option>
              </> : <>
                <option value="zh-CN">中文母版</option>
                <option value="en-US">英文同步版</option>
              </>}
            </UnifiedSelect>
          </label>
        </div>
      </header>

      {error && (
        <MessageBar intent="error">
          <MessageBarBody><MessageBarTitle>未写入仓库</MessageBarTitle>{error}</MessageBarBody>
        </MessageBar>
      )}
      {notice && (
        <MessageBar intent="success">
          <MessageBarBody><MessageBarTitle>草稿状态</MessageBarTitle>{notice}</MessageBarBody>
        </MessageBar>
      )}

      {loadState === "loading" ? (
        <div className="draft-loading"><Spinner size="medium" label="正在按稳定引用读取草稿正文" /></div>
      ) : loadState === "ready" && draft ? (
        <>
          <section className="draft-document-shell">
            <div className="draft-document-topline">
              <div>
                <p className="panel-step">02 · Markdown 原生文档编辑</p>
                <h2>{draft.stableReference}</h2>
              </div>
              <div className="draft-safety-badges" aria-label="草稿格式状态">
                <span className={roundTripSafe ? "safe" : "danger"}>{roundTripSafe ? "无损往返已通过" : "无损往返失败"}</span>
                {draft.contentType === "skill" && <span className={draft.staticValidationState === "passed" ? "safe" : "danger"}>静态检查：{draft.staticValidationState === "passed" ? "通过" : "待重新检查"}</span>}
                {draft.contentType === "skill" && <span className={draft.semanticReviewState === "passed" ? "safe" : "danger"}>中文复核：{draft.semanticReviewState === "passed" ? "通过" : "待处理"}</span>}
                <span>{lineEndingLabel}</span>
                <span>{formatBytes(draft.bytes)}</span>
              </div>
            </div>

            <div className="draft-format-toolbar" aria-label="当前文档块格式工具">
              <UnifiedSelect aria-label="当前块类型" value={activeBlock?.kind ?? "paragraph"} disabled={!activeBlock} onChange={(event) => setBlockKind(event.target.value as MarkdownBlockKind)}>
                {kindOptions.map((item) => <option key={item.value} value={item.value}>{item.label}</option>)}
              </UnifiedSelect>
              <Button appearance="subtle" disabled={!activeBlock} onClick={() => wrapSelection("**")}>粗体</Button>
              <Button appearance="subtle" disabled={!activeBlock} onClick={() => wrapSelection("*")}>斜体</Button>
              <Button appearance="subtle" disabled={!activeBlock} onClick={() => wrapSelection(String.fromCharCode(96))}>行内代码</Button>
              <Button appearance="subtle" onClick={insertAfterActive}>插入段落</Button>
              <span className="draft-toolbar-hint">单击段落开始编辑 · Enter 新建块 · Shift+Enter 保留块内换行</span>
            </div>

            <div className="markdown-document" role="document" aria-label={draft.stableReference}>
              {blocks.map((block, index) => (
                <MarkdownBlockRow
                  key={block.id}
                  block={block}
                  index={index}
                  active={activeBlockId === block.id}
                  textareaRef={activeBlockId === block.id ? textareaRef : undefined}
                  onActivate={() => focusBlock(block.id)}
                  onChange={(text) => updateBlock(block.id, text)}
                  onKeyDown={(event) => handleBlockKeyDown(event, block)}
                />
              ))}
            </div>
          </section>

          {conflict && (
          <section className="draft-conflict-panel" role="alert" aria-label="版本草稿外部修改冲突">
              <div className="draft-conflict-head">
                <WarningRegular />
                <div>
                  <p className="panel-step">保存已暂停 · 不自动覆盖</p>
                  <h3>Codex 或其他程序已修改同一份草稿</h3>
                  <p>软件内修改和仓库当前正文都被保留。请选择新的编辑基线；这里不会自动合并，也不会直接写入仓库。</p>
                </div>
                <span>{conflict.source === "automatic" ? "自动恢复时发现" : "正式保存时发现"}</span>
              </div>
              <div className="draft-conflict-columns">
                <section>
                  <header><strong>软件内未保存内容</strong><small>{formatBytes(new TextEncoder().encode(conflict.localBody).length)}</small></header>
                  <pre>{conflict.localBody}</pre>
                </section>
                <section>
                  <header><strong>仓库 / Codex 当前内容</strong><small>{formatBytes(conflict.repository.bytes)}</small></header>
                  <pre>{conflict.repository.body}</pre>
                </section>
              </div>
              <div className="draft-conflict-actions">
                <Button appearance="subtle" onClick={resolveConflictWithRepository}>改用仓库 / Codex 内容</Button>
                <Button appearance="primary" onClick={resolveConflictWithLocal}>保留软件内修改，稍后手动保存</Button>
              </div>
            </section>
          )}

          <section className="draft-recovery-panel" aria-label="草稿自动恢复">
            <div className="draft-recovery-heading">
              <div>
                <p className="panel-step">03 · 本机自动恢复</p>
                <h3>近期恢复点</h3>
                <p>停止输入 1.8 秒后自动保存到 Git 忽略区；不会改写正文、Manifest 或注册表。</p>
              </div>
              <div className="draft-recovery-status">
                <span className={recoveryState === "error" ? "danger" : "safe"}>
                  {recoveryState === "saving"
                    ? "正在自动备份…"
                    : recoveryState === "restoring"
                      ? "正在载入…"
                      : recoveryState === "loading"
                        ? "正在读取历史…"
                        : recoveryState === "error"
                          ? "自动恢复已暂停"
                          : "自动恢复已开启"}
                </span>
                {recoveries && <code>{recoveries.snapshots.length}/30</code>}
              </div>
            </div>
            {recoveryError && <p className="draft-recovery-error">{recoveryError}</p>}
            {recoveryNotice && <p className="draft-recovery-notice">{recoveryNotice}</p>}
            <div className="draft-recovery-list">
              <button type="button" className="draft-recovery-item repository" disabled={Boolean(conflict)} onClick={restoreRepositoryContent}>
                <span>
                  <strong>上次仓库保存</strong>
                  <small>{draft.stableReference}</small>
                </span>
                <em>{body === draft.body ? "当前内容" : "载入"}</em>
              </button>
              {restorableSnapshots.slice(0, 5).map((snapshot, index) => (
                <button
                  type="button"
                  className="draft-recovery-item"
                  key={snapshot.recoveryId}
                  disabled={recoveryState === "restoring" || Boolean(conflict)}
                  onClick={() => restoreRecovery(snapshot.recoveryId)}
                >
                  <span>
                    <strong>{index === 0 ? "最近自动恢复" : "近期自动恢复"}</strong>
                    <small>{formatRecoveryTime(snapshot.savedAt)} · {formatBytes(snapshot.bytes)}</small>
                  </span>
                  <em>载入</em>
                </button>
              ))}
              {!restorableSnapshots.length && recoveryState !== "loading" && (
                <div className="draft-recovery-empty">当前没有区别于仓库正文的恢复点；开始编辑后会自动建立。</div>
              )}
            </div>
          </section>

          <footer className="draft-save-bar">
            <div>
              <strong>{dirty ? "有未保存修改" : "正文与仓库一致"}</strong>
              <span>{draft.contentType === "skill"
                ? "保存任一 Skill 文件都会重置静态检查与中文语义复核，重新通过前禁止发布。"
                : language === "zh-CN"
                  ? "保存中文会立即使英文进入待同步状态。"
                  : "英文可保存，但语义复核前禁止发布。"}</span>
              <small>未保存修改会自动进入本机恢复区；只有右侧按钮会正式改写仓库草稿。</small>
            </div>
            <div className="draft-save-actions">
              <Button appearance="subtle" disabled={!dirty || saveState === "saving" || Boolean(conflict)} onClick={resetChanges}>放弃未保存修改</Button>
              <Button appearance="primary" disabled={!dirty || !roundTripSafe || saveState === "saving" || Boolean(conflict)} onClick={saveDraft}>
                {saveState === "saving" ? "正在原子保存…" : "保存草稿正文"}
              </Button>
            </div>
          </footer>
        </>
      ) : null}
    </section>
  );
}

type MarkdownBlockRowProps = {
  block: MarkdownBlock;
  index: number;
  active: boolean;
  textareaRef?: MutableRefObject<HTMLTextAreaElement | null>;
  onActivate: () => void;
  onChange: (text: string) => void;
  onKeyDown: (event: KeyboardEvent<HTMLTextAreaElement>) => void;
};

function MarkdownBlockRow({ block, index, active, textareaRef, onActivate, onChange, onKeyDown }: MarkdownBlockRowProps) {
  const marker = blockMarker(block, index);
  const empty = !block.prefix && !block.text;
  const className = "markdown-block kind-" + block.kind + (active ? " active" : "") + (empty ? " empty" : "");
  return (
    <div
      className={className}
      data-block-kind={block.kind}
      onMouseDown={(event) => {
        if ((event.target as HTMLElement).closest("textarea")) return;
        event.preventDefault();
        onActivate();
      }}
    >
      <span className="markdown-block-marker" aria-hidden="true">{marker}</span>
      {active ? (
        <textarea
          ref={textareaRef}
          data-block-id={block.id}
          aria-label={"文档块 " + (index + 1)}
          value={block.text}
          spellCheck
          onChange={(event) => onChange(event.target.value)}
          onKeyDown={onKeyDown}
        />
      ) : block.kind === "divider" ? (
        <div className="markdown-rendered-divider"><span>分隔线</span></div>
      ) : block.kind === "fence" ? (
        <code className="markdown-rendered-fence">{block.prefix}</code>
      ) : (
        <div className="markdown-rendered-block">
          {block.text ? renderInlineMarkdown(block.text) : <span className="empty-block-label">单击输入新段落</span>}
        </div>
      )}
    </div>
  );
}

function renderInlineMarkdown(text: string): ReactNode[] {
  const result: ReactNode[] = [];
  const pattern = /(\x60[^\x60\r\n]+\x60|\*\*[^*\r\n]+\*\*|__[^_\r\n]+__|(?<!\*)\*[^*\r\n]+\*(?!\*)|(?<!_)_[^_\r\n]+_(?!_))/g;
  let cursor = 0;
  let match: RegExpExecArray | null;
  while ((match = pattern.exec(text))) {
    if (match.index > cursor) result.push(text.slice(cursor, match.index));
    const token = match[0];
    if (token.charCodeAt(0) === 96) result.push(<code key={"code-" + match.index}>{token.slice(1, -1)}</code>);
    else if (token.startsWith("**") || token.startsWith("__")) result.push(<strong key={"strong-" + match.index}>{token.slice(2, -2)}</strong>);
    else result.push(<em key={"em-" + match.index}>{token.slice(1, -1)}</em>);
    cursor = match.index + token.length;
  }
  if (cursor < text.length) result.push(text.slice(cursor));
  return result;
}

function blockMarker(block: MarkdownBlock, index: number) {
  if (block.kind.startsWith("heading-")) return "H" + block.kind.slice(-1);
  if (block.kind === "unordered") return "•";
  if (block.kind === "ordered") return block.prefix.trim().replace(/[.)]$/, "") || index + 1;
  if (block.kind === "quote") return "❯";
  if (block.kind === "divider") return "—";
  if (block.kind === "fence") return "</>";
  return "¶";
}

function chooseInitialFamily(families: FamilyIndex[], requested: string | null) {
  return families.find((family) => family.promptId === requested) ?? families[0] ?? null;
}

function chooseVersion(family: FamilyIndex, requested: string | null): VersionIndex | null {
  const drafts = family.versions.filter((version) => ["prompt", "skill"].includes(version.contentType) && version.status === "draft");
  return drafts.find((version) => version.version === requested)
    ?? drafts.find((version) => version.version === family.latestDraft)
    ?? drafts[drafts.length - 1]
    ?? null;
}

function defaultDraftSelector(version: VersionIndex | null): DraftSelector {
  return version?.contentType === "skill" ? "skill" : "zh-CN";
}

function selectorMatchesVersion(selector: DraftSelector, version: VersionIndex) {
  return version.contentType === "skill"
    ? selector === "skill" || selector === "skill-review-zh-CN"
    : selector === "zh-CN" || selector === "en-US";
}

function formatLineEndings(counts: PromptDraftContent["lineEndings"]) {
  const parts = [
    counts.lf ? "LF " + counts.lf : "",
    counts.crlf ? "CRLF " + counts.crlf : "",
    counts.cr ? "CR " + counts.cr : "",
  ].filter(Boolean);
  return parts.length > 1 ? "混合换行 · " + parts.join(" / ") : (parts[0] ?? "无换行");
}

function formatBytes(bytes: number) {
  return bytes < 1024 ? bytes + " B" : (bytes / 1024).toFixed(1) + " KB";
}

function normalizeError(reason: unknown) {
  if (reason instanceof Error) return reason.message;
  if (typeof reason === "string") return reason;
  if (reason && typeof reason === "object" && "message" in reason && typeof reason.message === "string") return reason.message;
  return "草稿操作失败，仓库没有被覆盖。";
}

function errorCode(reason: unknown) {
  return reason && typeof reason === "object" && "code" in reason ? String(reason.code) : "";
}

const previewInvalidatedSkillGates = new Set<string>();

function previewDraft(promptId: string, version: string, language: DraftSelector, contentType: string): PromptDraftContent {
  const tick = String.fromCharCode(96);
  const lines = contentType === "skill" && language === "skill"
    ? [
      "---",
      "name: fashion-ecommerce-prompt-manager",
      "description: Manage a fashion e-commerce prompt workflow without installing or executing package scripts.",
      "---",
      "",
      "# Fashion E-commerce Skill " + version,
      "",
      "## Safety boundary",
      "",
      "The manager may display and edit this package, but must never install, invoke, or execute its scripts.",
      "",
      "## Input contract",
      "",
      "Use the registered reference images and preserve product authority.",
      "",
    ]
    : contentType === "skill"
      ? [
        "# Skill 中文语义审阅 " + version,
        "",
        "## 审阅职责",
        "",
        "本文件用于核对英文 SKILL.md 的规则、优先级、输入输出契约与安全边界，不是执行入口。",
        "",
        "## 当前结论",
        "",
        "待人工确认与英文母版语义等价。",
        "",
      ]
      : language === "zh-CN"
    ? [
      "# 女装电商元提示词 " + version,
      "",
      "## 角色与唯一任务",
      "",
      "你是面向高端女装电商摄影的多模态提示词规划器。",
      "",
      "━━━━━━━━━━━━━━━━━━",
      "",
      "## 输入契约",
      "",
      "1. **图1｜人物身份参考：** 只负责同一位成年女性的身份。",
      "2. **图2｜核心商品参考：** 是唯一商品权威。",
      "",
      "运行时使用 " + tick + "BATCH_VARIATION_CODE: V01" + tick + "。",
      "",
    ]
    : [
      "# Fashion E-commerce Meta Prompt " + version,
      "",
      "## Role and sole task",
      "",
      "You are a multimodal prompt planner for premium fashion photography.",
      "",
      "━━━━━━━━━━━━━━━━━━",
      "",
      "## Input contract",
      "",
      "1. **Image 1 — identity reference:** identity authority only.",
      "2. **Image 2 — hero product reference:** the sole product authority.",
      "",
      "Use " + tick + "BATCH_VARIATION_CODE: V01" + tick + " at runtime.",
      "",
    ];
  const body = lines.slice(0, 2).join("\r\n") + "\r\n" + lines.slice(2).join("\n");
  return {
    stableReference: promptId + "@" + version + "#" + language,
    promptId,
    version,
    contentType: contentType === "skill" ? "skill" : "prompt",
    language,
    body,
    contentSha256: "1".repeat(64),
    manifestSha256: "2".repeat(64),
    bytes: new TextEncoder().encode(body).length,
    utf8Bom: false,
    trailingNewline: true,
    lineEndings: countEndings(body),
    englishSynced: true,
    staticValidationState: contentType === "skill"
      ? previewInvalidatedSkillGates.has(promptId + "@" + version) ? "pending" : "passed"
      : null,
    semanticReviewState: contentType === "skill" ? "pending" : null,
    savedAt: null,
  };
}

function previewSavedDraft(current: PromptDraftContent, body: string): PromptDraftContent {
  if (current.contentType === "skill") {
    previewInvalidatedSkillGates.add(current.promptId + "@" + current.version);
  }
  return {
    ...current,
    body,
    contentSha256: "3".repeat(64),
    manifestSha256: "4".repeat(64),
    bytes: new TextEncoder().encode(body).length,
    trailingNewline: body.endsWith("\n") || body.endsWith("\r"),
    lineEndings: countEndings(body),
    englishSynced: false,
    staticValidationState: current.contentType === "skill" ? "pending" : current.staticValidationState,
    semanticReviewState: current.contentType === "skill" ? "pending" : current.semanticReviewState,
    savedAt: new Date().toISOString(),
  };
}

function previewExternalDraft(current: PromptDraftContent): PromptDraftContent {
  const suffix = current.language === "zh-CN"
    ? "\n## Codex 外部更新\n\n仓库中的这段内容用于验证冲突双栏，不会写入真实 Prompt。\n"
    : "\n## External Codex update\n\nThis browser-only content validates the conflict view.\n";
  const body = current.body + suffix;
  return {
    ...previewSavedDraft(current, body),
    contentSha256: "5".repeat(64),
    manifestSha256: "6".repeat(64),
  };
}

const previewRecoveryBodies = new Map<string, string>();

function previewRecoveryList(current: PromptDraftContent): PromptDraftRecoveryList {
  return {
    stableReference: current.stableReference,
    recoveryDirectory: recoveryDirectoryForDraft(current),
    snapshots: [],
  };
}

function previewSavedRecovery(
  current: PromptDraftContent,
  body: string,
  previous: PromptDraftRecoveryList | null,
): PromptDraftRecoveryList {
  const bodySha256 = previewBodySha256(body, current.utf8Bom);
  if (previous?.snapshots[0]?.bodySha256 === bodySha256) return previous;
  const recoveryId = "r" + String(Date.now());
  const savedAt = new Date().toISOString();
  previewRecoveryBodies.set(recoveryId, body);
  const snapshot: PromptDraftRecoverySummary = {
    recoveryId,
    savedAt,
    kind: "automatic",
    bytes: new TextEncoder().encode(body).length + (current.utf8Bom ? 3 : 0),
    bodySha256,
    sourceContentSha256: current.contentSha256,
    sourceManifestSha256: current.manifestSha256,
    matchesRepository: body === current.body,
  };
  return {
    stableReference: current.stableReference,
    recoveryDirectory: previous?.recoveryDirectory
      ?? recoveryDirectoryForDraft(current),
    snapshots: [snapshot, ...(previous?.snapshots ?? [])].slice(0, 30),
  };
}

function previewRecoveredContent(
  current: PromptDraftContent,
  recoveries: PromptDraftRecoveryList | null,
  recoveryId: string,
): PromptDraftRecoveryContent {
  const summary = recoveries?.snapshots.find((snapshot) => snapshot.recoveryId === recoveryId);
  const body = previewRecoveryBodies.get(recoveryId);
  if (!summary || body === undefined) throw new Error("浏览器预览中的恢复点不存在。");
  return {
    recoveryId,
    stableReference: current.stableReference,
    savedAt: summary.savedAt,
    kind: "automatic",
    body,
    bodySha256: summary.bodySha256,
    utf8Bom: current.utf8Bom,
    sourceContentSha256: summary.sourceContentSha256,
    sourceManifestSha256: summary.sourceManifestSha256,
  };
}

function previewBodySha256(body: string, utf8Bom: boolean) {
  let value = utf8Bom ? 2166136261 ^ 0xefbbbf : 2166136261;
  for (const byte of new TextEncoder().encode(body)) {
    value ^= byte;
    value = Math.imul(value, 16777619);
  }
  return Math.abs(value >>> 0).toString(16).padStart(8, "0").repeat(8);
}

function recoverySessionKey(draft: PromptDraftContent) {
  return [draft.promptId, draft.version, draft.language].join("-");
}

function recoveryDirectoryForDraft(draft: PromptDraftContent) {
  return ".fr-meta-prompt/yuancipu/recovery/prompt/"
    + draft.promptId + "/" + draft.version + "/" + draft.language;
}

function formatRecoveryTime(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.valueOf())) return value;
  return new Intl.DateTimeFormat("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  }).format(date);
}

function countEndings(body: string) {
  const crlf = (body.match(/\r\n/g) ?? []).length;
  const lf = (body.match(/(?<!\r)\n/g) ?? []).length;
  const cr = (body.match(/\r(?!\n)/g) ?? []).length;
  return { lf, crlf, cr };
}
