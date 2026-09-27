import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Input, Spinner, Textarea } from "@fluentui/react-components";
import { DismissRegular, SaveRegular } from "@fluentui/react-icons";
import type { FamilyIndex } from "../App";

export type FamilyManagementSaveResult = {
  promptId: string;
  updatedAt: string;
  displayName: string;
  notes: string;
};

type Props = {
  family: FamilyIndex;
  repositoryPath: string | null;
  isTauri: boolean;
  onSaved: (result: FamilyManagementSaveResult) => void;
  onClose: () => void;
};

export function FamilyManagementDialog({ family, repositoryPath, isTauri, onSaved, onClose }: Props) {
  const initialDisplayName = family.displayName || family.titleZhCn;
  const [displayName, setDisplayName] = useState(initialDisplayName);
  const [notes, setNotes] = useState(family.notes ?? "");
  const [status, setStatus] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => { if (event.key === "Escape" && !saving) onClose(); };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose, saving]);

  const draft = { displayName: displayName.trim(), notes: notes.trim() };
  const changed = draft.displayName !== initialDisplayName || draft.notes !== (family.notes ?? "");

  async function save() {
    if (!draft.displayName) {
      setStatus("家族显示名称不能为空；如要恢复，请使用“恢复正式名称”。");
      return;
    }
    if (!repositoryPath && isTauri) return;
    setSaving(true);
    setStatus(null);
    try {
      const result = isTauri && repositoryPath
        ? await invoke<FamilyManagementSaveResult>("save_family_management_annotations", {
            repositoryPath,
            promptId: family.promptId,
            expectedUpdatedAt: family.managementUpdatedAt ?? null,
            draft,
          })
        : { promptId: family.promptId, updatedAt: new Date().toISOString(), ...draft };
      onSaved(result);
      onClose();
    } catch (error) {
      setStatus(normalizeError(error));
    } finally {
      setSaving(false);
    }
  }

  return <div className="management-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget && !saving) onClose(); }}>
    <section className="management-dialog family-management-dialog" role="dialog" aria-modal="true" aria-label={`编辑 ${family.promptId} 家族信息`}>
      <header><div><p>{family.promptId}</p><h2>编辑家族信息</h2><span>只修改元词谱中的显示名称与备注；稳定 ID、注册表正式标题和版本内容保持不变。</span></div><Button appearance="subtle" icon={<DismissRegular />} aria-label="关闭家族信息编辑" disabled={saving} onClick={onClose} /></header>
      <div className="family-management-body">
        <label>
          <span>家族显示名称</span>
          <Input value={displayName} maxLength={160} placeholder={family.titleZhCn} onChange={(_, data) => setDisplayName(data.value)} />
          <small>{displayName.length}/160</small>
        </label>
        <div className="family-name-source"><span>正式名称：{family.titleZhCn}</span><Button size="small" appearance="subtle" disabled={saving || displayName === family.titleZhCn} onClick={() => setDisplayName(family.titleZhCn)}>恢复正式名称</Button></div>
        <label>
          <span>家族备注</span>
          <Textarea value={notes} maxLength={10000} resize="vertical" placeholder="记录这个家族的用途、适用范围或管理说明" onChange={(_, data) => setNotes(data.value)} />
          <small>{notes.length}/10000</small>
        </label>
        <p className="family-management-safety">显示名称会同步用于家族卡片、版本树、收件、对比和草稿选择器；精确引用仍使用 {family.promptId}。</p>
      </div>
      <footer><div>{status ? <span className="management-error" role="alert">{status}</span> : <span>保存后自动刷新当前界面；不会修改任何 Prompt、Skill、Run、Case 或图片。</span>}</div><Button appearance="primary" icon={saving ? <Spinner size="tiny" /> : <SaveRegular />} aria-label={saving ? "正在保存家族信息" : "保存家族信息"} disabled={saving || !changed || !draft.displayName} onClick={save}>{saving ? "正在校验并保存…" : "保存家族信息"}</Button></footer>
    </section>
  </div>;
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "保存失败，请查看仓库诊断。";
}
