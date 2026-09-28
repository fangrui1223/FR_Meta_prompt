export type IntakePlanImage = { id: string; name: string };

export function intakeShots(total: number): string[] {
  return Number.isInteger(total) && total >= 1 && total <= 60
    ? Array.from({ length: total }, (_, index) => String(index + 1).padStart(2, "0")) : [];
}

export function initialIntakeTotal(configured: number | null, imageCount: number): number {
  const suggested = configured != null && Number.isInteger(configured) && configured >= 1 && configured <= 60 ? configured : 1;
  return Math.max(suggested, Math.min(60, imageCount));
}

/** A filename is only a hint. Dates, model IDs and random trailing digits are not shot numbers. */
export function explicitIntakeShot(name: string): string | null {
  const stem = name.replace(/\.[^.]+$/, "");
  if (/^\d{1,2}[-_\s]+(?:jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|jun(?:e)?|jul(?:y)?|aug(?:ust)?|sep(?:t(?:ember)?)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)[-_\s]+\d{2,4}(?:$|\D)/i.test(stem)) return null;
  const match = stem.match(/^(?:(?:shot|output|result|prompt|镜头|机位|生成图|提示词|A)[-_\s]*)?(\d{1,2})(?:$|[-_\s][^\d].*)/i);
  const value = match ? Number(match[1]) : 0;
  return value >= 1 && value <= 60 ? String(value).padStart(2, "0") : null;
}

/** Run only when images or the output range change, never on the user's assignment edit. */
export function reconcileIntakeAssignments(images: IntakePlanImage[], shots: string[], current: Record<string, string>, manualIds: ReadonlySet<string> = new Set()): Record<string, string> {
  const result: Record<string, string> = {};
  const used = new Set<string>();
  for (const image of images) {
    if (!manualIds.has(image.id)) continue;
    result[image.id] = current[image.id] ?? "";
    if (shots.includes(result[image.id])) used.add(result[image.id]);
  }
  for (const image of images) {
    if (image.id in result) continue;
    const previous = current[image.id];
    if (shots.includes(previous) && !used.has(previous)) { result[image.id] = previous; used.add(previous); }
  }
  for (const image of images) {
    if (image.id in result) continue;
    const hint = explicitIntakeShot(image.name);
    if (hint && shots.includes(hint) && !used.has(hint)) { result[image.id] = hint; used.add(hint); }
  }
  for (const image of images) {
    if (image.id in result) continue;
    const assignment = shots.find((shot) => !used.has(shot)) ?? "";
    result[image.id] = assignment;
    if (assignment) used.add(assignment);
  }
  return result;
}

export function reconcileIntakePlan(previousRange: string[], previousPlan: string[], nextRange: string[]): string[] {
  if (!nextRange.length) return [...previousPlan];
  const wasFull = previousRange.length > 0 && previousRange.length === previousPlan.length && previousRange.every((shot) => previousPlan.includes(shot));
  return wasFull ? [...nextRange] : previousPlan.filter((shot) => nextRange.includes(shot));
}

export function intakeShotProblems(images: IntakePlanImage[], total: number, assignments: Record<string, string>, planned: string[]): string[] {
  const shots = intakeShots(total);
  if (!shots.length) return ["本次输出总数必须是 1—60 的整数。"];
  const problems: string[] = [];
  if (!images.length) problems.push("还没有生成图，请在生成图区添加至少一张图片。");
  if (images.length > shots.length) problems.push(`已加入 ${images.length} 张生成图，但本次总数为 ${shots.length}；请增加总数。`);
  const unassigned = images.filter((image) => !assignments[image.id]);
  const invalid = images.filter((image) => assignments[image.id] && !shots.includes(assignments[image.id]));
  if (unassigned.length) problems.push(`尚未编号：${unassigned.map((image) => image.name).join("、")}。`);
  if (invalid.length) problems.push(`编号超出 01—${shots[shots.length - 1]}：${invalid.map((image) => `${image.name}（${assignments[image.id]}）`).join("、")}。`);
  const counts = new Map<string, string[]>();
  for (const image of images) { const shot = assignments[image.id]; if (shot) counts.set(shot, [...counts.get(shot) ?? [], image.name]); }
  for (const [shot, names] of counts) if (names.length > 1) problems.push(`编号 ${shot} 重复：${names.join("、")}。`);
  if (!planned.length) problems.push("本次计划为空，请至少选择一个编号，或把已生成编号加入计划。");
  const outside = [...new Set(images.map((image) => assignments[image.id]).filter((shot) => shots.includes(shot) && !planned.includes(shot)))];
  if (outside.length) problems.push(`已生成编号 ${outside.join("、")} 未列入本次计划。`);
  if (planned.some((shot) => !shots.includes(shot))) problems.push("计划包含超出本次总数的编号，请重新检查计划。");
  return problems;
}
