import { UnifiedSelect } from "./UnifiedSelect";
import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, MessageBar, MessageBarBody, MessageBarTitle, Spinner } from "@fluentui/react-components";
import { ArrowUpRegular, BranchForkRegular, LockClosedRegular } from "@fluentui/react-icons";
import type { FamilyWorkspaceSummary } from "../App";
import { parseMarkdownDocument, serializeMarkdownDocument, type MarkdownBlock } from "./markdownDocumentModel";

type WorkspaceContent = FamilyWorkspaceSummary & {
  language: "zh-CN" | "en-US";
  body: string;
  contentSha256: string;
  workspaceSha256: string;
  bytes: number;
};

type Props = {
  workspace: FamilyWorkspaceSummary;
  repositoryPath: string | null;
  isTauri: boolean;
  onSaved: (workspace: FamilyWorkspaceSummary) => void;
};

export function FamilyWorkspaceTree({ workspace, repositoryPath, isTauri, onSaved }: Props) {
  const [language, setLanguage] = useState<"zh-CN" | "en-US">("zh-CN");
  const [content, setContent] = useState<WorkspaceContent | null>(null);
  const [blocks, setBlocks] = useState<MarkdownBlock[]>([]);
  const [activeBlockId, setActiveBlockId] = useState<string | null>(null);
  const [state, setState] = useState<"loading" | "ready" | "saving" | "error">("loading");
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const body = useMemo(() => serializeMarkdownDocument(blocks), [blocks]);
  const dirty = Boolean(content && content.body !== body);

  useEffect(() => {
    let active = true;
    setState("loading");
    setError(null);
    setNotice(null);
    setActiveBlockId(null);
    const load = isTauri && repositoryPath
      ? invoke<WorkspaceContent>("read_family_workspace_draft", { repositoryPath, promptId: workspace.promptId, language })
      : Promise.resolve(previewContent(workspace, language));
    load.then((result) => {
      if (!active) return;
      const parsed = parseMarkdownDocument(result.body);
      if (serializeMarkdownDocument(parsed) !== result.body) throw new Error("Markdown 无损往返失败，已停止编辑。");
      setContent(result);
      setBlocks(parsed.length ? parsed : parseMarkdownDocument(""));
      setState("ready");
    }).catch((reason: unknown) => {
      if (!active) return;
      setState("error");
      setError(normalizeError(reason));
    });
    return () => { active = false; };
  }, [isTauri, language, repositoryPath, workspace]);

  async function save() {
    if (!content || !dirty) return;
    setState("saving");
    setError(null);
    try {
      const saved = isTauri && repositoryPath
        ? await invoke<WorkspaceContent>("save_family_workspace_draft", {
          repositoryPath,
          promptId: workspace.promptId,
          language,
          body,
          expectedContentSha256: content.contentSha256,
          expectedWorkspaceSha256: content.workspaceSha256,
        })
        : previewSaved(content, body);
      setContent(saved);
      setBlocks(parseMarkdownDocument(saved.body));
      onSaved(saved);
      setNotice("已保存到本机未登记工作台；registry.json 未改变。");
      setState("ready");
    } catch (reason) {
      setState("error");
      setError(normalizeError(reason));
    }
  }

  function updateBlock(id: string, text: string) {
    setBlocks((current) => current.map((block) => block.id === id ? { ...block, text } : block));
  }

  return (
    <div className="tree-browser-layout workspace-draft-layout">
      <section className="tree-workspace workspace-tree" aria-label={workspace.displayName + " 未登记工作区树"}>
        <div className="tree-toolbar">
          <div className="workspace-tree-identity"><span>未登记家族工作台</span><strong>{workspace.displayName}</strong><small>{workspace.promptId}</small></div>
          <div className="workspace-tree-safety"><LockClosedRegular /> 不进入正式索引</div>
        </div>
        <div className="tree-context">
          <span><BranchForkRegular /> 1 个本机草稿节点</span>
          <span className="growth-direction"><ArrowUpRegular /> 拟议演进方向</span>
        </div>
        <div className="workspace-tree-canvas">
          <svg viewBox="0 0 640 520" aria-hidden="true"><path d="M320 450 C320 370 320 300 320 220" /></svg>
          <div className="workspace-tree-origin"><span>尚未登记</span><small>没有正式版本根节点</small></div>
          <button className="workspace-version-node" aria-label={"内容不完整的未登记草稿 " + workspace.workspaceId}>
            <span className="version-node-head"><strong>拟用 {workspace.initialVersion}</strong><i className="draft" /></span>
            <span className="version-node-kind">{workspace.displayName}</span>
            <span className="version-node-meta">Prompt · 本机工作台</span>
            <span className="version-node-flags"><em className="warning">内容不完整</em><em>未登记</em></span>
          </button>
          <div className="workspace-node-id"><span>本机草稿 ID</span><code>{workspace.workspaceId}</code><small>没有 `&lt;prompt_id&gt;@&lt;version&gt;#&lt;language&gt;` 稳定引用</small></div>
        </div>
        <div className="tree-legend"><span><i className="workspace-dashed" /> 虚线＝未登记工作台</span><span>不能参与 Run、Comparison、推荐或发布</span></div>
      </section>

      <aside className="workspace-draft-editor" aria-label="未登记工作台草稿编辑器">
        <header>
          <div><span>内容不完整</span><h2>{workspace.displayName}</h2><p>可浏览和编辑，但不是正式版本。</p></div>
          <label><span>语言</span><UnifiedSelect value={language} disabled={dirty || state === "saving"} onChange={(event) => setLanguage(event.target.value as "zh-CN" | "en-US")}><option value="zh-CN">中文母版</option><option value="en-US">英文同步版</option></UnifiedSelect></label>
        </header>
        <div className="workspace-blockers" aria-label="发布阻断">
          {workspace.publishBlockers.map((blocker) => <span key={blocker}>{blocker}</span>)}
        </div>
        {error && <MessageBar intent="error"><MessageBarBody><MessageBarTitle>{String(error).includes("冲突") ? "保存已暂停" : "未写入工作台"}</MessageBarTitle>{error}</MessageBarBody></MessageBar>}
        {notice && <MessageBar intent="success"><MessageBarBody><MessageBarTitle>工作台已更新</MessageBarTitle>{notice}</MessageBarBody></MessageBar>}
        {state === "loading" ? <div className="workspace-editor-loading"><Spinner label="正在读取未登记草稿" /></div> : content ? (
          <>
            <div className="workspace-document-meta"><span>{language === "zh-CN" ? "Prompt 中文母版" : "Prompt 英文同步草稿"}</span><span>{formatBytes(content.bytes)}</span></div>
            <div className="workspace-markdown-document" role="document" aria-label={workspace.workspaceId + " " + language}>
              {blocks.map((block, index) => {
                const active = activeBlockId === block.id;
                return <div key={block.id} className={"workspace-markdown-block kind-" + block.kind + (active ? " active" : "")} onClick={() => setActiveBlockId(block.id)}>
                  <span>{blockMarker(block, index)}</span>
                  {active ? <textarea autoFocus value={block.text} aria-label={"工作台文档块 " + (index + 1)} onChange={(event) => updateBlock(block.id, event.target.value)} /> : <div>{block.text || "单击输入内容"}</div>}
                </div>;
              })}
            </div>
            <footer>
              <div><strong>{dirty ? "有未保存修改" : "已保存"}</strong><span>只写 Git 忽略的本机工作台，不会生成稳定引用。</span></div>
              <div><Button appearance="subtle" disabled={!dirty || state === "saving"} onClick={() => { setBlocks(parseMarkdownDocument(content.body)); setNotice(null); }}>放弃修改</Button><Button appearance="primary" disabled={!dirty || state === "saving"} onClick={() => void save()}>{state === "saving" ? "正在保存…" : "保存工作台草稿"}</Button></div>
            </footer>
          </>
        ) : null}
      </aside>
    </div>
  );
}

function previewContent(workspace: FamilyWorkspaceSummary, language: "zh-CN" | "en-US"): WorkspaceContent {
  const body = language === "zh-CN" && workspace.chineseState !== "missing"
    ? "# 连衣裙电商元提示词\n\n## 用途\n\n为后续双语首版整理输入契约与验收标准。\n"
    : language === "en-US" && workspace.englishState !== "pending_sync"
      ? "# Fashion E-commerce Meta Prompt\n\nDraft pending semantic review.\n"
      : "";
  return { ...workspace, language, body, contentSha256: "1".repeat(64), workspaceSha256: "2".repeat(64), bytes: new TextEncoder().encode(body).length };
}

function previewSaved(content: WorkspaceContent, body: string): WorkspaceContent {
  const chineseState = content.language === "zh-CN" ? (body.trim() ? "draft" : "missing") : content.chineseState;
  const englishState = content.language === "en-US" ? (body.trim() ? "pending_semantic_review" : "pending_sync") : content.englishState;
  const publishBlockers = [chineseState === "missing" ? "中文母版缺失" : "", englishState === "pending_sync" ? "英文同步版待创建" : "英文同步版待语义复核", "尚未登记为正式家族"].filter(Boolean);
  return { ...content, body, bytes: new TextEncoder().encode(body).length, contentSha256: "3".repeat(64), workspaceSha256: "4".repeat(64), chineseState, englishState, publishBlockers, updatedAt: new Date().toISOString() };
}

function blockMarker(block: MarkdownBlock, index: number) {
  if (block.kind.startsWith("heading-")) return "H" + block.kind.slice(-1);
  if (block.kind === "unordered") return "•";
  if (block.kind === "ordered") return String(index + 1);
  if (block.kind === "quote") return "❯";
  if (block.kind === "divider") return "—";
  if (block.kind === "fence") return "</>";
  return "¶";
}

function normalizeError(reason: unknown) {
  if (reason instanceof Error) return reason.message;
  if (typeof reason === "string") return reason;
  if (reason && typeof reason === "object" && "message" in reason && typeof reason.message === "string") return reason.message;
  return "未登记工作台操作失败。";
}

function formatBytes(bytes: number) {
  return bytes < 1024 ? bytes + " B" : (bytes / 1024).toFixed(1) + " KB";
}
