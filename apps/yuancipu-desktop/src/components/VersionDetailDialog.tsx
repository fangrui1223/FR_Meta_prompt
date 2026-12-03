import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { Button, Spinner } from "@fluentui/react-components";
import { ArrowResetRegular, CopyRegular, DismissRegular, ImageMultipleRegular, ZoomInRegular, ZoomOutRegular } from "@fluentui/react-icons";
import type { FamilyIndex, VersionIndex } from "../App";
import { RunInitialAssessmentPanel, type RunInitialAssessment } from "./RunInitialAssessmentPanel";
import { VersionContentPanel } from "./VersionContentPanel";
import { ModularSourcePanel } from "./ModularSourcePanel";
import { VersionUsageGuide } from "./VersionUsageGuide";

type Props = {
  family: FamilyIndex;
  version: VersionIndex;
  runId: string | null;
  repositoryPath: string | null;
  isTauri: boolean;
  onClose: () => void;
};

type DetailImage = { key: string; label: string; path: string; width: number | null; height: number | null };
type ShotDetail = { shot: string; status: string; image: string | null; promptAvailable: boolean; width: number | null; height: number | null; notes: string };
type RunDetail = {
  runId: string;
  createdAt: string;
  status: string;
  runMode: string;
  promptReference: string;
  primaryPromptReference?: string | null;
  executionReference?: string | null;
  executionArtifact?: Record<string, unknown> | null;
  caseReference: string;
  reasoningModel: string;
  imagePlatform: string;
  imageModel: string;
  coverage: { generatedCount: number; contractTotal: number; ratio: number };
  contactSheet: string | null;
  referenceBoard: string | null;
  referenceImages: DetailImage[];
  shots: ShotDetail[];
  evaluation: { evidenceStatus: string; stabilityStatus: string; aiScore: number | null; humanScore: number | null; humanDecision: string | null; initialAssessment: RunInitialAssessment };
};

type ThumbnailData = { dataUrl: string };
type OriginalImageData = { dataUrl: string; width: number; height: number };
type ShotPrompt = { body: string };

export function VersionDetailDialog({ family, version, runId, repositoryPath, isTauri, onClose }: Props) {
  const [detail, setDetail] = useState<RunDetail | null>(null);
  const [detailView, setDetailView] = useState<"evidence" | "content" | "modules">("evidence");
  const [images, setImages] = useState<Record<string, string>>({});
  const [status, setStatus] = useState("正在读取版本、Run 与 Case…");
  const [error, setError] = useState<string | null>(null);
  const [executionPrompt, setExecutionPrompt] = useState<{ reference: string; language: string; body: string } | null>(null);
  const [executionLoading, setExecutionLoading] = useState(false);
  const [lightbox, setLightbox] = useState<{ path: string; label: string; thumbnail?: string } | null>(null);
  const [original, setOriginal] = useState<OriginalImageData | null>(null);
  const [originalError, setOriginalError] = useState<string | null>(null);
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const imageDrag = useRef<{ pointerId: number; startX: number; startY: number; originX: number; originY: number } | null>(null);
  const originalRequest = useRef(0);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      if (lightbox) closeLightbox(); else onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [lightbox, onClose]);

  useEffect(() => () => { originalRequest.current += 1; }, []);

  useEffect(() => {
    let active = true;
    const load = async () => {
      try {
        const next = runId
          ? isTauri && repositoryPath
            ? await invoke<RunDetail>("read_version_run_detail", { repositoryPath, promptId: family.promptId, version: version.version, runId })
            : createPreviewDetail(family.promptId, version.version, runId)
          : createEmptyDetail(family.promptId, version);
        if (!active) return;
        setDetail(next);
        setStatus(runId ? "详情已关联" : "当前版本尚无 Run，可查看正文与差异");
        if (!isTauri) {
          setImages(Object.fromEntries([
            ...next.referenceImages.map((item) => [item.path, previewImageData(roleLabel(item.label), item.key)]),
            ...next.shots.flatMap((shot) => shot.image ? [[shot.image, previewImageData(`机位 ${shot.shot}`, shot.shot)]] : []),
          ]));
        }
        if (isTauri && repositoryPath) {
          const assets = [...next.referenceImages.map((item) => item.path), ...next.shots.flatMap((shot) => shot.image ? [shot.image] : [])];
          let cursor = 0;
          const worker = async () => {
            while (active && cursor < assets.length) {
              const path = assets[cursor++];
              try {
                const thumbnail = await invoke<ThumbnailData>("get_or_create_thumbnail", { repositoryPath, relativeImagePath: path, maxEdge: 520 });
                if (active) setImages((current) => ({ ...current, [path]: thumbnail.dataUrl }));
              } catch { /* A missing image remains an explicit placeholder. */ }
            }
          };
          await Promise.all(Array.from({ length: Math.min(4, assets.length) }, () => worker()));
        }
      } catch (reason) {
        if (active) setError(normalizeError(reason));
      }
    };
    void load();
    return () => { active = false; };
  }, [family.promptId, isTauri, repositoryPath, runId, version.version]);

  async function copyShotPrompt(shot: string) {
    if (!runId) return;
    try {
      const result = isTauri && repositoryPath
        ? await invoke<ShotPrompt>("read_run_shot_prompt", { repositoryPath, runId, shot })
        : { body: `[界面预览] ${runId}#shot-${shot}` };
      if (isTauri) await writeText(result.body); else await navigator.clipboard.writeText(result.body);
      setStatus(`已复制机位 ${shot} 的实际生图提示词`);
    } catch (reason) {
      setStatus(`复制失败：${normalizeError(reason)}`);
    }
  }

  async function readExecutionPrompt(language: "zh-CN" | "en-US") {
    if (!runId || !repositoryPath || !isTauri) return;
    setExecutionLoading(true);
    try { setExecutionPrompt(await invoke<{ reference: string; language: string; body: string }>("read_run_execution_prompt", { repositoryPath, runId, language })); }
    catch (reason) { setStatus(`实际执行稿读取失败：${normalizeError(reason)}`); }
    finally { setExecutionLoading(false); }
  }

  async function openImage(path: string, label: string, thumbnail?: string) {
    const request = ++originalRequest.current;
    setLightbox({ path, label, thumbnail });
    setOriginal(null);
    setOriginalError(null);
    setZoom(1);
    setPan({ x: 0, y: 0 });
    if (!isTauri || !repositoryPath) return;
    try {
      const next = await invoke<OriginalImageData>("get_original_image", { repositoryPath, relativeImagePath: path });
      if (request === originalRequest.current) setOriginal(next);
    } catch (reason) {
      if (request === originalRequest.current) setOriginalError(normalizeError(reason));
    }
  }

  function closeLightbox() {
    originalRequest.current += 1;
    setLightbox(null);
    setOriginal(null);
    setOriginalError(null);
  }

  function beginImageDrag(event: ReactPointerEvent<HTMLDivElement>) {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    imageDrag.current = { pointerId: event.pointerId, startX: event.clientX, startY: event.clientY, originX: pan.x, originY: pan.y };
  }

  function moveImage(event: ReactPointerEvent<HTMLDivElement>) {
    const active = imageDrag.current;
    if (!active || active.pointerId !== event.pointerId) return;
    setPan({ x: active.originX + event.clientX - active.startX, y: active.originY + event.clientY - active.startY });
  }

  function endImageDrag(event: ReactPointerEvent<HTMLDivElement>) {
    if (imageDrag.current?.pointerId !== event.pointerId) return;
    event.currentTarget.releasePointerCapture(event.pointerId);
    imageDrag.current = null;
  }

  return (
    <div className="detail-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
      <section className="version-detail-dialog" role="dialog" aria-modal="true" aria-label={`${version.version} 完整详情`}>
        <header className="detail-head">
          <div><p>{family.promptId} · {version.contentType === "skill" ? "Skill" : "Prompt"}</p><h2>{version.version} 完整详情</h2><span>{version.displayName ?? version.titleZhCn ?? "未命名版本"}</span></div>
          <Button appearance="subtle" icon={<DismissRegular />} aria-label="关闭完整详情" onClick={onClose} />
        </header>
        {error ? <div className="detail-error"><h3>详情读取失败</h3><p>{error}</p></div> : !detail ? <div className="detail-loading"><Spinner label={status} /></div> : <>
          <div className="detail-meta">
            <span><b>Run</b>{detail.runId || "尚无 Run"}</span><span><b>Case</b>{detail.caseReference || "尚未关联"}</span><span><b>思考模型</b>{detail.reasoningModel || "未填写"}</span><span><b>生图</b>{[detail.imagePlatform, detail.imageModel].filter(Boolean).join(" · ") || "未填写"}</span><span><b>{detail.executionReference ? "收到结果" : "覆盖"}</b>{detail.executionReference ? `${detail.coverage.generatedCount} 张` : detail.coverage.contractTotal ? `${detail.coverage.generatedCount}/${detail.coverage.contractTotal}` : "无测试"}</span><span><b>评估</b>{detail.evaluation.humanScore ?? detail.evaluation.aiScore ?? "待评估"}</span>
          </div>
          {detail.executionReference && <section className="experiment-execution-evidence" style={{ margin: "12px 24px", padding: "14px", border: "1px solid var(--line)", borderRadius: "10px", background: "var(--surface-muted)" }}>
            <strong>{detail.promptReference ? "本批使用的实际执行稿" : "本轮历史执行稿，不代表最终稿效果"}</strong>
            <p style={{ margin: "6px 0", overflowWrap: "anywhere", fontSize: "14px", color: "var(--text-muted)" }}>{detail.executionReference}</p>
            <Button size="small" disabled={executionLoading} onClick={() => void readExecutionPrompt("zh-CN")}>查看实际中文稿</Button>{" "}<Button size="small" disabled={executionLoading} onClick={() => void readExecutionPrompt("en-US")}>查看实际英文稿</Button>
            {executionLoading && <Spinner size="tiny" label="正在读取实际稿" />}
            {executionPrompt && <details open><summary>{executionPrompt.language === "zh-CN" ? "实际中文稿" : "实际英文稿"}</summary><pre style={{ whiteSpace: "pre-wrap", maxHeight: "260px", overflow: "auto", overflowWrap: "anywhere", font: "14px/1.65 inherit" }}>{executionPrompt.body}</pre><Button size="small" icon={<CopyRegular />} onClick={async () => { try { if (isTauri) await writeText(executionPrompt.body); else await navigator.clipboard.writeText(executionPrompt.body); setStatus("已复制这批图片实际使用的稿件"); } catch (reason) { setStatus(normalizeError(reason)); } }}>复制实际稿</Button></details>}
          </section>}
          <div className="detail-usage-guide" tabIndex={0} aria-label="本版使用说明"><VersionUsageGuide version={version} isTauri={isTauri} /></div>
          <nav className="detail-view-tabs" aria-label="完整详情内容切换">
            <Button appearance={detailView === "evidence" ? "primary" : "subtle"} aria-pressed={detailView === "evidence"} onClick={() => { setDetailView("evidence"); closeLightbox(); }}>图片与评估</Button>
            <Button appearance={detailView === "content" ? "primary" : "subtle"} aria-pressed={detailView === "content"} onClick={() => { setDetailView("content"); closeLightbox(); }}>内容与差异</Button>
            <Button appearance={detailView === "modules" ? "primary" : "subtle"} aria-pressed={detailView === "modules"} onClick={() => { setDetailView("modules"); closeLightbox(); }}>模块与构建</Button>
            {!runId && <span>本版本尚无 Run，图片证据为空；正文仍可独立查看。</span>}
          </nav>
          {detailView === "evidence" ? <div className="detail-image-columns">
            <section className="reference-gallery" aria-label="参考图">
              <div className="detail-section-title"><div><h3>参考图</h3><p>来自 {detail.caseReference}</p></div><span>{detail.referenceImages.length} 张</span></div>
              {detail.referenceImages.length ? <div className="reference-grid">{detail.referenceImages.map((item) => <figure key={item.key}><ImageTile source={images[item.path]} label={roleLabel(item.label)} onOpen={() => openImage(item.path, roleLabel(item.label), images[item.path])} /><figcaption><b>{roleLabel(item.label)}</b><span>{item.width && item.height ? `${item.width}×${item.height}` : item.path.split("/").pop()}</span></figcaption></figure>)}</div> : <EmptyEvidence label="尚无参考图" />}
            </section>
            <section className="generated-gallery" aria-label="生成图">
              <div className="detail-section-title"><div><h3>生成图</h3><p>{detail.runId} · {detail.executionReference ? `收到 ${detail.coverage.generatedCount} 张结果，不代表家族机位覆盖` : `${Math.round(detail.coverage.ratio * 100)}% 覆盖率`}</p></div><span>{detail.shots.filter((shot) => shot.image).length} 张</span></div>
              {detail.shots.length ? <div className="generated-grid">{detail.shots.map((shot) => <article key={shot.shot} className="shot-card"><ImageTile source={shot.image ? images[shot.image] : undefined} label={`机位 ${shot.shot}`} disabled={!shot.image} onOpen={() => shot.image && openImage(shot.image, `机位 ${shot.shot}`, images[shot.image])} /><div><span>机位 {shot.shot}</span><Button appearance="subtle" size="small" icon={<CopyRegular />} aria-label={`复制机位 ${shot.shot} 实际提示词`} disabled={!shot.promptAvailable} onClick={() => copyShotPrompt(shot.shot)}>复制提示词</Button></div></article>)}</div> : <EmptyEvidence label="尚无生成图" />}
            </section>
            {runId && <RunInitialAssessmentPanel
              runId={runId}
              value={detail.evaluation.initialAssessment}
              repositoryPath={repositoryPath}
              isTauri={isTauri}
              onSaved={(initialAssessment) => setDetail((current) => current ? { ...current, evaluation: { ...current.evaluation, initialAssessment } } : current)}
            />}
          </div> : detailView === "content" ? <VersionContentPanel family={family} version={version} repositoryPath={repositoryPath} isTauri={isTauri} /> : <ModularSourcePanel family={family} version={version} repositoryPath={repositoryPath} isTauri={isTauri} />}
          <footer className="detail-footer"><span>{status}</span><span>{detail.executionReference || detail.promptReference || `${family.promptId}@${version.version}#${version.contentType === "skill" ? "skill" : "zh-CN"}`}</span></footer>
        </>}
        {lightbox && (
          <div className="image-lightbox" role="dialog" aria-modal="true" aria-label={`${lightbox.label} 大图浏览`}>
            <header><div><h3>{lightbox.label}</h3><span>{original ? `${original.width}×${original.height} · 原图` : originalError ? "原图不可用，显示预览" : isTauri ? "正在按需读取原图…" : "界面预览"}</span></div><div className="lightbox-tools"><Button appearance="subtle" icon={<ZoomOutRegular />} aria-label="缩小大图" onClick={() => setZoom((value) => Math.max(.25, Math.round((value - .25) * 100) / 100))} /><span>{Math.round(zoom * 100)}%</span><Button appearance="subtle" icon={<ArrowResetRegular />} aria-label="重置大图" onClick={() => { setZoom(1); setPan({ x: 0, y: 0 }); }} /><Button appearance="subtle" icon={<ZoomInRegular />} aria-label="放大大图" onClick={() => setZoom((value) => Math.min(4, Math.round((value + .25) * 100) / 100))} /><Button appearance="subtle" icon={<DismissRegular />} aria-label="关闭大图" onClick={closeLightbox} /></div></header>
            <div className="lightbox-canvas" onPointerDown={beginImageDrag} onPointerMove={moveImage} onPointerUp={endImageDrag} onPointerCancel={endImageDrag} onDoubleClick={() => { setZoom(1); setPan({ x: 0, y: 0 }); }} onWheel={(event) => { event.preventDefault(); setZoom((value) => Math.min(4, Math.max(.25, value + (event.deltaY < 0 ? .15 : -.15)))); }}>
              {original?.dataUrl || lightbox.thumbnail ? <img src={original?.dataUrl ?? lightbox.thumbnail} alt={lightbox.label} draggable={false} style={{ transform: `translate(${pan.x}px,${pan.y}px) scale(${zoom})` }} /> : <div className="lightbox-placeholder"><ImageMultipleRegular /><span>{lightbox.label}</span></div>}
            </div>
            <footer><span>滚轮缩放 · 拖动平移 · 双击复位</span><span>{originalError ?? lightbox.path}</span></footer>
          </div>
        )}
      </section>
    </div>
  );
}

function ImageTile({ source, label, disabled = false, onOpen }: { source?: string; label: string; disabled?: boolean; onOpen: () => void }) {
  return <button className="detail-image-button" aria-label={`查看${label}大图`} disabled={disabled} onClick={onOpen}>{source ? <img src={source} alt="" /> : <div className="detail-image-placeholder"><ImageMultipleRegular /><span>{label}</span></div>}</button>;
}

function EmptyEvidence({ label }: { label: string }) {
  return <div className="detail-empty-evidence"><ImageMultipleRegular /><b>{label}</b><span>创建或关联 Run 后，这里会显示同屏证据。</span></div>;
}

function roleLabel(role: string) {
  return ({ identity: "身份", product: "商品", styling: "造型", style: "摄影风格" } as Record<string, string>)[role] ?? role;
}

function createPreviewDetail(promptId: string, version: string, runId: string): RunDetail {
  return {
    runId, createdAt: "2026-08-25", status: "complete", runMode: "full", promptReference: `${promptId}@${version}#en-US`, caseReference: "CASE-ECOM-TROUSERS-005@1.0.0",
    reasoningModel: "gpt5.5", imagePlatform: "runninghub.cn", imageModel: "gpt image 2", coverage: { generatedCount: 9, contractTotal: 9, ratio: 1 }, contactSheet: null, referenceBoard: null,
    referenceImages: ["identity", "product", "styling", "style"].map((label, index) => ({ key: `${label}-1`, label, path: `preview/reference-${index}.png`, width: 1536, height: 2048 })),
    shots: Array.from({ length: 9 }, (_, index) => ({ shot: String(index + 1).padStart(2, "0"), status: "generated", image: `preview/shot-${index + 1}.png`, promptAvailable: true, width: 1536, height: 2048, notes: "" })),
    evaluation: { evidenceStatus: "full-visual-tested", stabilityStatus: "not_assessed", aiScore: null, humanScore: null, humanDecision: null, initialAssessment: previewAssessment(runId) },
  };
}

function createEmptyDetail(promptId: string, version: VersionIndex): RunDetail {
  return {
    runId: "", createdAt: version.createdAt, status: version.status, runMode: "none", promptReference: `${promptId}@${version.version}#${version.contentType === "skill" ? "skill" : "zh-CN"}`, caseReference: "",
    reasoningModel: "", imagePlatform: "", imageModel: "", coverage: { generatedCount: 0, contractTotal: 0, ratio: 0 }, contactSheet: null, referenceBoard: null,
    referenceImages: [], shots: [], evaluation: { evidenceStatus: "untested", stabilityStatus: "not_assessed", aiScore: null, humanScore: null, humanDecision: null, initialAssessment: previewAssessment("") },
  };
}

function previewAssessment(runId: string): RunInitialAssessment {
  return { runId, status: "not_started", notes: "", createdAt: null, updatedAt: null, sourceFingerprint: "f".repeat(64) };
}

function previewImageData(label: string, seed: string) {
  const hue = [...seed].reduce((sum, value) => sum + value.charCodeAt(0), 220) % 360;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="900" height="1200" viewBox="0 0 900 1200"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop stop-color="hsl(${hue} 58% 82%)"/><stop offset="1" stop-color="hsl(${(hue + 42) % 360} 50% 60%)"/></linearGradient></defs><rect width="900" height="1200" fill="url(#g)"/><circle cx="700" cy="250" r="260" fill="white" opacity=".16"/><path d="M0 930 Q360 720 900 850 V1200 H0Z" fill="#171a26" opacity=".2"/><text x="450" y="610" text-anchor="middle" fill="#202437" font-family="Segoe UI,Arial" font-size="56" font-weight="700">${label}</text><text x="450" y="680" text-anchor="middle" fill="#30364c" opacity=".65" font-family="Segoe UI,Arial" font-size="26">界面预览占位图</text></svg>`;
  return `data:image/svg+xml;charset=UTF-8,${encodeURIComponent(svg)}`;
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "未知错误";
}
