# 元词谱受控写入命令 V1

## 1. 共同边界

所有仓库写入必须经过单一用途命令，前端不得直接任意改写仓库文件。命令共同遵守：

1. 精确解析目标家族、版本、Run 或 Comparison，不接受“最新版”等模糊引用。
2. 默认拒绝覆盖发布内容、目标版本目录和不属于本命令的文件。
3. 支持 `-WhatIf`，预览不得产生仓库事实变更。
4. 写入前解析 JSON、验证注册表引用和目标路径。
5. 使用同盘临时文件和原子替换；写后运行契约或完整仓库校验。
6. 校验失败时恢复原文件；用户来源文件、Prompt/Skill 正文和历史评估不删除。
7. 除设置推荐版本和发布这两类关键状态的专用本地历史外，不自动暂存、提交、拉取或推送 Git；关键历史不得使用主暂存区收集文件，也不得执行仓库 Git hooks。
8. 图形界面保存管理注释时携带打开编辑器时的 `updated_at`；外部文件已变化则返回冲突并停止，不以“最后保存者获胜”覆盖。

## 2. 管理注释写入

命令：

```powershell
scripts/Set-YuancipuManagement.ps1 -InputPath <candidate.json> [-WhatIf]
```

候选文件必须是完整的 `management.json`，而不是局部补丁。目标始终由其中的 `prompt_id` 解析为：

```text
prompts/<prompt_id>/management.json
```

该命令只允许写目标管理注释，不允许改变 `family.recommended_version`。推荐版本需要同时改注册表和管理镜像，必须使用后续的专用事务命令。

写入流程：

1. 验证 Prompt 家族和所有版本都已登记。
2. 验证每个版本的 `content_type` 与 Manifest 一致，旧 Manifest 缺失时按 Prompt 处理。
3. 验证代表 Run 已登记且属于对应 Prompt 版本。
4. 人工家族封面只能引用属于该家族、已登记且文件存在的 Run 九宫格；恢复自动封面时同时清除人工 Run 与图片引用。
5. 在 `.fr-meta-prompt/yuancipu/temp/management/` 生成规范化候选。
6. 原子替换目标文件。
7. 在独立 PowerShell 进程运行 `Test-YuancipuContracts.ps1`。
8. 失败时恢复旧文件；成功时清理临时和备份文件。

候选由元词谱草稿/编辑界面生成。用户不需要手工编写 JSON。

桌面端的名称/备注、代表 Run 和家族封面操作复用同一完整候选事务与同一并发令牌。代表 Run 和封面只保存稳定引用；软件不复制、改写或删除 Run、Case 与图片，也不触发 Git 操作。

版本显示管理同样只更新完整管理候选中的 `visibility`。`hidden` 用于暂时收起，`archived` 用于退出日常工作视图，两者都可恢复为 `visible`，不移动或删除正文、Manifest、Case、Run 与图片。为避免注册表指向界面中消失的对象，`recommended_version`、`latest_release` 和 `latest_draft` 当前指向的版本必须先调整指针，才能隐藏或归档。

## 3. 推荐版本事务

命令：

```powershell
scripts/Set-YuancipuRecommendedVersion.ps1 `
  -PromptId MP-...-001 `
  -Version 1.2.3 `
  -ExpectedRegistrySha256 <64-hex> `
  -ExpectedManagementSha256 <64-hex> `
  [-WhatIf]
```

命令要求家族已经存在 `management.json`，且目标版本同时存在于注册表、Manifest 和管理注释。它在一个可回滚事务中更新：

- `registry.json` 中家族的 `recommended_version`（仓库权威）。
- `prompts/<prompt_id>/management.json` 中的推荐镜像。

界面先调用只读预检并取得 registry 与 management 的 SHA-256，以及当前本地分支 HEAD。两个目标文件必须相对 HEAD 和主索引干净；其他无关文件可以保持未暂存或已暂存状态。脚本在写入前再次计算两份文件指纹并核对 HEAD，任一变化都停止。写后依次运行元词谱契约校验和完整仓库校验，任何一步失败都恢复两个旧文件。目标不是 released 时允许操作，但返回显式警告，界面必须显示“未发布推荐版本”。命令不改变 `latest_release` 或 `latest_draft`。

校验通过后调用固定的 `New-YuancipuLocalHistory.ps1`：它以临时索引从确认时 HEAD 构造新树，仅把 `registry.json` 和目标家族 `management.json` 写入树差异；使用 `commit-tree` 创建提交对象，再以旧 HEAD 为并发条件更新当前本地分支，并只刷新这两个目标的主索引项。既有无关暂存区不进入提交、不被取消，仓库 hooks 不会执行。提交或分支更新失败时关键状态文件回滚。

## 4. Prompt/Skill 安全发布

命令：

```powershell
scripts/Publish-YuancipuVersion.ps1 `
  -PromptId MP-...-001 `
  -Version 1.2.3 `
  -ExpectedRegistrySha256 <64-hex> `
  -ExpectedManifestSha256 <64-hex> `
  -ExpectedManagementSha256 <64-hex> `
  -Confirmed `
  [-AllowInsufficientEvidence] `
  [-WhatIf]
```

共同门槛包括：版本已登记、Manifest 与注册表身份/状态一致、管理注释包含完整迭代原因和已解决问题、语义复核通过、Changelog 有明确版本标题、内容哈希匹配。

Prompt 额外要求中文母版和英文同步版都存在且哈希正确；英文必须标记为 `synced`。Skill 额外要求英文 `SKILL.md`、中文审阅、双语来源 Prompt、静态检查和追溯状态全部通过，三项执行授权始终为 `false`，且文件包中每个文件都受内容哈希覆盖。发布检查只读 Skill 文本和哈希，永不执行 `scripts/`。

界面先执行只读发布预检并取得 registry、目标 Manifest 与 management 的三份 SHA-256，以及当前本地分支 HEAD；registry 与目标 Manifest 必须相对 HEAD/主索引干净，management 只作为并发门禁而不进入发布提交。脚本在门禁完成后、真正写入前再次核对三份指纹和 HEAD。任一变化都会停止并要求刷新，`-Confirmed` 只表达用户确认了发布对象和两个影响文件，不能绕过内容门禁。

没有登记 Run 时命令以“评估证据不足”拒绝。软件在用户明确确认风险后传入 `-AllowInsufficientEvidence` 才能继续；这是唯一允许单独确认后继续的风险，双语、哈希、迭代总结、生命周期、Skill 静态安全和本地历史门禁失败仍是硬阻断。发布事务只更新目标 Manifest、对应注册表版本状态、`latest_release/latest_draft`，并通过临时索引建立仅含 registry 与目标 Manifest 的本地提交；失败时恢复两个文件。它不自动把版本设为推荐版本，也不纳入或取消既有无关暂存改动。

## 5. 新家族工作台

命令：

```powershell
scripts/New-YuancipuFamilyWorkspace.ps1 `
  -PromptId MP-...-001 `
  -DisplayName <中文名称> `
  [-ChinesePromptPath <md-or-txt>] `
  [-EnglishPromptPath <md-or-txt>] `
  [-WhatIf]
```

命令只在 Git 忽略的 `.fr-meta-prompt/yuancipu/workspaces/families/` 创建未登记工作台。可以没有正文、只有中文母版，或同时导入中英文草稿；对应状态分别标记为缺失、待同步或待语义复核。它同时生成可复制给 Codex 的中文任务。

工作台明确设置 `may_update_registry: false`、`may_publish: false` 和 `stable_reference_available: false`。因此内容不完整时可保存和恢复，但不会出现在正式版本树中，也不能冒充稳定引用。后续只有专用的“从已完成工作台登记家族”命令才能更新注册表。

## 6. Comparison 保存

命令以两个不同 Run、逐机位判断 JSON 和总体文字为输入。它只比较两个 Run 共同生成的机位，自动记录不可比机位，计算 A 更好、B 更好、相当和未评数量，并仅在一方胜出数量更多时生成 `preferred_run`。

Case、Prompt 家族、思考模型、生图平台、生图模型、覆盖率或共同机位不一致时，命令先拒绝；界面展示风险并由用户确认后传入 `-AcknowledgeRisks`，记录状态为 `risk_acknowledged` 后仍可保存。`completed` 状态要求全部共同机位都有结论和一句原因；`draft` 允许分批保存。

成功后创建 `CMP-YYYYMMDD-NNN/comparison.json`、人类可读的 `conclusion.md` 并追加注册表记录。目标目录已存在时不覆盖；注册表更新失败时删除本次新建目录并恢复旧注册表。

## 7. Skill 静态检查与安全导入

`Test-YuancipuSkillPackage.ps1` 只枚举文件、读取 `SKILL.md` front matter 和中文审阅文件是否存在、计算哈希并列出脚本。它返回明确的 `installed/invoked/scripts_executed: false`。脚本文件允许进入清单，但永不运行。

包含符号链接/联接、疑似秘密文件名、超过文件数或体积上限的来源包属于安全阻断，拒绝复制。缺少 `SKILL.md`、front matter 错误或缺少中文审阅属于内容问题，可由 `Import-YuancipuSkillWorkspace.ps1` 保留在 Git 忽略的未登记工作台，生成诊断和 Codex 修复任务，但 `may_publish` 始终为 false。

安全导入会从已登记来源 Prompt 复制中英文快照，以形成 Prompt→Skill 追溯；不会信任或执行来源包中的 Manifest、脚本或指令，也不会更新注册表。完成静态修复和中文语义复核后，仍需后续专用版本登记命令才能进入正式家族树。

## 8. 快速收件与新版本创建

`Invoke-QuickIntake.ps1` 是 `Import-EvaluationRun.ps1` 和 `Import-EvaluationCase.ps1` 的正式项目入口；两个底层导入器不作为独立用户命令。快速收件在调用导入器前保存 registry、本机工作流状态、既有 Run 目录和既有 Case 目录快照。导入、状态更新或最终仓库校验任一步失败时，恢复两份状态，只删除本次新增的 Run/Case 子目录，不删除投递包、来源图或任何既有事实对象。桌面端在此基础上保留第二层 Rust 事务保护。

`New-MetaPromptVersion.ps1` 只为已登记家族从明确父版本创建新草稿。`-WhatIf` 只显示目标版本、父版本和 registry 指针变化。正式执行先在同盘隐藏目录完成复制和 Manifest 改写，再复核 registry SHA-256；只有指纹未变化时才把目录原子就位并替换 registry。最终替换失败时删除本次目标目录并恢复 registry，不覆盖父版本。

P8 的统一验证入口和故障注入结果见 `YUANCIPU_P8_WRITE_SAFETY_MATRIX_V1.md`。
