import { UnifiedSelect } from "./UnifiedSelect";
import { useEffect, useMemo, useRef, useState, type ChangeEvent, type DragEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { Button } from "@fluentui/react-components";
import { DeleteRegular, DismissRegular, FolderOpenRegular, ImageAddRegular, ImageMultipleRegular, ShieldCheckmarkRegular } from "@fluentui/react-icons";
import type { FamilyIndex } from "../App";
import { IntakeConfirmationPanel, type IntakeDefaults } from "./IntakeConfirmationPanel";
import { SkillIntakeWorkspace } from "./SkillIntakeWorkspace";

type IntakeKind = "reference" | "generated";
export type IntakeSourceItem = {
  id: string;
  name: string;
  sourcePath: string;
  sizeBytes: number;
  width: number;
  height: number;
  targetKind: IntakeKind;
  previewDataUrl: string;
};
type IntakeRejectedItem = { name: string; sourcePath: string; reason: string };
type IntakeInspectionResult = { items: IntakeSourceItem[]; rejected: IntakeRejectedItem[]; totalBytes: number; truncated: boolean };

type Props = {
  families: FamilyIndex[];
  repositoryPath: string | null;
  isTauri: boolean;
  initialFamilyId: string | null;
  promptLanguage: "zh-CN" | "en-US";
  intakeDefaults: IntakeDefaults;
  onIntakeDefaultsChange: (defaults: IntakeDefaults) => void;
};

export function IntakeWorkspace({ families, repositoryPath, isTauri, initialFamilyId, promptLanguage, intakeDefaults, onIntakeDefaultsChange }: Props) {
  const [workspaceMode, setWorkspaceMode] = useState<"run" | "skill">("run");
  const initialFamily = families.find((family) => family.promptId === initialFamilyId) ?? families[0];
  const [familyId, setFamilyId] = useState(initialFamily?.promptId ?? "");
  const family = families.find((candidate) => candidate.promptId === familyId) ?? families[0];
  const [versionId, setVersionId] = useState(pickDefaultVersion(initialFamily));
  const [referenceItems, setReferenceItems] = useState<IntakeSourceItem[]>([]);
  const [generatedItems, setGeneratedItems] = useState<IntakeSourceItem[]>([]);
  const [rejected, setRejected] = useState<IntakeRejectedItem[]>([]);
  const [busyKind, setBusyKind] = useState<IntakeKind | null>(null);
  const [hoverKind, setHoverKind] = useState<IntakeKind | null>(null);
  const [status, setStatus] = useState("尚未读取来源；拖入不会立即导入仓库。 ");
  const [draftIntakeDefaults, setDraftIntakeDefaults] = useState(intakeDefaults);
  const [intakeEpoch, setIntakeEpoch] = useState(0);
  const [intakeImportBusy, setIntakeImportBusy] = useState(false);
  const referenceZone = useRef<HTMLElement | null>(null);
  const generatedZone = useRef<HTMLElement | null>(null);
  const referenceFileInput = useRef<HTMLInputElement | null>(null);
  const generatedFileInput = useRef<HTMLInputElement | null>(null);
  const referenceFolderInput = useRef<HTMLInputElement | null>(null);
  const generatedFolderInput = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!family) return;
    if (!family.versions.some((version) => version.version === versionId)) {
      setVersionId(pickDefaultVersion(family));
    }
  }, [family, versionId]);

  useEffect(() => setDraftIntakeDefaults(intakeDefaults), [intakeDefaults.reasoningModel, intakeDefaults.imageModel, intakeDefaults.imagePlatform]);

  useEffect(() => {
    if (!isTauri || !repositoryPath || workspaceMode !== "run") return;
    let active = true;
    let dispose: (() => void) | undefined;
    getCurrentWebview().onDragDropEvent((event) => {
      if (!active) return;
      if (event.payload.type === "leave") {
        setHoverKind(null);
        return;
      }
      const promptZone = document.querySelector<HTMLElement>("[data-native-drop-owner='prompt-source']");
      if (pointInsideElement(event.payload.position.x, event.payload.position.y, promptZone)) {
        setHoverKind(null);
        return;
      }
      const kind = locateNativeDropTarget(event.payload.position.x, event.payload.position.y, referenceZone.current, generatedZone.current);
      setHoverKind(kind);
      if (event.payload.type === "drop") {
        setHoverKind(null);
        if (kind) void inspectNativePaths(event.payload.paths, kind);
        else setStatus("未识别投递区域；请把文件放到参考图、生成图或思考模型输出区域内。");
      }
    }).then((unlisten) => { if (active) dispose = unlisten; else unlisten(); }).catch((error) => setStatus(`无法监听拖放：${normalizeError(error)}`));
    return () => { active = false; dispose?.(); };
  }, [isTauri, repositoryPath, workspaceMode]);

  const duplicateAcrossZones = useMemo(() => {
    const references = new Set(referenceItems.map((item) => item.id));
    return generatedItems.filter((item) => references.has(item.id)).length;
  }, [generatedItems, referenceItems]);

  async function inspectNativePaths(paths: string[], kind: IntakeKind) {
    if (!repositoryPath || paths.length === 0) return;
    setBusyKind(kind);
    setStatus(`正在只读检查${kind === "reference" ? "参考图" : "生成图"}来源…`);
    try {
      const result = await invoke<IntakeInspectionResult>("inspect_intake_sources", { repositoryPath, sourcePaths: paths, targetKind: kind });
      mergeItems(result.items, kind);
      setRejected((current) => [...current, ...result.rejected].slice(-60));
      setStatus(`已加入 ${result.items.length} 张图片${result.rejected.length ? `，${result.rejected.length} 项未加入` : ""}${result.truncated ? "；超过 60 张的部分已截断" : ""}。来源文件保持原位。`);
    } catch (error) {
      setStatus(`读取失败：${normalizeError(error)}`);
    } finally {
      setBusyKind(null);
    }
  }

  async function chooseNative(kind: IntakeKind, directory: boolean) {
    const selection = await open({
      multiple: true,
      directory,
      filters: directory ? undefined : [{ name: "图片", extensions: ["jpg", "jpeg", "png", "webp"] }],
      title: directory ? `选择${kind === "reference" ? "参考图" : "生成图"}文件夹` : `选择${kind === "reference" ? "参考图" : "生成图"}`,
    });
    if (!selection) return;
    await inspectNativePaths(Array.isArray(selection) ? selection : [selection], kind);
  }

  async function addBrowserFiles(files: FileList | File[], kind: IntakeKind) {
    const accepted = Array.from(files).slice(0, 60);
    if (!accepted.length) return;
    setBusyKind(kind);
    const next: IntakeSourceItem[] = [];
    const failures: IntakeRejectedItem[] = [];
    for (const file of accepted) {
      try {
        next.push(await inspectBrowserImage(file, kind));
      } catch (error) {
        failures.push({ name: file.name, sourcePath: file.webkitRelativePath || file.name, reason: normalizeError(error) });
      }
    }
    mergeItems(next, kind);
    setRejected((current) => [...current, ...failures].slice(-60));
    setStatus(`界面预览已加入 ${next.length} 张图片${failures.length ? `，${failures.length} 项未加入` : ""}；浏览器预览不会写入仓库。`);
    setBusyKind(null);
  }

  function mergeItems(items: IntakeSourceItem[], kind: IntakeKind) {
    const update = (current: IntakeSourceItem[]) => {
      const known = new Set(current.map((item) => item.id));
      return [...current, ...items.filter((item) => !known.has(item.id))];
    };
    if (kind === "reference") setReferenceItems(update);
    else setGeneratedItems(update);
  }

  function removeItem(kind: IntakeKind, id: string) {
    if (kind === "reference") setReferenceItems((current) => current.filter((item) => item.id !== id));
    else setGeneratedItems((current) => current.filter((item) => item.id !== id));
    setStatus("已从待整理清单移除；磁盘上的来源文件没有删除。");
  }

  function clearKind(kind: IntakeKind) {
    if (kind === "reference") setReferenceItems([]); else setGeneratedItems([]);
    setStatus("已清空该区待整理清单；磁盘上的来源文件没有删除。");
  }

  function startNextRun() {
    setReferenceItems([]);
    setGeneratedItems([]);
    setRejected([]);
    setStatus("上一组已完成；现在可以拖入下一组 Run 的来源文件。");
    setIntakeEpoch((value) => value + 1);
  }

  function browserDrop(event: DragEvent<HTMLElement>, kind: IntakeKind) {
    event.preventDefault();
    setHoverKind(null);
    void addBrowserFiles(event.dataTransfer.files, kind);
  }

  function browserInput(event: ChangeEvent<HTMLInputElement>, kind: IntakeKind) {
    if (event.target.files) void addBrowserFiles(event.target.files, kind);
    event.target.value = "";
  }

  const stableReference = family && versionId ? `${family.promptId}@${versionId}` : "尚未选择版本";
  return (
    <section className="intake-workspace" aria-label="收件与关联工作区">
      <nav className="intake-mode-switch" aria-label="收件类型">
        <Button disabled={intakeImportBusy} appearance={workspaceMode === "run" ? "primary" : "subtle"} onClick={() => setWorkspaceMode("run")} aria-pressed={workspaceMode === "run"}>图片与 Run</Button>
        <Button disabled={intakeImportBusy} appearance={workspaceMode === "skill" ? "primary" : "subtle"} onClick={() => setWorkspaceMode("skill")} aria-pressed={workspaceMode === "skill"}>Skill 文件夹</Button>
        <span>{workspaceMode === "run" ? "导入测试证据与批次" : "导入或生成不可执行的 Skill 工作台"}</span>
      </nav>
      {workspaceMode === "run" ? <>
      <header className="intake-context-card">
        <div>
          <span>01 · 先定归属</span>
          <h2>关联 Prompt 版本</h2>
          <p>同一版本可以保存多组 Run；每组都可拥有不同 Case、参考图与生成图。</p>
        </div>
        <label><span>Prompt 家族</span><UnifiedSelect disabled={intakeImportBusy} value={family?.promptId ?? ""} onChange={(event) => { const next = families.find((candidate) => candidate.promptId === event.target.value); setFamilyId(event.target.value); setVersionId(pickDefaultVersion(next)); }}>{families.map((candidate) => <option key={candidate.promptId} value={candidate.promptId}>{candidate.displayName || candidate.titleZhCn} · {candidate.promptId}</option>)}</UnifiedSelect></label>
        <label><span>关联版本</span><UnifiedSelect disabled={intakeImportBusy} value={versionId} onChange={(event) => setVersionId(event.target.value)}>{family?.versions.slice().reverse().map((version) => <option key={version.version} value={version.version}>{version.version} · {version.displayName ?? version.titleZhCn ?? version.contentType}</option>)}</UnifiedSelect></label>
        <div className="intake-reference"><small>将关联到</small><strong>{stableReference}</strong><span>语言和完整 Case 信息在正式导入前确认</span></div>
      </header>

      <div className="intake-safety"><ShieldCheckmarkRegular /><span><b>当前只整理，不评估、不提交</b> 移除或清空只影响待整理清单，绝不会删除你的来源图片。</span></div>

      <div className="intake-drop-grid">
        <IntakeDropZone
          kind="reference" title="参考图" description="人物、商品、造型、摄影风格或临时新职责"
          items={referenceItems} busy={busyKind === "reference"} hovering={hoverKind === "reference"}
          zoneRef={referenceZone} onChooseFiles={() => isTauri ? chooseNative("reference", false) : referenceFileInput.current?.click()}
          onChooseFolder={() => isTauri ? chooseNative("reference", true) : referenceFolderInput.current?.click()}
          onDrop={(event) => browserDrop(event, "reference")} onRemove={(id) => removeItem("reference", id)} onClear={() => clearKind("reference")}
        />
        <IntakeDropZone
          kind="generated" title="生成图" description="按本次 Run 添加生成结果；输出总数可自定，单张自动关联，多机位可部分测试"
          items={generatedItems} busy={busyKind === "generated"} hovering={hoverKind === "generated"}
          zoneRef={generatedZone} onChooseFiles={() => isTauri ? chooseNative("generated", false) : generatedFileInput.current?.click()}
          onChooseFolder={() => isTauri ? chooseNative("generated", true) : generatedFolderInput.current?.click()}
          onDrop={(event) => browserDrop(event, "generated")} onRemove={(id) => removeItem("generated", id)} onClear={() => clearKind("generated")}
        />
      </div>

      <input ref={referenceFileInput} className="intake-hidden-input" type="file" accept="image/jpeg,image/png,image/webp" multiple onChange={(event) => browserInput(event, "reference")} />
      <input ref={generatedFileInput} className="intake-hidden-input" type="file" accept="image/jpeg,image/png,image/webp" multiple onChange={(event) => browserInput(event, "generated")} />
      <input ref={(node) => { referenceFolderInput.current = node; node?.setAttribute("webkitdirectory", ""); }} className="intake-hidden-input" type="file" multiple onChange={(event) => browserInput(event, "reference")} />
      <input ref={(node) => { generatedFolderInput.current = node; node?.setAttribute("webkitdirectory", ""); }} className="intake-hidden-input" type="file" multiple onChange={(event) => browserInput(event, "generated")} />

      <footer className="intake-summary">
        <div><ImageMultipleRegular /><span><b>{referenceItems.length}</b> 张参考图</span><span><b>{generatedItems.length}</b> 张生成图</span><span><b>{formatBytes([...referenceItems, ...generatedItems].reduce((sum, item) => sum + item.sizeBytes, 0))}</b> 待整理</span></div>
        <p className={status.startsWith("读取失败") || status.startsWith("未识别") ? "error" : ""}>{status}</p>
        {duplicateAcrossZones > 0 && <p className="warning">有 {duplicateAcrossZones} 个相同来源同时出现在两区，正式导入前需要确认身份。</p>}
      </footer>

      {rejected.length > 0 && <section className="intake-rejections" aria-label="未加入的文件"><header><div><h3>未加入的文件</h3><span>{rejected.length} 项</span></div><Button appearance="subtle" size="small" icon={<DismissRegular />} onClick={() => setRejected([])}>清除提示</Button></header><ul>{rejected.slice(-8).map((item, index) => <li key={`${item.sourcePath}-${index}`}><b>{item.name}</b><span>{item.reason}</span></li>)}</ul></section>}
      {family && <IntakeConfirmationPanel key={intakeEpoch} family={family} versionId={versionId} referenceItems={referenceItems} generatedItems={generatedItems} repositoryPath={repositoryPath} isTauri={isTauri} promptLanguage={promptLanguage} defaults={draftIntakeDefaults} onDefaultsChange={(defaults) => { setDraftIntakeDefaults(defaults); onIntakeDefaultsChange(defaults); }} onStartNext={startNextRun} onImportBusyChange={setIntakeImportBusy} />}
      </> : <SkillIntakeWorkspace families={families} repositoryPath={repositoryPath} isTauri={isTauri} initialFamilyId={familyId || initialFamilyId} />}
    </section>
  );
}

type DropZoneProps = {
  kind: IntakeKind; title: string; description: string; items: IntakeSourceItem[]; busy: boolean; hovering: boolean;
  zoneRef: React.MutableRefObject<HTMLElement | null>; onChooseFiles: () => void; onChooseFolder: () => void;
  onDrop: (event: DragEvent<HTMLElement>) => void; onRemove: (id: string) => void; onClear: () => void;
};

function IntakeDropZone({ kind, title, description, items, busy, hovering, zoneRef, onChooseFiles, onChooseFolder, onDrop, onRemove, onClear }: DropZoneProps) {
  return <article ref={(node) => { zoneRef.current = node; }} className={`intake-drop-zone ${kind}${hovering ? " hovering" : ""}${items.length ? " populated" : ""}`} data-drop-kind={kind} onDragOver={(event) => event.preventDefault()} onDragEnter={() => undefined} onDrop={onDrop}>
    <header><div><span>{kind === "reference" ? "02A" : "02B"}</span><h2>{title}</h2><p>{description}</p></div>{items.length > 0 && <Button appearance="subtle" size="small" icon={<DeleteRegular />} onClick={onClear}>清空清单</Button>}</header>
    {items.length === 0 ? <div className="intake-drop-empty"><ImageAddRegular /><b>{busy ? "正在读取与生成预览…" : `把${title}或文件夹拖到这里`}</b><span>JPG、PNG、WebP · 单图最多 100 MB · 每次最多 60 张</span><div><Button appearance="primary" size="small" onClick={onChooseFiles}>选择图片</Button><Button size="small" icon={<FolderOpenRegular />} onClick={onChooseFolder}>选择文件夹</Button></div></div> : <>
      <div className="intake-thumb-grid">{items.map((item) => <figure key={item.id}><img src={item.previewDataUrl} alt={item.name} /><figcaption><div><b>{item.name}</b><span>{item.width && item.height ? `${item.width}×${item.height} · ` : ""}{formatBytes(item.sizeBytes)}</span></div><Button appearance="subtle" size="small" icon={<DismissRegular />} aria-label={`从清单移除 ${item.name}`} onClick={() => onRemove(item.id)} /></figcaption></figure>)}</div>
      <div className="intake-zone-actions"><span>{busy ? "正在继续读取…" : `已整理 ${items.length} 张`}</span><Button size="small" onClick={onChooseFiles}>继续添加图片</Button><Button appearance="subtle" size="small" onClick={onChooseFolder}>添加文件夹</Button></div>
    </>}
  </article>;
}

function pointInsideElement(x: number, y: number, element: HTMLElement | null) {
  if (!element) return false;
  const rect = element.getBoundingClientRect();
  return [window.devicePixelRatio || 1, 1].some((scale) => {
    const point = { x: x / scale, y: y / scale };
    return point.x >= rect.left && point.x <= rect.right && point.y >= rect.top && point.y <= rect.bottom;
  });
}
function locateNativeDropTarget(x: number, y: number, reference: HTMLElement | null, generated: HTMLElement | null): IntakeKind | null {
  const scales = [window.devicePixelRatio || 1, 1];
  for (const scale of scales) {
    const point = { x: x / scale, y: y / scale };
    for (const [kind, element] of [["reference", reference], ["generated", generated]] as const) {
      const rect = element?.getBoundingClientRect();
      if (rect && point.x >= rect.left && point.x <= rect.right && point.y >= rect.top && point.y <= rect.bottom) return kind;
    }
  }
  return null;
}

async function inspectBrowserImage(file: File, kind: IntakeKind): Promise<IntakeSourceItem> {
  if (!/^image\/(jpeg|png|webp)$/.test(file.type) && !/\.(jpe?g|png|webp)$/i.test(file.name)) throw new Error("仅接受 JPG、PNG 或 WebP 图片。");
  if (file.size > 100 * 1024 * 1024) throw new Error("单张图片超过 100 MB 安全上限。");
  const bitmap = await createImageBitmap(file);
  if (bitmap.width * bitmap.height > 100_000_000) { bitmap.close(); throw new Error("图片像素总量超过 1 亿安全上限。"); }
  const scale = Math.min(1, 220 / Math.max(bitmap.width, bitmap.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(bitmap.width * scale)); canvas.height = Math.max(1, Math.round(bitmap.height * scale));
  canvas.getContext("2d")?.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  const width = bitmap.width; const height = bitmap.height; bitmap.close();
  return { id: `browser-${file.name}-${file.size}-${file.lastModified}`, name: file.name, sourcePath: file.webkitRelativePath || file.name, sizeBytes: file.size, width, height, targetKind: kind, previewDataUrl: canvas.toDataURL("image/png") };
}

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function pickDefaultVersion(family: FamilyIndex | undefined) {
  if (!family) return "";
  return family.latestDraft ?? family.recommendedVersion ?? family.versions[family.versions.length - 1]?.version ?? "";
}

function normalizeError(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "未知错误";
}
