import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { Button, Spinner } from "@fluentui/react-components";
import { AddRegular, ArrowClockwiseRegular, CheckmarkCircleRegular, CopyRegular, DocumentRegular, SaveRegular } from "@fluentui/react-icons";
import { UnifiedSelect } from "./UnifiedSelect";
import { ResourceThumbnail } from "./CurrentResourceWorkspace";
import {
  baseKey, cleanRecipe, CURRENT_RESOURCES_CHANGED, errorMessage, FRAMING_LABELS, localized,
  ORIENTATION_LABELS, READINESS_LABELS, resourceSummary, resourceTitle,
  type CompositionBase, type CompositionBuild, type CompositionCheck, type CompositionIndex,
  type CompositionRecipe, type CurrentResource,
} from "./currentResourceTypes";
import "./ResourceCompositionWorkspace.css";

type Props = { repositoryPath: string | null; isTauri: boolean; onManageResources: () => void };
const emptyRecipe = (): CompositionRecipe => ({ name: "", base_prompt_id: "MP-ECOM-TOPS-001", base_version: "8.0.0", action_card_ids: [], action_set_ids: [], fit_card_id: "", variation_code: "V01" });
const recipeStateLabel: Record<string, string> = { never_built: "尚未构建", current: "与资源一致", stale: "资源已更新", invalid: "需重新检查" };

export function ResourceCompositionWorkspace({ repositoryPath, isTauri, onManageResources }: Props) {
  const [index, setIndex] = useState<CompositionIndex>({ bases: [], recipes: [] });
  const [resources, setResources] = useState<CurrentResource[]>([]);
  const [recipe, setRecipe] = useState<CompositionRecipe>(emptyRecipe);
  const [savedSignature, setSavedSignature] = useState(() => JSON.stringify(cleanRecipe(emptyRecipe())));
  const [checked, setChecked] = useState<CompositionCheck | null>(null);
  const [result, setResult] = useState<CompositionBuild | null>(null);
  const [resultLanguage, setResultLanguage] = useState<"zh-CN" | "en-US">("zh-CN");
  const [pickerMode, setPickerMode] = useState<"action_card" | "action_set">("action_card");
  const [query, setQuery] = useState("");
  const [orientation, setOrientation] = useState("all");
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const alive = useRef(true);
  const dirty = JSON.stringify(cleanRecipe(recipe)) !== savedSignature;
  const selectedBase = index.bases.find((base) => base.prompt_id === recipe.base_prompt_id && base.version === recipe.base_version);
  const currentSaved = index.recipes.find((item) => item.id === recipe.id);
  const shownResources = resources.filter((item) => item.resource_type === pickerMode && `${item.id} ${resourceTitle(item)} ${resourceSummary(item)}`.toLowerCase().includes(query.toLowerCase()) && (pickerMode !== "action_card" || orientation === "all" || item.facts?.orientation === orientation));
  const selectedPool = useMemo(() => {
    const ids = [...recipe.action_card_ids];
    for (const setId of recipe.action_set_ids) ids.push(...(resources.find((item) => item.id === setId)?.members ?? []));
    return [...new Set(ids)];
  }, [recipe.action_card_ids, recipe.action_set_ids, resources]);

  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  const refresh = useCallback(async () => {
    if (!isTauri || !repositoryPath) { setLoading(false); return; }
    try {
      const [nextIndex, nextResources] = await Promise.all([
        invoke<CompositionIndex>("list_compositions", { repositoryPath }),
        invoke<CurrentResource[]>("list_current_resources", { repositoryPath }),
      ]);
      if (!alive.current) return;
      setIndex(nextIndex); setResources(nextResources);
    } catch (reason) { if (alive.current) setError(errorMessage(reason)); }
    finally { if (alive.current) setLoading(false); }
  }, [isTauri, repositoryPath]);

  useEffect(() => { void refresh(); }, [refresh]);
  useEffect(() => {
    const changed = () => { setChecked(null); setMessage("资源已更新，请重新检查后主动构建。已有完整提示词仍可查看和复制。"); void refresh(); };
    window.addEventListener(CURRENT_RESOURCES_CHANGED, changed);
    let active = true;
    let dispose: (() => void) | undefined;
    if (isTauri) void listen<{ paths: string[] }>("repository-files-changed", ({ payload }) => {
      if (payload.paths.some((path) => path.startsWith("resources/") || path === "config/resource-card-standard.json" || path.startsWith("docs/resource-standards/") || path.startsWith("prompts/") || path.startsWith("schemas/yuancipu/modular-resources/"))) changed();
      else if (payload.paths.some((path) => path.startsWith("compositions/") || path === "registry.json")) void refresh();
    }).then((unlisten) => { if (active) dispose = unlisten; else unlisten(); }).catch(() => { /* Manual refresh is always available. */ });
    return () => { active = false; dispose?.(); window.removeEventListener(CURRENT_RESOURCES_CHANGED, changed); };
  }, [isTauri, refresh]);

  function change(patch: Partial<CompositionRecipe>) {
    setRecipe((current) => ({ ...current, ...patch })); setChecked(null); setError("");
  }
  function selectBase(key: string) {
    const base = index.bases.find((item) => baseKey(item) === key);
    if (base) change({ base_prompt_id: base.prompt_id, base_version: base.version });
  }
  function loadRecipe(item: CompositionRecipe) {
    if (dirty) { setError("当前方案有未保存修改，请先保存或放弃修改后切换。"); return; }
    setRecipe(cleanRecipe(item)); setSavedSignature(JSON.stringify(cleanRecipe(item))); setChecked(null); setResult(null); setError(""); setMessage("");
  }
  function newRecipe() {
    if (dirty) { setError("当前方案有未保存修改，请先保存或放弃修改后新建。"); return; }
    const base = index.bases.find((item) => item.supported);
    setRecipe({ ...emptyRecipe(), base_prompt_id: base?.prompt_id ?? "MP-ECOM-TOPS-001", base_version: base?.version ?? "8.0.0" });
    setSavedSignature(JSON.stringify(cleanRecipe({ ...emptyRecipe(), base_prompt_id: base?.prompt_id ?? "MP-ECOM-TOPS-001", base_version: base?.version ?? "8.0.0" }))); setChecked(null); setResult(null); setError(""); setMessage("");
  }
  function toggleResource(item: CurrentResource, selected: boolean) {
    if (item.resource_type === "action_set") change({ action_set_ids: selected ? [...recipe.action_set_ids, item.id] : recipe.action_set_ids.filter((id) => id !== item.id) });
    else change({ action_card_ids: selected ? [...recipe.action_card_ids, item.id] : recipe.action_card_ids.filter((id) => id !== item.id) });
  }

  async function saveRecipe() {
    if (!repositoryPath) return;
    setBusy("save"); setError("");
    try {
      const saved = await invoke<CompositionRecipe>("save_composition", { repositoryPath, recipe: cleanRecipe(recipe) });
      if (!alive.current) return;
      setRecipe(cleanRecipe(saved)); setSavedSignature(JSON.stringify(cleanRecipe(saved))); setMessage("组合方案已保存，尚未生成新的融合版。");
      await refresh();
    } catch (reason) { if (alive.current) setError(errorMessage(reason)); }
    finally { if (alive.current) setBusy(null); }
  }

  async function checkAndBuild(build: boolean) {
    if (!repositoryPath) return;
    setBusy("check"); setError(""); setMessage(""); setChecked(null);
    try {
      const candidate = cleanRecipe(recipe);
      const report = await invoke<CompositionCheck>("check_composition", { repositoryPath, recipe: candidate });
      if (!alive.current) return;
      setChecked(report);
      if (!build || !report.valid) return;
      setBusy("build");
      const built = await invoke<CompositionBuild>("build_composition", { repositoryPath, recipe: candidate });
      if (!alive.current) return;
      setResult(built); setResultLanguage("zh-CN");
      const updatedRecipe = cleanRecipe(built.recipe ?? { ...candidate, id: built.recipe_id });
      setRecipe(updatedRecipe); setSavedSignature(JSON.stringify(updatedRecipe));
      setMessage(`双语融合草稿已构建：${built.prompt_id}@${built.version}。`);
      await refresh();
    } catch (reason) { if (alive.current) setError(errorMessage(reason)); }
    finally { if (alive.current) setBusy(null); }
  }

  async function viewArtifact(item: CompositionRecipe) {
    if (!repositoryPath || !item.id) return;
    setBusy("read"); setError("");
    try {
      type Artifact = { prompt_id: string; version: string; text: string; body?: string; path: string; stable_reference: string };
      const [zh, en] = await Promise.all([
        invoke<Artifact>("read_composition_artifact", { repositoryPath, recipeId: item.id, language: "zh-CN" }),
        invoke<Artifact>("read_composition_artifact", { repositoryPath, recipeId: item.id, language: "en-US" }),
      ]);
      if (!alive.current) return;
      setResult({ recipe_id: item.id, prompt_id: zh.prompt_id, version: zh.version, text_zh: zh.text ?? zh.body ?? "", text_en: en.text ?? en.body ?? "", path: zh.path, prompt_references: [zh.stable_reference, en.stable_reference], report: null });
      setMessage("已读取现有完整提示词。查看和复制不需要重新构建历史依赖。");
    } catch (reason) { if (alive.current) setError(errorMessage(reason)); }
    finally { if (alive.current) setBusy(null); }
  }

  async function copyOutput() {
    if (!result) return;
    const text = resultLanguage === "zh-CN" ? result.text_zh : result.text_en;
    try {
      if (isTauri) await writeText(text); else await navigator.clipboard.writeText(text);
      setMessage(`已复制 ${result.prompt_id}@${result.version}#${resultLanguage} 完整提示词。`);
    } catch (reason) { setError(`复制失败：${errorMessage(reason)}`); }
  }

  const canCheck = isTauri && Boolean(repositoryPath) && Boolean(selectedBase?.supported) && recipe.name.trim().length > 0 && Boolean(recipe.fit_card_id) && selectedPool.length > 0;
  return <section className="rc-workspace" aria-label="组合与融合工作台">
    <div className="rc-intro"><div><h2>从资源组合到双语融合草稿</h2><p>所选动作替换基础版本的原候选池。每批从池中取适用的九张，覆盖不足时补选资源。</p></div><Button onClick={onManageResources}>管理资源卡库</Button></div>
    {!isTauri && <p className="rc-notice">请在桌面软件连接仓库后选择真实资源并构建。</p>}
    <section className="rc-recipes" aria-label="已保存的组合方案"><header><h3>组合方案</h3><div><Button icon={<ArrowClockwiseRegular />} aria-label="刷新组合方案" size="small" disabled={Boolean(busy)} onClick={() => { setChecked(null); void refresh(); }}>刷新</Button><Button icon={<AddRegular />} aria-label="新建组合方案" size="small" disabled={Boolean(busy)} onClick={newRecipe}>新建方案</Button></div></header>{index.recipes.length > 0 ? <div className="rc-recipe-list">{index.recipes.map((item) => <button key={item.id} type="button" disabled={Boolean(busy)} className={recipe.id === item.id ? "rc-recipe selected" : "rc-recipe"} onClick={() => loadRecipe(item)}><strong>{item.name}</strong><span>{item.base_prompt_id}@{item.base_version}</span><em className={`rc-badge ${item.stale ? "needs_update" : "ready"}`}>{recipeStateLabel[item.status ?? "never_built"] ?? "需重新检查"}</em>{item.last_build && <small>成品 {item.last_build.version}</small>}</button>)}</div> : <p>尚无已保存方案。选择基础版本和资源后可以保存。</p>}</section>
    {loading && <div className="rc-empty"><Spinner label="正在读取资源与组合接口…" /></div>}
    <fieldset className="rc-composition-form" disabled={Boolean(busy)}>
      <section className="rc-composition-step"><header><span className="rc-step-number">1</span><div><h3>基础版本与组合名称</h3><p>按基础版本声明的资源接口检查兼容性。每次生成读取所选卡片和动作集的当前内容。</p></div></header><div className="rc-field-row"><label><span>基础元提示词</span><UnifiedSelect aria-label="组合基础元提示词版本" value={`${recipe.base_prompt_id}@${recipe.base_version}`} disabled={Boolean(busy) || !index.bases.length} onChange={(event) => selectBase(event.target.value)}>{!index.bases.length && <option value="MP-ECOM-TOPS-001@8.0.0">MP-ECOM-TOPS-001@8.0.0</option>}{index.bases.map((base: CompositionBase) => <option key={baseKey(base)} value={baseKey(base)} title={base.unsupported_reason}>{baseKey(base)}{!base.supported ? " · 接口不支持" : ""}</option>)}</UnifiedSelect></label><label><span>组合名称</span><input aria-label="组合名称" value={recipe.name} placeholder="例如：上衣日常动作候选池" maxLength={160} onChange={(event) => change({ name: event.target.value })} /></label></div>{selectedBase && <p className="rc-muted">{localized(selectedBase.title)}{!selectedBase.supported && ` · ${selectedBase.unsupported_reason ?? "该版本未声明可用的资源接口，请选择受支持的基础版本。"}`}</p>}</section>
      <section className="rc-composition-step"><header><span className="rc-step-number">2</span><div><h3>选择动作候选池</h3><p>直接选择的卡保持原名单；动作集采用下次主动构建时的最新成员和顺序。重复成员只计一次。</p></div></header><div className="rc-toolbar"><div className="rc-type-tabs"><Button appearance={pickerMode === "action_card" ? "primary" : "subtle"} onClick={() => setPickerMode("action_card")}>勾选动作卡</Button><Button appearance={pickerMode === "action_set" ? "primary" : "subtle"} onClick={() => setPickerMode("action_set")}>选择动作集</Button></div><input className="rc-search" type="search" aria-label="搜索组合可用资源" value={query} onChange={(event) => setQuery(event.target.value)} placeholder="搜索 ID、名称或动作事实" />{pickerMode === "action_card" && <UnifiedSelect value={orientation} aria-label="按身体朝向筛选组合动作" disabled={Boolean(busy)} onChange={(event) => setOrientation(event.target.value)}><option value="all">全部朝向</option>{Object.entries(ORIENTATION_LABELS).map(([value, label]) => <option key={value} value={value}>{label}</option>)}</UnifiedSelect>}</div>
        <div className="rc-pool-summary"><strong>候选池 {selectedPool.length} 张</strong><span>直接勾选 {recipe.action_card_ids.length} 张 · 动作集 {recipe.action_set_ids.length} 个</span><Button size="small" appearance="subtle" disabled={selectedPool.length === 0} onClick={() => change({ action_card_ids: [], action_set_ids: [] })}>清空选择</Button></div>
        {(recipe.action_card_ids.length > 0 || recipe.action_set_ids.length > 0) && <div className="rc-selected-chips">{[...recipe.action_card_ids, ...recipe.action_set_ids].map((id) => <button key={id} type="button" title="移除选择" aria-label={`移除 ${id}`} onClick={() => change({ action_card_ids: recipe.action_card_ids.filter((value) => value !== id), action_set_ids: recipe.action_set_ids.filter((value) => value !== id) })}>{id}<span aria-hidden="true">×</span></button>)}</div>}
        <div className="rc-composition-picker">{shownResources.map((item) => {
          const selected = (item.resource_type === "action_set" ? recipe.action_set_ids : recipe.action_card_ids).includes(item.id);
          return <article key={item.id} className={selected ? "rc-pick-card selected" : "rc-pick-card"}><label><input type="checkbox" checked={selected} onChange={(event) => toggleResource(item, event.target.checked)} /><span><strong>{resourceTitle(item)}</strong><code>{item.id}</code></span><span className={`rc-badge ${item.readiness}`}>{READINESS_LABELS[item.readiness]}</span></label><ResourceThumbnail resource={item} repositoryPath={repositoryPath} isTauri={isTauri} />{item.facts && <small>{FRAMING_LABELS[item.facts.native_framing ?? "complete_pose"]} · {ORIENTATION_LABELS[item.facts.orientation]}</small>}<p>{resourceSummary(item) || "需要整理动作事实"}</p>{item.resource_type === "action_set" && <details><summary>查看 {item.members?.length ?? 0} 个成员</summary><p className="rc-member-ids">{item.members?.join(" → ")}</p></details>}</article>;
        })}</div>{shownResources.length === 0 && <p className="rc-muted">没有符合条件的资源。可先到“资源卡库”新增或整理卡片。</p>}
      </section>
      <section className="rc-composition-step"><header><span className="rc-step-number">3</span><div><h3>版型与批次</h3><p>版型仅控制衣长、肩部、袖管和衣身松量；图2商品设计结构继续优先。</p></div></header><div className="rc-field-row"><label><span>版型卡</span><UnifiedSelect value={recipe.fit_card_id} aria-label="组合版型卡" disabled={Boolean(busy)} onChange={(event) => change({ fit_card_id: event.target.value })}><option value="">请选择版型卡</option>{resources.filter((item) => item.resource_type === "fit_card").map((item) => <option key={item.id} value={item.id}>{resourceTitle(item)} · {READINESS_LABELS[item.readiness]}</option>)}</UnifiedSelect></label><label><span>变化码</span><UnifiedSelect value={recipe.variation_code} aria-label="组合变化码" disabled={Boolean(busy)} onChange={(event) => change({ variation_code: event.target.value })}>{Array.from({ length: 28 }, (_, index) => `V${String(index + 1).padStart(2, "0")}`).map((value) => <option value={value} key={value}>{value}</option>)}</UnifiedSelect></label></div><p className="rc-muted">按适用服装范围选择版型卡；参考图只提供版型事实。搭配卡接口预留，图3仍按基础输入契约负责穿搭。</p></section>
    </fieldset>
    {currentSaved?.stale && <section className="rc-check-panel warning"><h3>资源已更新，待重新检查／构建</h3><ul>{(currentSaved.changes?.length ? currentSaved.changes : ["当前资源或动作集成员与上次构建不同。"]).map((item, i) => <li key={i}>{item}</li>)}</ul><p>原成品保持可用；主动构建才会更新融合草稿。</p></section>}
    <div className="rc-build-actions"><div><Button icon={<SaveRegular />} aria-label="保存组合方案" disabled={!isTauri || !recipe.name.trim() || Boolean(busy)} onClick={() => void saveRecipe()}>保存组合方案</Button><span>{recipe.id ? `${recipe.id}${dirty ? " · 有未保存修改" : ""}` : "新方案"}</span>{dirty && <Button size="small" appearance="subtle" disabled={Boolean(busy)} onClick={() => { const original = currentSaved ? cleanRecipe(currentSaved) : emptyRecipe(); setRecipe(original); setSavedSignature(JSON.stringify(cleanRecipe(original))); setChecked(null); setError(""); }}>放弃方案修改</Button>}</div><div><Button icon={<CheckmarkCircleRegular />} aria-label="检查资源兼容性" disabled={!canCheck || Boolean(busy)} onClick={() => void checkAndBuild(false)}>{busy === "check" ? "正在检查…" : "检查资源兼容性"}</Button><Button appearance="primary" disabled={!canCheck || Boolean(busy)} onClick={() => void checkAndBuild(true)}>{busy === "build" ? "正在构建双语草稿…" : currentSaved?.last_build ? "重新检查并构建" : "检查并生成融合草稿"}</Button></div></div>
    {busy && <p className="rc-notice" role="status">{busy === "build" ? "正在生成、校验并登记双语融合草稿，请等待构建结果。" : busy === "check" ? "正在检查所选资源与九机位覆盖…" : busy === "read" ? "正在读取现有完整提示词…" : "正在保存组合方案…"}</p>}
    {error && <p className="rc-error" role="alert">{error}</p>}{message && <p className="rc-notice" role="status">{message}</p>}
    {checked && <section className={`rc-check-panel ${checked.valid ? "success" : "warning"}`} aria-label="资源兼容检查结果"><h3>{checked.valid ? "兼容检查通过" : "请先解决以下问题"}</h3><p>展开候选池 {checked.expanded_ids?.length ?? 0} 张；每批选用九张，未选动作不会自动加入。</p>{checked.errors?.length > 0 && <ul>{checked.errors.map((item, i) => <li key={i}>{item}</li>)}</ul>}{checked.warnings?.length > 0 && <details open><summary>使用条件与提示</summary><ul>{checked.warnings.map((item, i) => <li key={i}>{item}</li>)}</ul></details>}{checked.changes?.length > 0 && <details open><summary>与上次构建的变化</summary><ul>{checked.changes.map((item, i) => <li key={i}>{item}</li>)}</ul></details>}</section>}
    {currentSaved?.last_build && <section className="rc-existing-artifact"><div><h3>已有完整提示词</h3><p>{currentSaved.last_build.prompt_id}@{currentSaved.last_build.version}</p></div><Button icon={<DocumentRegular />} aria-label="查看已构建文本" disabled={Boolean(busy)} onClick={() => void viewArtifact(currentSaved)}>查看已构建文本</Button></section>}
    {result && <section className="rc-build-result" aria-label="融合草稿完整提示词"><header><div><h3>完整融合提示词</h3><code>{result.prompt_id}@{result.version}#{resultLanguage}</code></div><div><UnifiedSelect value={resultLanguage} aria-label="融合提示词语言" onChange={(event) => setResultLanguage(event.target.value as "zh-CN" | "en-US")}><option value="zh-CN">中文母版</option><option value="en-US">English</option></UnifiedSelect><Button appearance="primary" icon={<CopyRegular />} aria-label="复制完整提示词" onClick={() => void copyOutput()}>复制完整提示词</Button></div></header><textarea readOnly aria-label="完整融合提示词正文" value={resultLanguage === "zh-CN" ? result.text_zh : result.text_en} /><footer>{result.path}</footer></section>}
    <p className="rc-footer-note">未发布且未关联评估 Run 的融合草稿可以主动原地重建；已有发布或评估关联时会创建新草稿。资源更新不会自动改写成品。</p>
  </section>;
}
