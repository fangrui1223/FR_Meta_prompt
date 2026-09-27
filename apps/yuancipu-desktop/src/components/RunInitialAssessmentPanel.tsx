import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Spinner } from "@fluentui/react-components";
import { NoteRegular, SaveRegular, WarningRegular } from "@fluentui/react-icons";

export type RunInitialAssessment = {
  runId: string;
  status: string;
  notes: string;
  createdAt: string | null;
  updatedAt: string | null;
  sourceFingerprint: string;
};

type Props = {
  runId: string;
  value: RunInitialAssessment;
  repositoryPath: string | null;
  isTauri: boolean;
  onSaved: (value: RunInitialAssessment) => void;
};

export function RunInitialAssessmentPanel({ runId, value, repositoryPath, isTauri, onSaved }: Props) {
  const [notes, setNotes] = useState(value.notes);
  const [state, setState] = useState<"idle" | "saving" | "saved" | "error">("idle");
  const [message, setMessage] = useState("只记录你的整组总体判断；不会填写数字分、最终结论或 AI 评分。");
  const [conflict, setConflict] = useState<RunInitialAssessment | null>(null);
  const received = useRef({ runId, fingerprint: value.sourceFingerprint });

  useEffect(() => {
    if (received.current.runId === runId && received.current.fingerprint === value.sourceFingerprint) return;
    received.current = { runId, fingerprint: value.sourceFingerprint };
    setNotes(value.notes);
    setState("idle");
    setConflict(null);
    setMessage("只记录你的整组总体判断；不会填写数字分、最终结论或 AI 评分。");
  }, [runId, value.sourceFingerprint, value.notes]);

  async function save(expectedFingerprint = value.sourceFingerprint) {
    if (!repositoryPath && isTauri) return;
    setState("saving");
    setConflict(null);
    setMessage("正在执行并发检查、原子保存和仓库校验…");
    try {
      const next = isTauri && repositoryPath
        ? await invoke<RunInitialAssessment>("save_run_initial_assessment", {
            repositoryPath,
            runId,
            expectedSourceFingerprint: expectedFingerprint,
            notes,
          })
        : previewSave(runId, notes);
      setNotes(next.notes);
      received.current = { runId, fingerprint: next.sourceFingerprint };
      onSaved(next);
      setState("saved");
      setMessage(next.notes ? "整组初评草稿已保存；最终人工评分仍为空。" : "整组初评已清空；最终人工评分未改变。");
    } catch (reason) {
      if (errorCode(reason) === "run_initial_assessment_conflict" && isTauri && repositoryPath) {
        try {
          const latest = await invoke<RunInitialAssessment>("read_run_initial_assessment", { repositoryPath, runId });
          setConflict(latest);
          setState("error");
          setMessage("仓库内容已被外部修改，保存已暂停。请在下方明确选择保留哪一份。");
          return;
        } catch { /* Fall through to the original actionable error. */ }
      }
      setState("error");
      setMessage(normalizeError(reason));
    }
  }

  const changed = notes !== value.notes;
  const tooLong = notes.length > 10_000;
  return (
    <section className="run-initial-assessment" aria-label="整组人工初评">
      <header>
        <div className="assessment-title"><NoteRegular /><div><h3>整组人工初评</h3><p>Run {runId} · 自由文字草稿</p></div></div>
        <span className={value.notes ? "draft" : "empty"}>{value.notes ? "已保存草稿" : "尚未填写"}</span>
      </header>
      <div className="assessment-editor">
        <label>
          <span>总体判断</span>
          <small className={tooLong ? "error" : ""}>{notes.length}/10000</small>
          <textarea
            aria-label="整组初评总体判断"
            value={notes}
            placeholder="例如：整体商品还原较稳定，但人物身份在侧面机位有漂移；下一轮优先收紧身份锚点与灯光一致性。"
            onChange={(event) => { setNotes(event.target.value); setState("idle"); setMessage("本地内容尚未保存。"); }}
          />
        </label>
        <div className="assessment-actions">
          <span className={state === "error" ? "error" : state === "saved" ? "saved" : ""}>{state === "saving" && <Spinner size="tiny" />} {message}</span>
          <Button appearance="subtle" disabled={!notes || state === "saving"} onClick={() => setNotes("")}>清空</Button>
          <Button appearance="primary" icon={<SaveRegular />} disabled={!changed || tooLong || state === "saving"} onClick={() => save()}>
            {state === "saving" ? "保存中" : "保存初评草稿"}
          </Button>
        </div>
      </div>
      {conflict && <div className="assessment-conflict" role="alert">
        <div className="conflict-head"><WarningRegular /><div><b>发现两份内容</b><span>本地输入仍被保留，没有自动覆盖仓库。</span></div></div>
        <div className="conflict-columns">
          <section><b>你的本地内容</b><p>{notes || "（空白）"}</p></section>
          <section><b>仓库当前内容</b><p>{conflict.notes || "（空白）"}</p></section>
        </div>
        <div className="conflict-actions">
          <Button appearance="subtle" onClick={() => { setNotes(conflict.notes); received.current = { runId, fingerprint: conflict.sourceFingerprint }; onSaved(conflict); setConflict(null); setState("idle"); setMessage("已改用仓库内容。"); }}>改用仓库内容</Button>
          <Button appearance="primary" onClick={() => save(conflict.sourceFingerprint)}>确认保留本地并重新保存</Button>
        </div>
      </div>}
    </section>
  );
}

function previewSave(runId: string, notes: string): RunInitialAssessment {
  const now = new Date().toISOString();
  return {
    runId,
    status: notes.trim() ? "draft" : "not_started",
    notes: notes.trim(),
    createdAt: notes.trim() ? now : null,
    updatedAt: now,
    sourceFingerprint: Array.from({ length: 64 }, (_, index) => ((index + notes.length) % 16).toString(16)).join(""),
  };
}

function errorCode(error: unknown) {
  return error && typeof error === "object" && "code" in error ? String(error.code) : "";
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "整组初评保存失败，请查看诊断后重试。";
}
