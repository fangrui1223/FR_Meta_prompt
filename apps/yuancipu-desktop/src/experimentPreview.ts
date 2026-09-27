/** Explicit development-only browser demonstration. Never imported by the desktop command path. */
import type { FamilyIndex } from "./App";
import { currentExperimentRevision, emptyIteration, type Experiment, type ExperimentCandidate, type ExperimentImage, type ExperimentJob, type ExperimentRole } from "./experimentTypes";

const items = new Map<string, Experiment>();
const jobs = new Map<string, ExperimentJob>();
const candidates = new Map<string, ExperimentCandidate>();
const roles: ExperimentRole[] = [{ id: "identity", label: "人物身份" }, { id: "product", label: "商品" }, { id: "style", label: "摄影风格" }, { id: "styling", label: "造型" }, { id: "other", label: "其他参考" }];
let serial = 0;
const id = (prefix: string) => `${prefix}-PREVIEW-${++serial}`;
const now = () => new Date().toISOString();
const copy = <T,>(value: T): T => structuredClone(value);

function makeExperiment(promptId: string, baseVersion: string, title: string): Experiment {
  const revisionId = id("REV");
  return { schemaVersion: 1, id: id("EXP"), promptId, baseVersion, title: title || "服装效果优化 · 界面演示", status: "active", revision: 1, currentRevisionId: revisionId, activeReferenceGroupId: null, createdAt: now(), updatedAt: now(), revisions: [{ id: revisionId, createdAt: now(), draft: { "zh-CN": "# 服装效果试验（演示）\n\n保持商品外观与人物身份，使用自然柔和的光线。完整保留衣物结构，避免过度修饰。\n\n这段文字只用于浏览器界面演示，不是仓库中的真实提示词。", "en-US": "# Garment experiment (demo)\n\nPreserve garment details and identity. Use soft, natural light.\n\nThis is browser demonstration content, not a repository prompt." }, resourceBound: false, ruleSources: null, reason: "从基础版本开始" }], referenceGroups: [], batches: [], rating: null, feedback: "", iterationRecord: emptyIteration(), messages: [], archive: { status: "none" } };
}

function illustration(color: string, label: string) {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="400" height="520" viewBox="0 0 400 520"><rect width="400" height="520" fill="#e8e6e2"/><rect y="390" width="400" height="130" fill="#d5d0c9"/><ellipse cx="200" cy="458" rx="100" ry="16" fill="#bdb8b1"/><path d="M157 103L108 134 66 264 108 278 146 202 140 365 260 365 254 202 292 278 334 264 292 134 243 103 223 129 177 129Z" fill="${color}"/><path d="M176 129Q200 151 224 129M161 340H239" fill="none" stroke="#ffffff" stroke-opacity=".38" stroke-width="4"/><path d="M148 365L143 452H192L200 390 208 452H257L252 365Z" fill="#706966"/><text x="200" y="494" fill="#69635f" text-anchor="middle" font-family="sans-serif" font-size="18">${label}</text></svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

export async function experimentPreviewCommand(namespace: string, action: string, payload: Record<string, unknown>, families: FamilyIndex[]): Promise<unknown> {
  if (!import.meta.env.DEV || !new URLSearchParams(window.location.search).has("repository-preview")) throw new Error("演示数据仅允许在明确的开发预览中使用。");
  if (!items.size && families.length) {
    const first = makeExperiment(families[0].promptId, families[0].latestDraft ?? families[0].versions[0]?.version ?? "1.0.0", "服装细节与光线 · 演示试验");
    if (new URLSearchParams(window.location.search).has("preview-resource")) {
      first.revisions[0].resourceBound = true;
      first.revisions[0].ruleSources = { "zh-CN": { "base.md": "保持服装与人物身份，使用柔和光线。" }, "en-US": { "base.md": "Preserve garments and identity. Use soft light." } };
      first.revisions[0].resourceFingerprint = "preview-resource-original";
    }
    const group = { id: id("REF"), title: "原始参考", images: [{ id: id("IMG"), path: illustration("#8887b0", "REFERENCE"), originalName: "商品参考.png", sha256: "preview", width: 400, height: 520, role: "product" }] };
    first.referenceGroups.push(group); first.activeReferenceGroupId = group.id;
    first.batches.push({ id: id("BATCH"), title: "第一轮测试", revisionId: first.currentRevisionId, referenceGroupId: group.id, createdAt: now(), images: ["#8f8eac", "#b49fa2", "#899b91"].map((color, index) => ({ id: id("IMG"), path: illustration(color, `TEST ${index + 1}`), originalName: `测试结果-${index + 1}.png`, sha256: "preview", width: 400, height: 520, shot: "同一镜头" })) });
    first.feedback = "多数结果的光线更柔和，袖口结构还需要再观察。";
    first.iterationRecord = { reason: "检查不同光线下的商品细节", actualChanges: [], confirmedImprovements: [], remainingIssues: ["袖口与衣摆结构待验证"] };
    items.set(first.id, first);
  }
  const current = payload.id ? items.get(String(payload.id)) : undefined;
  const requireCurrent = () => { if (!current) throw new Error("试验不存在。"); if (payload.expectedRevision !== undefined && payload.expectedRevision !== current.revision) throw new Error("conflict：演示试验已变化。"); return current; };
  const save = (value: Experiment) => { value.revision++; value.updatedAt = now(); items.set(value.id, value); return copy(value); };
  if (namespace === "experiment_archive_command") {
    if (action === "overview") return { experiments: copy([...items.values()]), pendingRuns: [], technicalChanges: [{ id: "preview-cache", title: "可再生成的演示缓存", status: "technical", path: "演示维护信息", fileCount: 12, actions: [] }], otherChanges: [] };
    const value = requireCurrent();
    if (action === "fork_pending") {
      if (value.archive.status !== "pending") throw new Error("只有待完成的保留记录可以复制恢复。");
      if (value.archive.supersededBy) return copy(items.get(value.archive.supersededBy));
      const next = { ...copy(value), id: id("EXP"), title: value.title + " · 继续试验", revision: 1, status: "active" as const, archive: { status: "none" as const }, activeJobId: null, pendingCandidateId: null };
      value.archive.supersededBy = next.id; value.archive.resolution = "forked"; value.status = "ended"; save(value);
      return save(next);
    }
    if (action !== "retain" && action !== "retry") throw new Error(`演示未实现操作 ${action}`);
    if (value.archive.supersededBy) throw new Error("这次未完成保留已派生为新的可编辑试验，请打开继续处理的试验。");
    if (action === "retain" && new URLSearchParams(window.location.search).has("preview-archive-pending")) {
      value.archive = { status: "pending", error: "演示历史写入失败：这是恢复入口的界面验收状态，并未执行 Git。" }; return save(value);
    }
    value.archive = { status: "complete", id: value.id, primaryReference: `${value.promptId}@${value.baseVersion}#zh-CN`, commit: "preview-no-git-commit", path: "浏览器演示，没有正式归档" }; value.status = "retained"; return save(value);
  }
  if (namespace === "experiment_ai_command") {
    if (action === "chat_poll") { const job = jobs.get(String(payload.jobId)); if (!job) throw new Error("找不到演示任务。"); return copy(job); }
    if (action === "chat_cancel") { const job = jobs.get(String(payload.jobId)); if (!job) throw new Error("找不到演示任务。"); job.status = "cancelled"; return copy(job); }
    if (action === "read_candidate") { const value = candidates.get(String(payload.candidateId)); if (!value) throw new Error("找不到演示候选。"); return copy(value); }
    const value = requireCurrent(); const revision = currentExperimentRevision(value);
    if (action === "candidate_apply") {
      const candidate = candidates.get(String(payload.candidateId)); if (!candidate || candidate.baseRevisionId !== value.currentRevisionId) throw new Error("候选已经过期，当前稿未改变。");
      const next = { ...copy(revision), id: id("REV"), createdAt: now(), draft: candidate.draft, reason: "演示优化：" + candidate.confirmedDirection };
      value.revisions.push(next); value.currentRevisionId = next.id; value.pendingCandidateId = null;
      value.iterationRecord.actualChanges = candidate.actualChanges; value.iterationRecord.remainingIssues = candidate.remainingIssues;
      return save(value);
    }
    const kind = action === "chat_confirm" ? "candidate" : "discussion";
    const job: ExperimentJob = { jobId: id("JOB"), kind, status: "running", progress: "模拟任务处理中，不调用真实 AI", context: { revisionId: value.currentRevisionId, imageIds: (payload.imageIds ?? []) as string[], imageCount: ((payload.imageIds ?? []) as string[]).length } };
    value.messages.push({ id: id("MSG"), role: "user", content: String(payload.message ?? payload.direction), createdAt: now() }); value.activeJobId = job.jobId; save(value); jobs.set(job.jobId, job);
    window.setTimeout(() => {
      if (job.status !== "running") return;
      job.status = "complete"; job.progress = "模拟完成，仅用于界面验收"; value.activeJobId = null;
      if (kind === "discussion") value.messages.push({ id: id("MSG"), role: "assistant", content: "【界面演示响应，并未调用 AI】建议先明确最需要改善的一个问题，再对同一组参考做复测。请把确定的方向填入下方；确认前不会修改试稿。", createdAt: now() });
      else {
        const candidate: ExperimentCandidate = { id: id("CANDIDATE"), kind: "candidate", experimentId: value.id, confirmedDirection: String(payload.direction), inputFingerprint: "preview", baseRevisionId: revision.id, draft: { "zh-CN": revision.draft["zh-CN"] + "\n\n演示修改目标：" + String(payload.direction), "en-US": revision.draft["en-US"] + "\n\nDemo refinement: preserve the confirmed test direction." }, ruleSources: null, summary: "演示候选：将确认方向追加到试稿，等待测试。", actualChanges: ["记录确认的测试方向（演示）"], remainingIssues: ["优化效果待测试"], createdAt: now(), status: "ready" };
        candidates.set(candidate.id, candidate); value.pendingCandidateId = candidate.id; job.candidateId = candidate.id;
      }
      save(value); job.experimentRevision = value.revision;
    }, 900);
    return copy(job);
  }
  if (action === "list") return { experiments: copy([...items.values()]) };
  if (action === "list_roles") return { roles: copy(roles) };
  if (action === "save_role") { const label = String(payload.label).trim(); if (!roles.some((role) => role.label === label)) roles.push({ id: id("role"), label }); return { roles: copy(roles) }; }
  if (action === "create") { const value = makeExperiment(String(payload.promptId), String(payload.baseVersion), String(payload.title ?? "")); items.set(value.id, value); return copy(value); }
  const value = requireCurrent();
  if (action === "read") return copy(value);
  if (action === "save" || action === "restore_revision") {
    const previous = action === "restore_revision" ? value.revisions.find((revision) => revision.id === payload.revisionId)! : currentExperimentRevision(value);
    const next = { ...copy(previous), id: id("REV"), createdAt: now(), reason: String(payload.reason ?? "恢复历史稿"), ...(payload.draft ? { draft: payload.draft as typeof previous.draft } : {}), ...(payload.ruleSources ? { ruleSources: payload.ruleSources as typeof previous.ruleSources } : {}) };
    if (payload.ruleSources && next.ruleSources) {
      next.draft = { "zh-CN": Object.values(next.ruleSources["zh-CN"]).join("\n\n") + "\n\n【演示】由当前绑定资源重新生成。", "en-US": Object.values(next.ruleSources["en-US"]).join("\n\n") + "\n\n[Demo] Rebuilt from current bound resources." };
      next.resourceFingerprint = "preview-resource-current";
    }
    value.revisions.push(next); value.currentRevisionId = next.id;
  } else if (action === "set_status") value.status = payload.status as Experiment["status"];
  else if (action === "rate") { value.rating = payload.rating as Experiment["rating"]; value.feedback = String(payload.feedback ?? ""); if (payload.iterationRecord) value.iterationRecord = payload.iterationRecord as Experiment["iterationRecord"]; }
  else if (action === "new_reference_group") { const source = value.referenceGroups.find((group) => group.id === payload.cloneFromId); const group = { id: id("REF"), title: String(payload.title), images: source ? copy(source.images).map((image) => ({ ...image, id: id("IMG") })) : [] }; value.referenceGroups.push(group); value.activeReferenceGroupId = group.id; }
  else if (action === "new_batch") value.batches.push({ id: id("BATCH"), title: String(payload.title), revisionId: String(payload.revisionId), referenceGroupId: payload.referenceGroupId ? String(payload.referenceGroupId) : null, createdAt: now(), images: [] });
  else if (action === "update_batch") { const batch = value.batches.find((item) => item.id === payload.batchId)!; for (const key of ["title", "platform", "model", "executedPrompt"] as const) if (payload[key] !== undefined) batch[key] = String(payload[key]); }
  else if (action === "import_images") {
    const container = payload.kind === "reference" ? value.referenceGroups.find((group) => group.id === payload.groupId)! : value.batches.find((batch) => batch.id === payload.batchId)!;
    const accepted: string[] = []; const rejected: Array<{ name: string; error: string }> = [];
    for (const source of payload.sources as Array<{ name: string; dataUrl: string }>) {
      if (!/^data:image\/(png|jpe?g|webp);/i.test(source.dataUrl)) { rejected.push({ name: source.name, error: "演示仅支持 PNG/JPG/WebP 图片。" }); continue; }
      const image: ExperimentImage = { id: id("IMG"), path: source.dataUrl, originalName: source.name, sha256: "preview", width: 0, height: 0, ...(payload.kind === "reference" ? { role: "other" } : {}) }; container.images.push(image); accepted.push(image.id);
    }
    return { experiment: save(value), accepted, rejected };
  } else if (action === "update_images") {
    const container = payload.kind === "reference" ? value.referenceGroups.find((group) => group.id === payload.groupId)! : value.batches.find((batch) => batch.id === payload.batchId)!;
    container.images = (payload.images as Array<Partial<ExperimentImage> & { id: string }>).map((patch) => ({ ...container.images.find((image) => image.id === patch.id)!, ...patch }));
  } else if (action === "move_images") {
    const source = value.batches.find((batch) => batch.id === payload.sourceBatchId)!; const target = value.batches.find((batch) => batch.id === payload.targetBatchId)!; const ids = payload.imageIds as string[];
    target.images.push(...source.images.filter((image) => ids.includes(image.id))); source.images = source.images.filter((image) => !ids.includes(image.id));
  } else throw new Error(`演示未实现操作 ${action}`);
  return save(value);
}
