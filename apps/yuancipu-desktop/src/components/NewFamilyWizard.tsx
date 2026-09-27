import { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Checkbox, MessageBar, MessageBarBody, MessageBarTitle } from "@fluentui/react-components";
import { ChatMultipleRegular, ClipboardPasteRegular, DismissRegular, LockClosedRegular } from "@fluentui/react-icons";
import type { FamilyWorkspaceSummary } from "../App";

type Props = {
  repositoryPath: string | null;
  isTauri: boolean;
  existingPromptIds: string[];
  onCreated: (workspace: FamilyWorkspaceSummary) => void;
  onClose: () => void;
};

type Mode = "codex" | "paste";

export function NewFamilyWizard({ repositoryPath, isTauri, existingPromptIds, onCreated, onClose }: Props) {
  const [mode, setMode] = useState<Mode>("codex");
  const [displayName, setDisplayName] = useState("");
  const [promptId, setPromptId] = useState("");
  const [tags, setTags] = useState("");
  const [responsibilities, setResponsibilities] = useState("人物身份, 核心商品, 造型, 摄影风格");
  const [chineseBody, setChineseBody] = useState("");
  const [englishBody, setEnglishBody] = useState("");
  const [confirmed, setConfirmed] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const normalizedId = promptId.trim().toUpperCase();
  const validation = useMemo(() => validate(normalizedId, displayName, mode, chineseBody, englishBody, existingPromptIds), [chineseBody, displayName, englishBody, existingPromptIds, mode, normalizedId]);

  async function create() {
    if (validation || !confirmed || submitting) return;
    setSubmitting(true);
    setError(null);
    const request = {
      promptId: normalizedId,
      displayName: displayName.trim(),
      creationMode: mode,
      chineseBody: chineseBody || null,
      englishBody: englishBody || null,
      tags: splitLabels(tags),
      responsibilityTemplates: splitLabels(responsibilities),
    };
    try {
      const result = isTauri && repositoryPath
        ? await invoke<FamilyWorkspaceSummary>("create_family_workspace", { repositoryPath, request })
        : previewResult(request);
      onCreated(result);
    } catch (reason) {
      setError(normalizeError(reason));
      setSubmitting(false);
    }
  }

  return <div className="new-family-backdrop" onMouseDown={(event) => { if (event.target === event.currentTarget && !submitting) onClose(); }}>
    <section className="new-family-dialog" role="dialog" aria-modal="true" aria-label="创建新 Prompt 家族工作台">
      <header><div><span>P7 · 未登记工作台</span><h2>创建新 Prompt 家族</h2><p>先建立可编辑半成品；本步骤不登记、不发布，也不执行 Git。</p></div><Button appearance="subtle" icon={<DismissRegular />} aria-label="关闭新家族向导" disabled={submitting} onClick={onClose} /></header>

      <div className="new-family-mode" role="group" aria-label="首版来源">
        <button type="button" className={mode === "codex" ? "active" : ""} aria-pressed={mode === "codex"} onClick={() => { setMode("codex"); setConfirmed(false); }}>
          <ChatMultipleRegular /><span><strong>与 Codex 对话创建</strong><small>先建空白工作台和任务，再由你与 Codex 澄清并补齐双语首版。</small></span>
        </button>
        <button type="button" className={mode === "paste" ? "active" : ""} aria-pressed={mode === "paste"} onClick={() => { setMode("paste"); setConfirmed(false); }}>
          <ClipboardPasteRegular /><span><strong>粘贴已有正文</strong><small>至少粘贴中文母版或英文草稿；中文单版会标记英文待同步。</small></span>
        </button>
      </div>

      <div className="new-family-fields">
        <label><span>家族中文名称 *</span><input value={displayName} maxLength={160} placeholder="例如：连衣裙电商元提示词" onChange={(event) => { setDisplayName(event.target.value); setConfirmed(false); }} /></label>
        <label><span>拟用 Prompt ID *</span><input value={promptId} maxLength={100} placeholder="MP-ECOM-DRESSES-001" spellCheck={false} onChange={(event) => { setPromptId(event.target.value.toUpperCase()); setConfirmed(false); }} /><small>大写字母、数字和连字符，以三位数字结尾；正式登记前仍不是稳定引用。</small></label>
        <label><span>标签</span><input value={tags} placeholder="连衣裙, 电商, 多机位" onChange={(event) => setTags(event.target.value)} /><small>逗号分隔，最多 12 项。</small></label>
        <label><span>首版职责模板</span><input value={responsibilities} onChange={(event) => setResponsibilities(event.target.value)} /><small>只是工作台初始规划，后续可增删，不强制固定四种职责。</small></label>
      </div>

      {mode === "paste" && <section className="new-family-paste" aria-label="粘贴首版正文">
        <label><span>中文母版</span><textarea value={chineseBody} placeholder="可只粘贴中文；保存后英文状态为待同步。" onChange={(event) => { setChineseBody(event.target.value); setConfirmed(false); }} /></label>
        <label><span>英文同步草稿（可选）</span><textarea value={englishBody} placeholder="若已存在可同时粘贴；仍需语义复核。" onChange={(event) => { setEnglishBody(event.target.value); setConfirmed(false); }} /></label>
      </section>}

      <section className="new-family-preview" aria-label="创建结果预览">
        <LockClosedRegular /><div><strong>{normalizedId ? "FAMILY-WORKSPACE-" + normalizedId : "等待填写拟用 ID"}</strong><p>{mode === "codex" ? "创建空白中英文草稿与 Codex 任务" : chineseBody.trim() && !englishBody.trim() ? "中文母版已有内容；英文待同步" : "保存粘贴正文并等待双语复核"}</p><small>registry.json 不改变 · stable_reference_available = false</small></div>
      </section>

      {error && <MessageBar intent="error"><MessageBarBody><MessageBarTitle>没有创建工作台</MessageBarTitle>{error}</MessageBarBody></MessageBar>}
      {validation && (displayName || promptId || mode === "paste" && (chineseBody || englishBody)) && <p className="new-family-validation">{validation}</p>}
      <Checkbox checked={confirmed} disabled={Boolean(validation)} onChange={(_, data) => setConfirmed(data.checked === true)} label={"我确认名称与拟用 ID；当前只创建未登记工作台，不获得正式版本引用。"} />

      <footer><Button appearance="subtle" disabled={submitting} onClick={onClose}>取消</Button><Button appearance="primary" disabled={Boolean(validation) || !confirmed || submitting} onClick={() => void create()}>{submitting ? "正在创建…" : mode === "codex" ? "创建工作台与 Codex 任务" : "保存为未登记工作台"}</Button></footer>
    </section>
  </div>;
}

function validate(id: string, name: string, mode: Mode, zh: string, en: string, existing: string[]) {
  if (!name.trim()) return "请填写家族中文名称。";
  if (!/^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$/.test(id)) return "拟用 Prompt ID 格式不正确。";
  if (existing.includes(id)) return "该 Prompt ID 已被正式家族或本机工作台使用。";
  if (mode === "paste" && !zh.trim() && !en.trim()) return "粘贴入口至少需要一份中文或英文正文。";
  if (new TextEncoder().encode(zh).length > 10 * 1024 * 1024 || new TextEncoder().encode(en).length > 10 * 1024 * 1024) return "单份正文不能超过 10 MB。";
  return null;
}

function splitLabels(value: string) {
  return value.split(/[,，]/).map((item) => item.trim()).filter(Boolean).slice(0, 12);
}

function previewResult(request: { promptId: string; displayName: string; creationMode: Mode; chineseBody: string | null; englishBody: string | null }): FamilyWorkspaceSummary {
  const zh = request.chineseBody?.trim() ? "draft" : "missing";
  const en = request.englishBody?.trim() ? "pending_semantic_review" : "pending_sync";
  const blockers = [zh === "missing" ? "中文母版缺失" : "", en === "pending_sync" ? "英文同步版待创建" : "英文同步版待语义复核", "尚未登记为正式家族"].filter(Boolean);
  const now = new Date().toISOString();
  return { workspaceId: "FAMILY-WORKSPACE-" + request.promptId, promptId: request.promptId, displayName: request.displayName, initialVersion: "1.0.0", contentType: "prompt", createdAt: now, updatedAt: now, chineseState: zh, englishState: en, publishBlockers: blockers, stableReferenceAvailable: false };
}

function normalizeError(reason: unknown) {
  if (reason instanceof Error) return reason.message;
  if (typeof reason === "string") return reason;
  if (reason && typeof reason === "object" && "message" in reason && typeof reason.message === "string") return reason.message;
  return "新家族工作台创建失败。";
}
