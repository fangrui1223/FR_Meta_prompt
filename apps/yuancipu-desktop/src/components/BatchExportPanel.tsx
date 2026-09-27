import { UnifiedSelect } from "./UnifiedSelect";
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { Button, Spinner } from "@fluentui/react-components";
import "./BatchExportPanel.css";

type Props = { repositoryPath: string | null; promptId: string; version: string; isTauri: boolean };
type FitCard = { fitReference: string; title: string; kind: string; notes: string };
type Catalog = { cards: FitCard[]; variationCodes: string[]; defaultVariationCode: string; awaitingReference: boolean };
type Batch = { batchId: string; promptReference: string; fitReference: string; variationCode: string; path: string; recordPath: string; sha256: string; text: string; fitKind: string };

export function BatchExportPanel({ repositoryPath, promptId, version, isTauri }: Props) {
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  const [fitReference, setFitReference] = useState("");
  const [variationCode, setVariationCode] = useState("V01");
  const [language, setLanguage] = useState("en-US");
  const [batch, setBatch] = useState<Batch | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [copied, setCopied] = useState(false);
  const generation = useRef(0);
  useEffect(() => {
    const current = ++generation.current;
    setCatalog(null); setBatch(null); setFitReference(""); setError(""); setBusy(false);
    if (!isTauri || !repositoryPath) return;
    void invoke<Catalog>("list_batch_fit_cards", { repositoryPath, promptId, version })
      .then((value) => { if (current === generation.current) { setCatalog(value); setVariationCode(value.defaultVariationCode); } })
      .catch((reason: unknown) => { if (current === generation.current) setError(message(reason)); });
    return () => { generation.current++; };
  }, [repositoryPath, promptId, version, isTauri]);

  const selected = catalog?.cards.find((card) => card.fitReference === fitReference);
  function clearResult() { setBatch(null); setCopied(false); setError(""); }
  async function exportBatch() {
    const current = generation.current;
    setBusy(true); clearResult();
    try {
      const value = await invoke<Batch>("export_batch_meta_prompt", { repositoryPath, promptId, version, fitReference, variationCode, language });
      if (current === generation.current) setBatch(value);
    } catch (reason) { if (current === generation.current) setError(message(reason)); }
    finally { if (current === generation.current) setBusy(false); }
  }
  async function copyBatch() {
    if (!batch) return;
    try { await writeText(batch.text); setCopied(true); }
    catch (reason) { setError(message(reason)); }
  }
  return <section className="batch-export-panel" aria-label="批次元提示词导出">
    <header><h3>导出本批元提示词</h3><p>选择版型、动作轮换和语言，获得可直接配合四张参考图提交的完整文件。</p></header>
    {!isTauri ? <p>浏览器预览不读取仓库，请在桌面版使用批次导出。</p> : <>
      {!catalog && !error && <Spinner size="small" label="正在检查版本与版型卡…" />}
      {catalog && <>
        <div className="batch-export-fields">
          <label>上身版型<UnifiedSelect aria-label="上身版型" disabled={busy} value={fitReference} onChange={(event) => { setFitReference(event.target.value); clearResult(); }}><option value="">请选择版型卡</option>{catalog.cards.map((card) => <option key={card.fitReference} value={card.fitReference}>{card.title} · {card.fitReference}</option>)}</UnifiedSelect></label>
          <label>动作轮换<UnifiedSelect aria-label="动作轮换" disabled={busy} value={variationCode} onChange={(event) => { setVariationCode(event.target.value); clearResult(); }}>{catalog.variationCodes.map((code) => <option key={code}>{code}</option>)}</UnifiedSelect></label>
          <label>提示词语言<UnifiedSelect aria-label="提示词语言" disabled={busy} value={language} onChange={(event) => { setLanguage(event.target.value); clearResult(); }}><option value="en-US">English</option><option value="zh-CN">中文</option></UnifiedSelect></label>
        </div>
        {catalog.awaitingReference && <p className="batch-fit-note">宽松版型卡待提供并审核上身参考图。当前“商品原生基线”不代表已确认的宽大慵懒版型。</p>}
        {selected && <p>{selected.notes}</p>}
        <Button appearance="primary" disabled={busy || !selected} onClick={() => void exportBatch()}>{busy ? "正在检查并导出…" : "生成完整元提示词"}</Button>
      </>}
      {error && <p role="alert" className="batch-export-error">{error}</p>}
      {batch && <div className="batch-export-result" role="status">
        <b>{batch.promptReference} · {batch.variationCode}</b>
        <p>{batch.fitReference}</p>
        <Button onClick={() => void copyBatch()}>{copied ? "已复制完整元提示词" : "复制完整元提示词"}</Button>
        <details><summary>查看完整文本</summary><textarea aria-label="完整元提示词" value={batch.text} readOnly spellCheck={false} /></details>
        <label>已保存文件<input aria-label="已保存文件" readOnly value={batch.path} onFocus={(event) => event.target.select()} /></label>
      </div>}
    </>}
  </section>;
}
function message(reason: unknown) { return typeof reason === "object" && reason && "message" in reason ? String(reason.message) : String(reason); }
