# FR Meta Prompt

这是一个用于创建、版本化、测试和长期保存元提示词的轻量仓库。

项目文件是长期事实来源。查找或修改元提示词时，应依赖稳定 ID、版本号和语言标识，不依赖聊天记忆或“最新版”“最终版”等模糊称呼。

## 快速引用

标准提示词引用：

```text
MP-<DOMAIN>-<SUBJECT>-<NNN>@<SEMVER>#<LANGUAGE>
```

示例：

```text
MP-ECOM-TROUSERS-001@1.0.0#zh-CN
MP-ECOM-TROUSERS-001@1.0.0#en-US
```

以后可以直接提出：

```text
基于 MP-ECOM-TROUSERS-001@1.0.0#zh-CN 创建 1.1.0，增加可配置动作数量。
```

## 入口文件

- `registry.json`：项目总注册表，用于定位提示词、案例、运行和对比记录。
- `AGENTS.md`：AI 和自动化工具必须遵循的项目规则。
- `docs/naming-and-versioning.md`：命名、版本与状态规范。
- `docs/workflow.md`：创建版本、发布、导入测试和评分的工作流。
- `inbox/`：外部平台生成结果的临时投递入口。
- `evaluations/`：参考案例、实际运行、评分和版本对比证据。
- `PROJECT_BLUEPRINT.md`：本次项目落地过程和验收记录。

## 当前提示词目录

| Prompt ID | 名称 | 最新正式版 | 最新草稿 | 推荐版本 | 正式版评估证据 |
|---|---|---:|---:|---:|---|
| `MP-ECOM-TROUSERS-001` | 四参考图九机位裤装电商元提示词 | `1.0.0` | `8.0.0` | `1.0.0` | `partial-visual-tested`（4/9，Case已关联） |
| `MP-ECOM-TOPS-001` | 双参考图六场景女装上衣电商元提示词 | — | `2.0.0` | — | `untested` |

## 核心规则

1. 中文 `zh-CN` 是内容母版；英文 `en-US` 是同步优化版本。
2. 同一套提示词的中英文文件共用一个版本号。
3. 已发布版本不可原地修改；所有修改必须创建新版本。
4. 版本状态与评估状态相互独立，未生成图片不阻塞版本管理。
5. 部分视觉测试支持 1—9 张任意机位子集，未生成不等于生成失败。
6. AI 评分用于预检，人工评分是最终权威结论。
7. 原始图片保持不变，九宫格、缩略图和对比图作为衍生文件保存。
8. Git 管理文本与元数据，Git LFS 管理图片二进制文件。

## 常用流程

### 查找某个版本

1. 在 `registry.json` 中按 `prompt_id` 定位提示词家族。
2. 打开目标版本的 `manifest.json`。
3. 只读取指定语言文件及该家族的 `CHANGELOG.md`。

### 修改正式版本

1. 不编辑旧版本文件。
2. 在 `workbench/drafts/` 中准备新版本。
3. 确定版本号和父版本。
4. 同步更新中文母版、英文版、版本清单、变更日志和注册表。
5. 校验完成后再标记为 `released`。

### 导入外部平台结果

1. 将图片放入`inbox/<临时名称>/`；`prompts.md`、`info.txt`和`references/`均按需提供。
2. 图片使用固定机位号命名；部分测试保留原机位号，不连续也可以。
3. 提出`收件 inbox/<临时名称>`，快速创建Run但不分析、不评分、不提交。
4. 再提出`评估 RUN-...`进行视觉分析；评估完成后自动提交，且不删除原始文件。

项目专用技能位于`.codex/skills/fr-meta-prompt-manager/`，支持自然指令`收件`、`评估`、`按评估创建下一版`和`提交待处理记录`。稳定默认值保存在`config/fr-meta-prompt-workflow.json`，当前Prompt、Case和最近Run保存在Git忽略的本地状态中。

## 辅助脚本

所有写入型脚本均支持 PowerShell `-WhatIf` 安全预览。

### 从正式版创建新草稿

```powershell
.\scripts\New-MetaPromptVersion.ps1 `
  -PromptId 'MP-ECOM-TROUSERS-001' `
  -ParentVersion '1.0.0' `
  -NewVersion '1.1.0-draft.1' `
  -WhatIf
```

确认预览后移除 `-WhatIf` 执行。脚本不会修改父版本，也不会自动发布草稿。

### 导入外部平台运行

```powershell
.\scripts\Import-EvaluationRun.ps1 `
  -InboxPath '.\inbox\本次测试' `
  -PromptReference 'MP-ECOM-TROUSERS-001@1.0.0#zh-CN' `
  -ImageModel 'GPT Image 2' `
  -WhatIf
```

脚本根据图片文件名前缀识别 `01`—`09` 机位，复制而不删除源文件，并建立 Run、评分模板和注册表条目。

如果同一投递目录中包含固定结构的 `references/identity`、`references/product`、`references/styling` 和 `references/style`，导入脚本会同时创建或复用Case并自动关联Run。单独创建或补关联案例可使用：

```powershell
.\scripts\Import-EvaluationCase.ps1 `
  -ReferencesPath '.\inbox\本次测试\references' `
  -LinkRunId 'RUN-YYYYMMDD-001' `
  -WhatIf
```

### 校验项目

```powershell
.\scripts\Test-PromptRepository.ps1
```

校验内容包括 JSON、注册表路径、版本一致性、正式正文 SHA-256 和 Git LFS 规则。
