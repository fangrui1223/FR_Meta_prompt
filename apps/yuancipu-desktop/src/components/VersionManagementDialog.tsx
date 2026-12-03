import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Input, Spinner, Textarea } from "@fluentui/react-components";
import { DismissRegular, SaveRegular } from "@fluentui/react-icons";
import type { FamilyIndex, VersionIndex } from "../App";
import type { UsageGuide } from "./VersionUsageGuide";

type Summary = { reason: string; solvedIssues: string[]; remainingIssues: string[] };
export type ManagementSaveResult = {
  promptId: string;
  version: string;
  updatedAt: string;
  displayName: string;
  notes: string;
  satisfactionGrade: string | null;
  iterationSummary: Summary;
  usageGuide: UsageGuide | null;
  usageGuideSource: "contract" | "management" | null;
};

type Props = {
  family: FamilyIndex;
  version: VersionIndex;
  repositoryPath: string | null;
  isTauri: boolean;
  onSaved: (result: ManagementSaveResult) => void;
  onClose: () => void;
};

const grades = [null, "C", "B", "A", "S", "SS", "SSS"] as const;

export function VersionManagementDialog({ family, version, repositoryPath, isTauri, onSaved, onClose }: Props) {
  const [displayName, setDisplayName] = useState(version.displayName ?? "");
  const [notes, setNotes] = useState(version.notes ?? "");
  const [grade, setGrade] = useState<string | null>(version.satisfactionGrade ?? null);
  const [reason, setReason] = useState(version.iterationSummary?.reason ?? "");
  const [solved, setSolved] = useState((version.iterationSummary?.solvedIssues ?? []).join("\n"));
  const [remaining, setRemaining] = useState((version.iterationSummary?.remainingIssues ?? []).join("\n"));
  const [referenceOrder, setReferenceOrder] = useState(version.usageGuide?.reference_order ?? "");
  const [instructions, setInstructions] = useState(version.usageGuide?.instructions ?? "");
  const [automaticUsage, setAutomaticUsage] = useState(version.usageGuideSource !== "management");
  const [status, setStatus] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => { if (event.key === "Escape" && !saving) onClose(); };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose, saving]);

  const draft = {
    displayName: displayName.trim(),
    notes: notes.trim(),
    satisfactionGrade: grade,
    usageGuide: automaticUsage ? null : { reference_order: referenceOrder.trim(), instructions: instructions.trim() },
    iterationSummary: {
      reason: reason.trim(),
      solvedIssues: lines(solved),
      remainingIssues: lines(remaining),
    },
  };
  const changed = draft.displayName !== (version.displayName ?? "")
    || draft.notes !== (version.notes ?? "")
    || draft.satisfactionGrade !== (version.satisfactionGrade ?? null)
    || JSON.stringify(draft.usageGuide) !== JSON.stringify(version.usageGuideSource === "management" ? version.usageGuide ?? null : null)
    || JSON.stringify(draft.iterationSummary) !== JSON.stringify(version.iterationSummary ?? { reason: "", solvedIssues: [], remainingIssues: [] });

  async function save() {
    if (!repositoryPath && isTauri) return;
    if (draft.usageGuide && !draft.usageGuide.reference_order) { setStatus("请填写参考图顺序，或选择自动识别。"); return; }
    setSaving(true);
    setStatus(null);
    try {
      const result = isTauri && repositoryPath
        ? await invoke<ManagementSaveResult>("save_version_management_annotations", {
            repositoryPath,
            promptId: family.promptId,
            version: version.version,
            expectedUpdatedAt: family.managementUpdatedAt ?? null,
            draft,
          })
        : { promptId: family.promptId, version: version.version, updatedAt: new Date().toISOString(), ...draft, usageGuideSource: draft.usageGuide ? "management" as const : null };
      onSaved(result);
      onClose();
    } catch (error) {
      setStatus(normalizeError(error));
    } finally {
      setSaving(false);
    }
  }

  return <div className="management-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget && !saving) onClose(); }}>
    <section className="management-dialog" role="dialog" aria-modal="true" aria-label={`编辑 ${version.version} 管理信息`}>
      <header><div><p>{family.promptId} · {version.contentType === "skill" ? "Skill" : "Prompt"}</p><h2>编辑 {version.version} 管理信息</h2><span>仅修改独立管理注释，不改写版本正文、Manifest 或注册表。</span></div><Button appearance="subtle" icon={<DismissRegular />} aria-label="关闭管理信息编辑" disabled={saving} onClick={onClose} /></header>
      <div className="management-body">
        <section className="management-basics">
          <label><span>版本名称</span><Input value={displayName} maxLength={160} placeholder="例如：固定灯光与场景强化" onChange={(_, data) => setDisplayName(data.value)} /><small>{displayName.length}/160</small></label>
          <label><span>版本备注</span><Textarea value={notes} maxLength={10000} resize="vertical" placeholder="自由记录使用感受、适用范围或注意事项" onChange={(_, data) => setNotes(data.value)} /><small>{notes.length}/10000</small></label>
          <fieldset><legend>满意度</legend><div className="management-grades">{grades.map((value) => <Button key={value ?? "none"} appearance={grade === value ? "primary" : "subtle"} aria-pressed={grade === value} onClick={() => setGrade(value)}>{value ?? "未评级"}</Button>)}</div></fieldset>
          <section className="management-usage-fields">
            <h3>参考图顺序与使用方式</h3>
            <p>按本版实际用法自由填写，支持可选图、可变数量和分阶段操作。后续版本能识别时自动显示，不明确时提示补充。</p>
            <div className="usage-mode"><span>{automaticUsage ? "自动识别" : "手动说明"}</span><Button size="small" appearance="subtle" disabled={automaticUsage} onClick={() => { setAutomaticUsage(true); setReferenceOrder(""); setInstructions(""); }}>恢复自动识别</Button></div>
            <label><span>参考图顺序</span><Textarea value={referenceOrder} maxLength={4000} resize="vertical" placeholder={automaticUsage ? "自动识别结果；可直接填写以自定义" : "例如：图1＝人物，图2＝产品，图3及以后（可选）＝细节"} onChange={(_, data) => { setReferenceOrder(data.value); setAutomaticUsage(false); }} /></label>
            <label><span>怎么使用</span><Textarea value={instructions} maxLength={10000} resize="vertical" placeholder="例如：先生成样板并确认，扩展时把确认图放在最后。" onChange={(_, data) => { setInstructions(data.value); setAutomaticUsage(false); }} /></label>
          </section>
        </section>
        <section className="management-summary-fields">
          <div><h3>版本迭代总结</h3><p>Codex 创建版本时会根据对话、评估证据和实际改动自动填写；这里的内容由你最终决定并可随时修改。每行一条问题，发布前“原因”和“已解决问题”必须填写。</p></div>
          <label><span>迭代原因</span><Textarea value={reason} maxLength={10000} resize="vertical" placeholder="为什么创建这一版？" onChange={(_, data) => setReason(data.value)} /></label>
          <div className="management-issue-columns">
            <label><span>解决了哪些问题</span><Textarea value={solved} resize="vertical" placeholder={'每行一条，例如：\n固定九张图的灯光方向'} onChange={(_, data) => setSolved(data.value)} /></label>
            <label><span>仍有哪些问题</span><Textarea value={remaining} resize="vertical" placeholder={'每行一条；没有可留空'} onChange={(_, data) => setRemaining(data.value)} /></label>
          </div>
        </section>
      </div>
      <footer><div>{status ? <span className="management-error" role="alert">{status}</span> : <span>{version.status === "released" ? "正式版正文保持只读；名称、备注和满意度仍可维护。" : "保存后版本树和速览会自动刷新。"}</span>}</div><Button appearance="primary" icon={saving ? <Spinner size="tiny" /> : <SaveRegular />} aria-label={saving ? "正在校验并保存管理信息" : "保存管理信息"} disabled={saving || !changed} onClick={save}>{saving ? "正在校验并保存…" : "保存管理信息"}</Button></footer>
    </section>
  </div>;
}

function lines(value: string) {
  return value.split(/\r?\n/).map((item) => item.trim()).filter(Boolean);
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "保存失败，请查看仓库诊断。";
}
