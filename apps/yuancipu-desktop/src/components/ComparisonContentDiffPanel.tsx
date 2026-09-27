import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Spinner } from "@fluentui/react-components";
import { BranchCompareRegular, ChevronDownRegular, ChevronUpRegular, DocumentTextRegular, FolderRegular, ShieldCheckmarkRegular } from "@fluentui/react-icons";
import type { FamilyIndex, VersionIndex } from "../App";
import {
  compactDiff,
  diffLines,
  formatBytes,
  loadVersionContent,
  roleName,
  type SkillPackageIndex,
  type VersionContent,
} from "./VersionContentPanel";

type Props = {
  family: FamilyIndex;
  versionA: VersionIndex;
  versionB: VersionIndex;
  repositoryPath: string | null;
  isTauri: boolean;
};

type PairMode = "prompt" | "skill" | "migration";
type FileDifference = {
  path: string;
  state: "added" | "removed" | "modified" | "same";
  a?: SkillPackageIndex["files"][number];
  b?: SkillPackageIndex["files"][number];
};

export function ComparisonContentDiffPanel({ family, versionA, versionB, repositoryPath, isTauri }: Props) {
  const mode = pairMode(versionA, versionB);
  const [expanded, setExpanded] = useState(false);
  const [selector, setSelector] = useState(defaultSelector(mode));
  const [contentA, setContentA] = useState<VersionContent | null>(null);
  const [contentB, setContentB] = useState<VersionContent | null>(null);
  const [packageA, setPackageA] = useState<SkillPackageIndex | null>(null);
  const [packageB, setPackageB] = useState<SkillPackageIndex | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setExpanded(false);
    setSelector(defaultSelector(pairMode(versionA, versionB)));
    setContentA(null);
    setContentB(null);
    setPackageA(null);
    setPackageB(null);
    setError(null);
  }, [versionA.version, versionA.contentType, versionB.version, versionB.contentType]);

  useEffect(() => {
    if (!expanded) return;
    let active = true;
    setContentA(null);
    setContentB(null);
    setPackageA(null);
    setPackageB(null);
    setError(null);
    const selectors = pairSelectors(mode, selector, versionA, versionB);
    const load = async () => {
      try {
        const [a, b, filesA, filesB] = await Promise.all([
          loadVersionContent(isTauri, repositoryPath, family.promptId, versionA.version, selectors.a, "A 版"),
          loadVersionContent(isTauri, repositoryPath, family.promptId, versionB.version, selectors.b, "B 版"),
          versionA.contentType === "skill" ? loadPackage(isTauri, repositoryPath, family.promptId, versionA.version, "A") : null,
          versionB.contentType === "skill" ? loadPackage(isTauri, repositoryPath, family.promptId, versionB.version, "B") : null,
        ]);
        if (!active) return;
        setContentA(a);
        setContentB(b);
        setPackageA(filesA);
        setPackageB(filesB);
      } catch (reason) {
        if (active) setError(normalizeError(reason));
      }
    };
    void load();
    return () => { active = false; };
  }, [expanded, family.promptId, isTauri, mode, repositoryPath, selector, versionA, versionB]);

  const textDiff = useMemo(() => contentA && contentB && mode !== "migration" ? compactDiff(diffLines(contentA.body, contentB.body)) : [], [contentA, contentB, mode]);
  const fileDiff = useMemo(() => comparePackageFiles(packageA, packageB), [packageA, packageB]);

  return <section className={`comparison-content-diff-panel ${expanded ? "expanded" : ""}`} aria-label="A/B Prompt 或 Skill 内容差异">
    <header>
      <div><span>06 · 内容差异</span><h3>{modeLabel(mode)}</h3><p>把 A 当作基线、B 当作候选；仅在展开后读取正文和 Skill 文件，不修改原文。</p></div>
      <span className={`difference-type ${mode}`}>{modeBadge(mode)}</span>
      <Button icon={expanded ? <ChevronUpRegular /> : <ChevronDownRegular />} onClick={() => setExpanded((value) => !value)}>{expanded ? "收起差异" : "查看 A/B 内容差异"}</Button>
    </header>
    {expanded && <div className="comparison-content-body">
      {mode !== "migration" && <div className="comparison-content-selector" role="group" aria-label="A/B 内容语言">
        {mode === "prompt" ? <><Button appearance={selector === "zh-CN" ? "primary" : "subtle"} onClick={() => setSelector("zh-CN")}>中文母版</Button><Button appearance={selector === "en-US" ? "primary" : "subtle"} onClick={() => setSelector("en-US")}>英文同步版</Button></> : <><Button appearance={selector === "skill" ? "primary" : "subtle"} onClick={() => setSelector("skill")}>SKILL.md</Button><Button appearance={selector === "skill-review-zh-CN" ? "primary" : "subtle"} onClick={() => setSelector("skill-review-zh-CN")}>中文审阅</Button></>}
      </div>}
      {error ? <div className="content-error"><h4>无法读取 A/B 内容</h4><p>{error}</p></div> : !contentA || !contentB ? <div className="content-loading"><Spinner label="正在按需读取两版内容…" /></div> : <>
        <div className="content-reference-row"><span><DocumentTextRegular /> A：{contentA.stableReference}</span><span><DocumentTextRegular /> B：{contentB.stableReference}</span></div>
        {mode === "migration"
          ? <ComparisonMigrationSummary versionA={versionA} versionB={versionB} contentA={contentA} contentB={contentB} packageA={packageA} packageB={packageB} />
          : <div className="comparison-text-diff-grid">
              <section className="content-source"><div><h4><DocumentTextRegular /> B 版正文</h4><span>{contentB.body.length.toLocaleString()} 字符</span></div><pre>{contentB.body}</pre></section>
              <section className="content-diff"><div><h4><BranchCompareRegular /> A → B 增删</h4><span>绿色为 B 新增 · 红色为 A 删除</span></div><ol>{textDiff.map((line, index) => <li key={`${index}-${line.kind}`} className={line.kind}><code>{line.kind === "add" ? "+" : line.kind === "remove" ? "−" : line.kind === "skip" ? "⋯" : " "}</code><span>{line.text || " "}</span></li>)}</ol></section>
            </div>}
        {mode === "skill" && <SkillPackageDifference differences={fileDiff} />}
      </>}
    </div>}
  </section>;
}

function ComparisonMigrationSummary({ versionA, versionB, contentA, contentB, packageA, packageB }: {
  versionA: VersionIndex; versionB: VersionIndex; contentA: VersionContent; contentB: VersionContent; packageA: SkillPackageIndex | null; packageB: SkillPackageIndex | null;
}) {
  const summary = versionB.iterationSummary ?? versionA.iterationSummary;
  const reason = summary?.reason || versionB.changeSummary || "两侧内容类型不同；需要结合版本迭代总结复核迁移目的。";
  const skillPackage = packageB ?? packageA;
  return <div className="migration-summary comparison-migration-summary">
    <section><div className="migration-icon"><ShieldCheckmarkRegular /></div><div><h4>{versionA.contentType === "prompt" && versionB.contentType === "skill" ? "Prompt → Skill 升级迁移" : "Prompt ↔ Skill 跨类型比较"}</h4><p>{reason}</p></div></section>
    <div className="migration-map"><article><span>A · 来源基线</span><b>{contentA.stableReference}</b><small>{contentA.body.length.toLocaleString()} 字符</small></article><i>→</i><article><span>B · 候选目标</span><b>{contentB.stableReference}</b><small>{contentB.body.length.toLocaleString()} 字符</small></article></div>
    <div className="migration-issues"><div><h5>迭代已解决</h5>{summary?.solvedIssues?.length ? <ul>{summary.solvedIssues.map((item) => <li key={item}>{item}</li>)}</ul> : <p>尚未填写</p>}</div><div><h5>仍待处理</h5>{summary?.remainingIssues?.length ? <ul>{summary.remainingIssues.map((item) => <li key={item}>{item}</li>)}</ul> : <p>无已登记问题</p>}</div></div>
    {skillPackage && <section className="package-files"><div><h4><FolderRegular /> Skill 目标文件包</h4><span>{skillPackage.files.length} 个文件 · 只读枚举，脚本不执行</span></div><ul>{skillPackage.files.map((file) => <li key={file.path}><code>{file.path}</code><span className={file.role === "script-not-executed" ? "blocked" : ""}>{roleName(file.role)}</span><small>{formatBytes(file.bytes)}</small></li>)}</ul></section>}
  </div>;
}

function SkillPackageDifference({ differences }: { differences: FileDifference[] }) {
  const changed = differences.filter((item) => item.state !== "same");
  const counts = {
    added: differences.filter((item) => item.state === "added").length,
    removed: differences.filter((item) => item.state === "removed").length,
    modified: differences.filter((item) => item.state === "modified").length,
    same: differences.filter((item) => item.state === "same").length,
  };
  return <section className="skill-package-difference">
    <header><div><h4><FolderRegular /> Skill 文件清单差异</h4><p>按相对路径和 SHA-256 内容指纹比较，脚本只作为文件读取，绝不执行。</p></div><span>新增 {counts.added} · 删除 {counts.removed} · 修改 {counts.modified} · 未变 {counts.same}</span></header>
    {changed.length ? <ul>{changed.map((item) => <li key={item.path} className={item.state}><code>{item.path}</code><b>{fileStateLabel(item.state)}</b><span>{item.a ? `A ${formatBytes(item.a.bytes)}` : "A 无"} · {item.b ? `B ${formatBytes(item.b.bytes)}` : "B 无"}</span></li>)}</ul> : <div className="no-parent">两版 Skill 文件路径和内容指纹完全一致。</div>}
  </section>;
}

function pairMode(a: VersionIndex, b: VersionIndex): PairMode {
  if (a.contentType !== b.contentType) return "migration";
  return a.contentType === "skill" ? "skill" : "prompt";
}

function defaultSelector(mode: PairMode) { return mode === "skill" ? "skill" : "zh-CN"; }

function pairSelectors(mode: PairMode, selector: string, a: VersionIndex, b: VersionIndex) {
  if (mode === "prompt") return { a: selector === "en-US" ? "en-US" : "zh-CN", b: selector === "en-US" ? "en-US" : "zh-CN" };
  if (mode === "skill") return { a: selector === "skill-review-zh-CN" ? "skill-review-zh-CN" : "skill", b: selector === "skill-review-zh-CN" ? "skill-review-zh-CN" : "skill" };
  return { a: a.contentType === "skill" ? "skill" : "en-US", b: b.contentType === "skill" ? "skill" : "en-US" };
}

async function loadPackage(isTauri: boolean, repositoryPath: string | null, promptId: string, version: string, side: string): Promise<SkillPackageIndex> {
  if (isTauri && repositoryPath) return invoke<SkillPackageIndex>("read_skill_package_index", { repositoryPath, promptId, version });
  const files = ["manifest.json", "SKILL.md", "references/skill-review.zh-CN.md", ...(side === "B" ? ["references/migration-notes.md"] : [])];
  return { stableReference: `${promptId}@${version}#skill`, executionBlocked: true, files: files.map((path, index) => ({ path, role: path === "SKILL.md" ? "entrypoint" : path === "manifest.json" ? "manifest" : "reference", bytes: 1800 + index * 720, sha256: `${side}-${version}-${path}`.padEnd(64, "0").slice(0, 64) })) };
}

function comparePackageFiles(a: SkillPackageIndex | null, b: SkillPackageIndex | null): FileDifference[] {
  if (!a || !b) return [];
  const byA = new Map(a.files.map((file) => [file.path, file]));
  const byB = new Map(b.files.map((file) => [file.path, file]));
  return [...new Set([...byA.keys(), ...byB.keys()])].sort().map((path) => {
    const fileA = byA.get(path);
    const fileB = byB.get(path);
    const state = !fileA ? "added" : !fileB ? "removed" : fileA.sha256 === fileB.sha256 ? "same" : "modified";
    return { path, state, a: fileA, b: fileB };
  });
}

function modeLabel(mode: PairMode) {
  if (mode === "skill") return "比较两版 SKILL.md 与文件包";
  if (mode === "migration") return "查看 Prompt / Skill 升级迁移摘要";
  return "比较两版元提示词文字增删";
}

function modeBadge(mode: PairMode) { return mode === "skill" ? "Skill 文件与正文" : mode === "migration" ? "跨类型迁移" : "Prompt 文字增删"; }
function fileStateLabel(state: FileDifference["state"]) { return ({ added: "B 新增", removed: "B 删除", modified: "内容已修改", same: "未变化" } as const)[state]; }
function normalizeError(error: unknown) { if (error instanceof Error) return error.message; if (typeof error === "string") return error; if (error && typeof error === "object" && "message" in error) return String(error.message); return "未知错误"; }
