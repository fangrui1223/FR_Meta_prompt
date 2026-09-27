type PreviewRun = { runId: string; createdAt: string; contactSheet: string | null; caseReference?: string; coverage?: number };

function version(version: string, parentVersion: string | null, runs: PreviewRun[] = []) {
  const names: Record<string, string> = {
    "1.0.0": "双语首发",
    "2.0.0": "九腰线输出",
    "3.0.0": "实验旁支",
    "4.0.0": "机位语义分支",
    "5.0.0": "方向调校",
    "6.0.0": "精简机位契约",
    "7.0.0": "商品结构锚定",
    "8.0.0": "固定灯光图",
    "9.0.0": "绝对灯光映射",
    "10.0.0": "场景与灯光强版",
  };
  return {
    version,
    status: version === "1.0.0" ? "released" : "draft",
    createdAt: "2026-08-27",
    parentVersion,
    contentType: "prompt",
    contentComplete: true,
    outputCount: 9,
    displayName: names[version] ?? "持续优化",
    satisfactionGrade: version === "1.0.0" ? "S" : version === "9.0.0" ? "SS" : null,
    visibility: "visible",
    runs,
  };
}

function skillVersion(versionId: string, parentVersion: string, migration = false) {
  return {
    version: versionId,
    status: "draft",
    createdAt: "2026-08-27",
    parentVersion,
    contentType: "skill",
    contentComplete: true,
    outputCount: 9,
    displayName: migration ? "Prompt 升级为 Skill" : "Skill 契约强化",
    satisfactionGrade: null,
    visibility: "visible",
    iterationSummary: {
      reason: migration ? "将成熟元提示词升级为结构化 Skill 文件包，同时保留来源引用。" : "强化 Skill 的输入契约、文件职责与安全边界。",
      solvedIssues: migration ? ["从单一正文升级为可审阅的文件包", "明确 SKILL.md 英文母版与中文审阅职责"] : ["补齐脚本只管理不执行的边界", "细化引用资料与入口文件职责"],
      remainingIssues: migration ? ["等待一次语义复核"] : [],
    },
    runs: [],
  };
}

const previewRepository = {
  path: "D:\\FR_AI\\FR_Meta_prompt",
  name: "FR_Meta_prompt",
  repositoryId: "FR-META-PROMPT",
  schemaVersion: 1,
  updatedAt: "2026-08-26",
  promptFamilyCount: 2,
  caseCount: 8,
  runCount: 14,
  comparisonCount: 0,
};

const previewRepositoryIndex = {
  status: "ready" as const,
  diagnostics: [],
  families: [
    {
      promptId: "MP-ECOM-TROUSERS-001",
      titleZhCn: "四参考图九机位裤装电商元提示词",
      titleEnUs: "Four-Reference Nine-Shot Trouser E-commerce Meta Prompt",
      path: "prompts/MP-ECOM-TROUSERS-001",
      familyStatus: "active",
      sourceLanguage: "zh-CN",
      languages: ["zh-CN", "en-US"],
      latestRelease: "1.0.0",
      recommendedVersion: "1.0.0",
      latestDraft: "10.0.0",
      evidenceStatus: "full-visual-tested",
      targetModels: ["GPT Image 2", "Nano Banana 2"],
      tags: ["e-commerce", "trousers", "nine-shot"],
      caseCount: 5,
      runCount: 9,
      versions: [
        version("1.0.0", null, [{ runId: "RUN-20260818-001", createdAt: "2026-08-18", contactSheet: null }]),
        version("2.0.0", "1.0.0"), version("3.0.0", "2.0.0"), version("4.0.0", "2.0.0"),
        version("5.0.0", "4.0.0"), version("6.0.0", "5.0.0"), version("7.0.0", "6.0.0"),
        version("8.0.0", "7.0.0"), version("9.0.0", "8.0.0"), version("10.0.0", "9.0.0", [{
          runId: "RUN-20260825-001",
          createdAt: "2026-08-25",
          contactSheet: "evaluations/runs/RUN-20260825-001/contact-sheet.jpg",
          caseReference: "CASE-ECOM-TROUSERS-005@1.0.0",
          coverage: 1,
        }]),
      ],
    },
    {
      promptId: "MP-ECOM-TOPS-001",
      titleZhCn: "多参考图女装上衣电商元提示词",
      titleEnUs: "Multi-Reference Women's Top E-commerce Meta Prompt",
      path: "prompts/MP-ECOM-TOPS-001",
      familyStatus: "active",
      sourceLanguage: "zh-CN",
      languages: ["zh-CN", "en-US"],
      latestRelease: null,
      recommendedVersion: null,
      latestDraft: "6.0.0",
      evidenceStatus: "untested",
      targetModels: ["multimodal reasoning models", "reference-image-capable models"],
      tags: ["e-commerce", "women-tops", "multi-reference"],
      caseCount: 3,
      runCount: 5,
      versions: [
        version("1.0.0", null), version("2.0.0", "1.0.0"), version("3.0.0", "2.0.0"),
        version("4.0.0", "3.0.0"), version("5.0.0", "4.0.0"), version("5.1.0", "5.0.0"),
        version("6.0.0", "5.1.0"),
      ],
    },
  ],
};

export function createPreviewData(count = 2, includeSkillPreview = false, versionCount?: number) {
  let sourceFamilies = includeSkillPreview
    ? previewRepositoryIndex.families.map((family, index) => index === 0 ? {
      ...family,
      latestDraft: "12.0.0",
      versions: [...family.versions, skillVersion("11.0.0", "10.0.0", true), skillVersion("12.0.0", "11.0.0")],
    } : family)
    : previewRepositoryIndex.families;

  if (versionCount && versionCount > sourceFamilies[0].versions.length) {
    const stress = createVersionStressSample(versionCount);
    sourceFamilies = sourceFamilies.map((family, index) => index === 0 ? {
      ...family,
      titleZhCn: `${family.titleZhCn} · ${stress.versions.length} 节点性能样本`,
      latestDraft: stress.latestDraft,
      runCount: stress.versions.reduce((total, item) => total + item.runs.length, 0),
      versions: stress.versions,
    } : family);
  }

  if (count <= sourceFamilies.length) {
    return { repository: previewRepository, index: { ...previewRepositoryIndex, families: sourceFamilies } };
  }

  const families = Array.from({ length: count }, (_, index) => {
    const source = sourceFamilies[index % sourceFamilies.length];
    if (index < sourceFamilies.length) return source;
    const ordinal = String(index + 1).padStart(3, "0");
    return {
      ...source,
      promptId: `MP-PREVIEW-FAMILY-${ordinal}`,
      titleZhCn: `${source.titleZhCn} · 性能样本 ${index + 1}`,
      titleEnUs: `${source.titleEnUs} · Performance sample ${index + 1}`,
      tags: [...source.tags.slice(0, 2), `sample-${ordinal}`],
    };
  });

  return {
    repository: { ...previewRepository, promptFamilyCount: count },
    index: { ...previewRepositoryIndex, families },
  };
}

function createVersionStressSample(requestedCount: number) {
  const count = Math.min(80, Math.max(12, Math.round(requestedCount)));
  const branchCount = Math.max(2, Math.round(count * 0.2));
  const mainCount = count - branchCount;
  const versions = Array.from({ length: mainCount }, (_, index) => {
    const major = index + 1;
    const runs = major === mainCount ? [{
      runId: "RUN-20260825-001",
      createdAt: "2026-08-25",
      contactSheet: "evaluations/runs/RUN-20260825-001/contact-sheet.jpg",
      caseReference: "CASE-ECOM-TROUSERS-005@1.0.0",
      coverage: 1,
    }] : [];
    return version(`${major}.0.0`, major === 1 ? null : `${major - 1}.0.0`, runs);
  });
  for (let index = 0; index < branchCount; index++) {
    const parentMajor = Math.min(mainCount - 1, Math.max(2, Math.round(((index + 1) * mainCount) / (branchCount + 1))));
    versions.push(version(`${parentMajor}.1.${index}`, `${parentMajor}.0.0`));
  }
  return { versions, latestDraft: `${mainCount}.0.0` };
}
