import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Spinner } from "@fluentui/react-components";
import { DocumentTextRegular, FolderRegular, ShieldCheckmarkRegular } from "@fluentui/react-icons";
import type { FamilyIndex, VersionIndex } from "../App";
import { LanguageWorkflowPanel } from "./LanguageWorkflowPanel";

type Props = {
  family: FamilyIndex;
  version: VersionIndex;
  repositoryPath: string | null;
  isTauri: boolean;
};

export type VersionContent = { stableReference: string; body: string };
export type SkillPackageIndex = { stableReference: string; executionBlocked: boolean; files: Array<{ path: string; role: string; bytes: number; sha256: string }> };
export type DiffLine = { kind: "same" | "add" | "remove" | "skip"; text: string };

export function VersionContentPanel({ family, version, repositoryPath, isTauri }: Props) {
  const [selector, setSelector] = useState(version.contentType === "skill" ? "skill" : "zh-CN");
  const [current, setCurrent] = useState<VersionContent | null>(null);
  const [parent, setParent] = useState<VersionContent | null>(null);
  const [packageIndex, setPackageIndex] = useState<SkillPackageIndex | null>(null);
  const [error, setError] = useState<string | null>(null);
  const parentVersion = family.versions.find((item) => item.version === version.parentVersion) ?? null;
  const differenceType = getDifferenceType(parentVersion?.contentType, version.contentType);

  useEffect(() => {
    setSelector(version.contentType === "skill" ? "skill" : "zh-CN");
  }, [version.contentType, version.version]);

  useEffect(() => {
    let active = true;
    setCurrent(null);
    setParent(null);
    setPackageIndex(null);
    setError(null);
    const load = async () => {
      try {
        const currentSelector = selectorFor(version.contentType, selector, false);
        const currentContent = await loadVersionContent(isTauri, repositoryPath, family.promptId, version.version, currentSelector, "当前版本");
        if (!active) return;
        setCurrent(currentContent);
        if (parentVersion) {
          const parentSelector = selectorFor(parentVersion.contentType, selector, version.contentType !== parentVersion.contentType);
          setParent(await loadVersionContent(isTauri, repositoryPath, family.promptId, parentVersion.version, parentSelector, "父版本"));
        }
        if (version.contentType === "skill") {
          setPackageIndex(isTauri && repositoryPath
            ? await invoke<SkillPackageIndex>("read_skill_package_index", { repositoryPath, promptId: family.promptId, version: version.version })
            : createPreviewPackage(family.promptId, version.version));
        }
      } catch (reason) {
        if (active) setError(normalizeError(reason));
      }
    };
    void load();
    return () => { active = false; };
  }, [family.promptId, isTauri, parentVersion, repositoryPath, selector, version.contentType, version.version]);

  const diff = useMemo(() => current && parent && differenceType !== "migration" ? compactDiff(diffLines(parent.body, current.body)) : [], [current, differenceType, parent]);

  return (
    <section className="content-detail-panel" aria-label="Prompt 或 Skill 内容详情">
      <div className="content-detail-toolbar">
        <div><h3>内容与父版本差异</h3><p>只读查看，不在详情中改写不可变正文。</p></div>
        <span className={`difference-type ${differenceType}`}>{differenceTypeLabel(differenceType)}</span>
        <div className="content-selector" role="group" aria-label="内容版本">
          {version.contentType === "skill" ? <><Button appearance={selector === "skill" ? "primary" : "subtle"} onClick={() => setSelector("skill")}>SKILL.md</Button><Button appearance={selector === "skill-review-zh-CN" ? "primary" : "subtle"} onClick={() => setSelector("skill-review-zh-CN")}>中文审阅</Button></> : <><Button appearance={selector === "zh-CN" ? "primary" : "subtle"} onClick={() => setSelector("zh-CN")}>中文母版</Button><Button appearance={selector === "en-US" ? "primary" : "subtle"} onClick={() => setSelector("en-US")}>英文同步版</Button></>}
        </div>
      </div>
      {error ? <div className="content-error"><h4>内容读取失败</h4><p>{error}</p></div> : !current ? <div className="content-loading"><Spinner label="正在按需读取版本正文…" /></div> : <>
        <div className="content-reference-row"><span><DocumentTextRegular /> 当前：{current.stableReference}</span><span><DocumentTextRegular /> 父版本：{parent?.stableReference ?? "无（家族首版）"}</span></div>
        <LanguageWorkflowPanel family={family} version={version} repositoryPath={repositoryPath} isTauri={isTauri} />
        {differenceType === "migration" ? <MigrationSummary version={version} parent={parentVersion} current={current} parentContent={parent} packageIndex={packageIndex} /> : <div className="content-columns">
          <section className="content-source"><div><h4>当前正文</h4><span>{current.body.length.toLocaleString()} 字符</span></div><pre>{current.body}</pre></section>
          <section className="content-diff"><div><h4>与父版本差异</h4><span>绿色新增 · 红色删除</span></div>{parent ? <ol>{diff.map((line, index) => <li key={`${index}-${line.kind}`} className={line.kind}><code>{line.kind === "add" ? "+" : line.kind === "remove" ? "−" : line.kind === "skip" ? "⋯" : " "}</code><span>{line.text || " "}</span></li>)}</ol> : <div className="no-parent">首版没有父版本可比较。</div>}</section>
        </div>}
        {version.contentType === "skill" && differenceType !== "migration" && packageIndex && <PackageFiles index={packageIndex} />}
      </>}
    </section>
  );
}

function MigrationSummary({ version, parent, current, parentContent, packageIndex }: { version: VersionIndex; parent: VersionIndex | null; current: VersionContent; parentContent: VersionContent | null; packageIndex: SkillPackageIndex | null }) {
  const summary = version.iterationSummary;
  return <div className="migration-summary">
    <section><div className="migration-icon"><ShieldCheckmarkRegular /></div><div><h4>{parent?.contentType === "prompt" && version.contentType === "skill" ? "Prompt → Skill 升级摘要" : "跨内容类型迁移摘要"}</h4><p>{summary?.reason || version.changeSummary || "该版本跨越 Prompt/Skill 内容边界，应补充迁移原因。"}</p></div></section>
    <div className="migration-map"><article><span>来源</span><b>{parentContent?.stableReference ?? "未登记父内容"}</b><small>{parentContent ? `${parentContent.body.length.toLocaleString()} 字符` : "无法读取"}</small></article><i>→</i><article><span>目标</span><b>{current.stableReference}</b><small>{current.body.length.toLocaleString()} 字符</small></article></div>
    <div className="migration-issues"><div><h5>已解决</h5>{summary?.solvedIssues?.length ? <ul>{summary.solvedIssues.map((issue) => <li key={issue}>{issue}</li>)}</ul> : <p>尚未填写</p>}</div><div><h5>仍待处理</h5>{summary?.remainingIssues?.length ? <ul>{summary.remainingIssues.map((issue) => <li key={issue}>{issue}</li>)}</ul> : <p>无已登记问题</p>}</div></div>
    {packageIndex && <PackageFiles index={packageIndex} />}
  </div>;
}

function PackageFiles({ index }: { index: SkillPackageIndex }) {
  return <section className="package-files"><div><h4><FolderRegular /> Skill 文件包</h4><span>{index.files.length} 个文件 · 脚本永不执行</span></div><ul>{index.files.map((file) => <li key={file.path}><code>{file.path}</code><span className={file.role === "script-not-executed" ? "blocked" : ""}>{roleName(file.role)}</span><small>{formatBytes(file.bytes)}</small></li>)}</ul></section>;
}

export async function loadVersionContent(isTauri: boolean, repositoryPath: string | null, promptId: string, version: string, selector: string, label: string): Promise<VersionContent> {
  if (isTauri && repositoryPath) return invoke<VersionContent>("read_version_content", { repositoryPath, promptId, version, selector });
  const stableReference = `${promptId}@${version}#${selector}`;
  const shared = ["你是一名商业视觉提示词架构师。", "保持商品、身份和造型参考的职责边界。", "每个机位输出独立、可直接提交给生图模型的提示词。"];
  const body = version === "10.0.0" ? [...shared, "固定场景与灯光映射，并使用最终画面绝对坐标。", "禁止镜像商品结构与光线方向。"].join("\n") : [...shared, `${label}保留既有一致性约束。`].join("\n");
  return { stableReference, body };
}

function selectorFor(contentType: string, selected: string, crossType: boolean) {
  if (contentType === "skill") return selected === "skill-review-zh-CN" && !crossType ? "skill-review-zh-CN" : "skill";
  if (crossType) return "en-US";
  return selected === "en-US" ? "en-US" : "zh-CN";
}

function getDifferenceType(parentType: string | undefined, currentType: string) {
  if (!parentType || parentType === currentType) return currentType === "skill" ? "skill" : "prompt";
  return "migration";
}

function differenceTypeLabel(type: string) {
  if (type === "skill") return "Skill 文件与正文差异";
  if (type === "migration") return "Prompt ↔ Skill 迁移摘要";
  return "Prompt 文字增删";
}

export function diffLines(beforeText: string, afterText: string): DiffLine[] {
  const before = beforeText.replace(/\r\n/g, "\n").split("\n");
  const after = afterText.replace(/\r\n/g, "\n").split("\n");
  const width = after.length + 1;
  if ((before.length + 1) * width > 2_500_000) return [...before.map((text) => ({ kind: "remove" as const, text })), ...after.map((text) => ({ kind: "add" as const, text }))];
  const table = new Uint32Array((before.length + 1) * width);
  for (let i = 1; i <= before.length; i++) for (let j = 1; j <= after.length; j++) table[i * width + j] = before[i - 1] === after[j - 1] ? table[(i - 1) * width + j - 1] + 1 : Math.max(table[(i - 1) * width + j], table[i * width + j - 1]);
  const result: DiffLine[] = [];
  let i = before.length;
  let j = after.length;
  while (i || j) {
    if (i && j && before[i - 1] === after[j - 1]) { result.push({ kind: "same", text: before[--i] }); j--; }
    else if (j && (!i || table[i * width + j - 1] > table[(i - 1) * width + j])) result.push({ kind: "add", text: after[--j] });
    else result.push({ kind: "remove", text: before[--i] });
  }
  return result.reverse();
}

export function compactDiff(lines: DiffLine[]) {
  const keep = new Set<number>();
  lines.forEach((line, index) => { if (line.kind !== "same") for (let cursor = Math.max(0, index - 2); cursor <= Math.min(lines.length - 1, index + 2); cursor++) keep.add(cursor); });
  if (!keep.size) return [{ kind: "same", text: "两版正文完全一致。" } as DiffLine];
  const result: DiffLine[] = [];
  let previous = -2;
  [...keep].sort((left, right) => left - right).forEach((index) => { if (index > previous + 1) result.push({ kind: "skip", text: "省略未变化内容" }); result.push(lines[index]); previous = index; });
  return result;
}

function createPreviewPackage(promptId: string, version: string): SkillPackageIndex {
  const fingerprint = (path: string) => `${version}-${path}`.padEnd(64, "0").slice(0, 64);
  return { stableReference: `${promptId}@${version}#skill`, executionBlocked: true, files: [{ path: "manifest.json", role: "manifest", bytes: 2480, sha256: fingerprint("manifest") }, { path: "SKILL.md", role: "entrypoint", bytes: 18940, sha256: fingerprint("skill") }, { path: "references/skill-review.zh-CN.md", role: "reference", bytes: 17620, sha256: fingerprint("review") }, { path: "references/source-prompt.zh-CN.md", role: "reference", bytes: 15120, sha256: fingerprint("source") }, { path: "scripts/validate.ps1", role: "script-not-executed", bytes: 860, sha256: fingerprint("script") }] };
}

export function roleName(role: string) { return ({ entrypoint: "英文母版", manifest: "清单", reference: "参考", "script-not-executed": "脚本·不执行", asset: "资源", "agent-manifest": "代理清单" } as Record<string, string>)[role] ?? role; }
export function formatBytes(bytes: number) { return bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1)} KB`; }
function normalizeError(error: unknown) { if (error instanceof Error) return error.message; if (typeof error === "string") return error; if (error && typeof error === "object" && "message" in error) return String(error.message); return "未知错误"; }
