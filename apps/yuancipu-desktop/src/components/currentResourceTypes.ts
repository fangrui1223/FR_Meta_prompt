export type Bilingual = { "zh-CN": string; "en-US": string };
export const COMPANION_TROUSER_FIELDS = [
  ["applicability", "裤装适用范围"], ["leg_volume", "裤管宽度与容量"],
  ["hem_landmark", "裤脚与鞋地关系"], ["structural_constraints", "裤装结构边界"],
  ["evidence_scope", "裤装目标依据"],
] as const;
export type CompanionTrousers = Record<typeof COMPANION_TROUSER_FIELDS[number][0], Bilingual>;
export function emptyCompanionTrousers(): CompanionTrousers {
  return Object.fromEntries(COMPANION_TROUSER_FIELDS.map(([key]) => [key, { "zh-CN": "", "en-US": "" }])) as CompanionTrousers;
}
export type CurrentResourceType = "action_card" | "action_set" | "fit_card";
export type ActionFacts = {
  native_framing?: string;
  pose_summary?: Bilingual;
  lower_body?: Bilingual;
  body_tension?: Bilingual;
  orientation: string;
  visible_extent?: Bilingual;
  torso_balance: Bilingual;
  limbs_contacts: Bilingual;
  head_gaze: Bilingual;
  expression: Bilingual;
  hair_dynamics: Bilingual;
  physical_requirements: Bilingual;
  occlusion_risks: Bilingual;
};
export type ActionFlags = Record<"locomotion" | "hair_touch" | "two_hand_waist_or_hip" | "requires_pockets" | "requires_support" | "requires_prop", boolean | null>;
export type CurrentResource = {
  schema_version: number;
  id: string;
  resource_type: CurrentResourceType;
  revision: number;
  content_hash: string;
  title: Bilingual;
  origin_reference?: string | null;
  readiness: "ready" | "needs_information" | "needs_update";
  unknowns: string[];
  update_summary?: string | Bilingual;
  source_asset_references: string[];
  creation_input?: string;
  completion_notes?: Bilingual;
  archived?: boolean;
  source_review_required?: boolean;
  facts?: ActionFacts;
  flags?: ActionFlags;
  members?: string[];
  strategy?: string;
  fit?: {
    features?: Record<string, Bilingual>;
    companion_trousers?: CompanionTrousers;
    structural_constraints?: Bilingual;
    applicable_categories?: string[];
    applicability?: Bilingual;
    evidence_scope?: Bilingual;
    notes?: Bilingual;
    kind?: string;
    [key: string]: unknown;
  };
  thumbnail_path?: string | null;
  undo_available?: boolean;
  legacy_input?: unknown;
  [key: string]: unknown;
};
export type CurrentResourceUsage = { id: string; revision: number; content_hash: string; usage_hash: string; compositions: Array<{ id: string; name: string }>; action_sets: Array<{ id: string; title: string | Bilingual }> };
export type ResourceCardStandard = { standard_id: string; revision: number; resource_format: number; title: string | Bilingual; specification_hash: string; schema_hash: string; content_hash: string };
export function standardLabel(standard: ResourceCardStandard): string { return `${localized(standard.title) || "资源卡维护规范"} · 修订 ${standard.revision}`; }
export type CompositionBase = { prompt_id: string; version: string; title: string | Bilingual; supported: boolean; unsupported_reason?: string };
export type CompositionRecipe = {
  id?: string;
  revision?: number;
  name: string;
  base_prompt_id: string;
  base_version: string;
  action_card_ids: string[];
  action_set_ids: string[];
  fit_card_id: string;
  variation_code: string;
  stale?: boolean;
  status?: string;
  changes?: string[];
  last_build?: { prompt_id: string; version: string; path: string; fingerprint?: string };
};
export type CompositionIndex = { bases: CompositionBase[]; recipes: CompositionRecipe[] };
export type CompositionCheck = {
  valid: boolean;
  errors: string[];
  warnings: string[];
  fingerprint: string;
  expanded_ids: string[];
  changes: string[];
  preview_selection?: unknown;
};
export type CompositionBuild = {
  recipe_id: string;
  prompt_id: string;
  version: string;
  prompt_references: string[];
  text_zh: string;
  text_en: string;
  path: string;
  report: unknown;
  recipe?: CompositionRecipe;
};
export type UpdateItem = { id: string; status: "queued" | "running" | "validating" | "updated" | "unchanged" | "needs_information" | "failed" | "conflict" | "cancelled"; message?: string };
export type UpdateJob = { job_id: string; standard_id?: string; standard_revision?: number; standard_hash?: string; base_prompt_id?: string; base_version?: string; resource_format?: number; status: "queued" | "running" | "completed" | "cancelled"; items: UpdateItem[] };

export const CURRENT_RESOURCES_CHANGED = "yuancipu-current-resources-changed";
export const RESOURCE_TYPES: Array<{ value: CurrentResourceType; label: string }> = [
  { value: "action_card", label: "动作卡" }, { value: "action_set", label: "动作集" }, { value: "fit_card", label: "版型卡" },
];
export const LEGACY_FACT_FIELDS: Array<{ key: Exclude<keyof ActionFacts, "native_framing" | "orientation">; label: string; hint: string }> = [
  { key: "visible_extent", label: "原始可见范围", hint: "只记参考图实际可见的身体部位；看不到的腿脚记录未知。" },
  { key: "torso_balance", label: "躯干与重心", hint: "身体倾斜、肩胯与承重关系；不推测精确角度。" },
  { key: "limbs_contacts", label: "四肢与接触", hint: "左右手位置、接触对象及可见腿部关系；不固定道具款式。" },
  { key: "head_gaze", label: "头部与视线", hint: "头相对躯干的转向、俯仰、侧倾和视线目标。" },
  { key: "expression", label: "表情", hint: "保留这套完整动作自己的表情。" },
  { key: "hair_dynamics", label: "头发动态", hint: "只描述飘动、垂落、手与肩的关系，不复制静态发型。" },
  { key: "physical_requirements", label: "必要物理条件", hint: "保留支撑面、移动空间、真实口袋与道具持握条件；去掉场景偏好。" },
  { key: "occlusion_risks", label: "遮挡风险", hint: "记录可能遮住领口、胸前、口袋等的动作因素。" },
];
export const FACT_FIELDS: typeof LEGACY_FACT_FIELDS = [
  { key: "pose_summary", label: "整体姿态", hint: "先写整个人的动作趋势和表现状态，保留原图个性。" },
  { key: "torso_balance", label: "躯干与重心", hint: "承重点、肩胸骨盆错位和重量下沉方向；不要自动站正。" },
  { key: "lower_body", label: "固定下半身", hint: "完整写清骨盆、承重腿、放松腿、膝踝脚位与接地；制卡时选定一套。" },
  { key: "body_tension", label: "承重与松紧", hint: "哪些部位承担重量，哪些部位松弛垂落；不要均匀用力。" },
  ...LEGACY_FACT_FIELDS.filter(({ key }) => !["visible_extent", "torso_balance"].includes(key)).map(field => field.key === "limbs_contacts" ? { ...field, hint: "左右以人物自身为准；手臂、手指与接触点共同服从整体姿态。" } : field),
];
export function factFields(resource: CurrentResource) { return resource.schema_version === 3 ? FACT_FIELDS : LEGACY_FACT_FIELDS; }
export const FLAG_FIELDS: Array<{ key: keyof ActionFlags; label: string }> = [
  { key: "locomotion", label: "移动动作" }, { key: "hair_touch", label: "触碰头发" },
  { key: "two_hand_waist_or_hip", label: "双手扶腰／胯" }, { key: "requires_pockets", label: "需要真实口袋" },
  { key: "requires_support", label: "需要支撑面" }, { key: "requires_prop", label: "需要持握道具" },
];
export const FRAMING_LABELS: Record<string, string> = { complete_pose: "完整动作", half_body: "半身", knee_up: "膝上", full_body: "全身", seven_eighths: "七八分身", unknown: "未知／待补充" };
export const ORIENTATION_LABELS: Record<string, string> = { front: "正面", front_three_quarter: "正面四分之三", side: "侧面", back_three_quarter: "背面四分之三", back: "背面", unknown: "未知／待补充" };
export const READINESS_LABELS: Record<string, string> = { ready: "可用", needs_information: "待补充", needs_update: "待更新" };
export const UPDATE_STATUS_LABELS: Record<UpdateItem["status"], string> = { queued: "排队中", running: "Codex 正在整理", validating: "校验中", updated: "已更新", unchanged: "无需更新", needs_information: "缺少信息", failed: "更新失败", conflict: "内容已变化", cancelled: "已取消" };
export function localized(value: string | Bilingual | undefined, language: keyof Bilingual = "zh-CN"): string {
  return typeof value === "string" ? value : value?.[language] ?? "";
}
export function resourceTitle(resource: CurrentResource): string { return localized(resource.title) || resource.id; }
export function resourceSummary(resource: CurrentResource, language: keyof Bilingual = "zh-CN"): string {
  if (resource.resource_type === "action_set") return `${resource.members?.length ?? 0} 张动作卡 · 按成员顺序引用`;
  if (resource.resource_type === "fit_card") return [localized(resource.fit?.features?.body_ease, language), localized(resource.fit?.features?.hem_landmark, language), localized(resource.fit?.features?.shoulder_placement, language), localized(resource.fit?.features?.sleeve_volume, language), localized(resource.fit?.features?.sleeve_endpoint, language), localized(resource.fit?.applicability, language), localized(resource.fit?.companion_trousers?.leg_volume, language), localized(resource.fit?.companion_trousers?.hem_landmark, language)].filter(Boolean).join("\n");
  return factFields(resource).map(({ key }) => localized(resource.facts?.[key], language)).filter(Boolean).join("\n");
}
export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "操作失败，请重试。";
}
export function notifyResourceChange() { window.dispatchEvent(new Event(CURRENT_RESOURCES_CHANGED)); }
export function baseKey(base: Pick<CompositionBase, "prompt_id" | "version">) { return `${base.prompt_id}@${base.version}`; }
export function cleanRecipe(recipe: CompositionRecipe): CompositionRecipe {
  return { id: recipe.id || undefined, revision: recipe.revision, name: recipe.name, base_prompt_id: recipe.base_prompt_id, base_version: recipe.base_version, action_card_ids: recipe.action_card_ids, action_set_ids: recipe.action_set_ids, fit_card_id: recipe.fit_card_id, variation_code: recipe.variation_code };
}
