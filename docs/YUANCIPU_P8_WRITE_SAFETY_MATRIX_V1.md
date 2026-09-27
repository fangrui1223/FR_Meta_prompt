# 元词谱 P8 写入安全矩阵 V1

## 1. 验收范围

本矩阵验证元词谱第一版的仓库事实写入与关键本机写入。仓库写入必须同时满足：

1. 写入前可预览目标、影响文件和风险；
2. `-WhatIf` 不创建或修改仓库事实；
3. 写入前重验稳定对象、路径和并发指纹；
4. 多文件或“目录 + 注册表”操作有明确事务边界；
5. 校验、原子替换或 Git 历史任一步失败时，不遗留半成品；
6. 来源图、投递包和既有无关工作树不因回滚被删除。

Git 忽略的界面状态、恢复快照和对比草稿不属于仓库事实，但仍要求同盘临时文件、原子替换、陈旧指纹拒绝和精确清理。

## 2. 应用写入矩阵

| 流程 | 预览边界 | 提交边界 | 失败恢复 | 自动化证据 |
|---|---|---|---|---|
| 新家族工作台 | 向导确认拟用 ID、名称、内容状态和发布阻断；脚本支持 `-WhatIf` | Git 忽略的临时目录原子改名为未登记工作台 | 只清理本次临时目录；registry 始终不写 | `family_workspace` 两项测试；静态预览审计 |
| Skill 收件工作台 | 静态报告、文件清单、脚本未执行声明和目标版本确认；支持 `-WhatIf` | 临时目录完成后原子改名 | 临时目录清理；registry 不写；Skill 脚本不执行 | `skill_intake` 三项测试；静态预览审计 |
| 快速收件 | 界面确认 Prompt、Case、职责、机位、模型和批次；包装器与子导入器支持 `-WhatIf` | 快照 registry、本机状态、既有 Run/Case 集合后才导入 | 恢复 registry/状态；只删除本次新增 Run/Case；投递包和来源保留 | `intake_import::rollback_removes_only_objects_created_by_the_failed_intake`；P8 校验器真实故障注入 |
| Run 人工初评 | 读取当前 SHA-256、显示唯一目标字段；支持 `-WhatIf` | 单文件候选原子替换 | 校验失败恢复 `human-score.json` 备份 | `run_initial_assessment` 四项测试；事务标记审计 |
| Comparison 正式保存 | 显示 A/B Run、共同机位、风险、逐机位完成度和影响目录；支持 `-WhatIf` | 完整临时目录原子就位，再替换 registry | 恢复 registry 并删除本次 Comparison 目录 | `comparison_record` 三项测试；事务标记审计 |
| 管理注释、代表 Run、封面、显示状态 | 完整候选和 `updated_at` 冲突令牌；支持 `-WhatIf` | 单一 `management.json` 原子替换 | 契约失败恢复旧文件或删除本次新文件 | `management` 候选、冲突、字段与可见性测试；事务标记审计 |
| Prompt/Skill 草稿正文 | 正文/Manifest 双指纹、选择器和草稿生命周期重验；支持 `-WhatIf` | 正文与 Manifest 双文件替换 | 任一校验失败按逆序恢复两份备份 | `draft_editor` 十项测试；Skill 真实隔离保存 |
| 双语/审阅状态 | 显示 Prompt 与 Skill 各自母版规则、双指纹和人工确认；支持 `-WhatIf` | Manifest 与 management 双文件替换 | 双校验失败恢复旧 Manifest 与旧/不存在的 management | `language_workflow_transaction_writes_only_an_isolated_repository`；事务标记审计 |
| 推荐版本 | 预检目标、生命周期、两个文件、双 SHA-256、HEAD 和无关改动隔离；支持 `-WhatIf` | registry + management，随后精确两文件本地历史 | 校验或历史失败恢复两文件；临时索引不污染主暂存区 | 推荐隔离事务测试；本地历史精确文件测试 |
| 发布版本 | 预检硬阻断、唯一证据风险、两个写入文件、三 SHA-256 和 HEAD；支持 `-WhatIf` | Manifest + registry，随后精确两文件本地历史 | 校验或历史失败恢复两文件；不自动推荐 | 发布隔离事务测试；released 拒绝测试 |
| 本地状态、恢复快照、A/B 草稿 | 界面内显示即将保存的偏好或草稿，不改变仓库事实 | Git 忽略目录内临时文件与原子替换 | 写入失败保留旧文件；陈旧对象拒绝覆盖 | `local_state`、`comparison_draft`、`draft_editor` 恢复测试 |

## 3. 项目工作流写入

| 脚本/流程 | 定位 | P8-02 结论 |
|---|---|---|
| `New-MetaPromptVersion.ps1` | Codex 创建下一版所用的项目写入器 | 已改为同盘暂存目录、registry SHA-256 并发复核、目录就位 + registry 原子替换；失败删除目标并恢复 registry |
| `Import-EvaluationRun.ps1` / `Import-EvaluationCase.ps1` | 快速收件内部实现 | 均支持 `-WhatIf`；正式入口必须由 `Invoke-QuickIntake.ps1` 或桌面端事务调用，不作为独立的用户入口 |
| `Invoke-QuickIntake.ps1` | 项目技能和桌面端共用快速收件入口 | 已补脚本自身整组快照/回滚；桌面端仍保留第二层 Rust 事务保护 |
| 模块化、来源图和动作资源脚本 | Codex 维护轨道，不在桌面应用白名单中 | 纳入 PowerShell AST 预览审计；不可变资源写入器逐文件拒绝覆盖，canonical 接管仍需用户另行授权 |

## 4. 独立测试入口

从仓库根目录使用 Windows PowerShell 5.1 执行：

```powershell
./scripts/Test-YuancipuWriteSafety.ps1
```

测试包含：

- 枚举并解析 18 个声明 `SupportsShouldProcess` 的脚本；
- 检查每个脚本存在 `ShouldProcess` 或显式 `WhatIfPreference` 门槛；
- 检查顶层持久化写入不早于预览门槛；
- 检查 12 个应用/项目事务写入器的暂存、备份、校验和回滚标记；
- 隔离执行 `New-MetaPromptVersion.ps1 -WhatIf`，确认目标目录和 registry 字节不变；
- 锁住隔离 registry，令新版本在最终替换处失败，确认版本目录、registry、临时文件和备份全部恢复；
- 隔离执行快速收件 `-WhatIf`，确认 Run、状态和 registry 不变；
- 令快速收件最终仓库校验故意失败，确认新 Run 被删除、registry/状态恢复且来源图仍在。

2026-08-28 结果：126 项检查，0 失败。

## 5. 后续复验路由

- P8-03 在当前真实仓库中走通所有只读与受控写入界面，但正式写入仍使用隔离对象，避免污染用户事实。
- P8-04 已由 `Test-YuancipuReleasedImmutability.ps1` 和独立矩阵证明 released 正文/Manifest/语言状态不可原地修改，同时 management 仍可维护。
- P8-05 专门复验 Git LFS、精确提交、主暂存区和无关工作树保护。
