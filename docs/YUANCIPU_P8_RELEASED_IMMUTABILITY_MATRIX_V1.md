# 元词谱 P8 发布版本不可变回归矩阵 V1

## 1. 不可变边界

`released` 的不可变含义不是“整个版本从此不能管理”，而是正式内容事实不能原地改变：

- Prompt 中文母版、英文同步版不可原地编辑；
- Skill 英文 `SKILL.md`、中文语义审阅文件、引用资料、脚本和资产不可原地编辑；
- `manifest.json` 的生命周期、内容哈希、语言权威和文件包事实不可回退或重写；
- `registry.json` 中该版本的身份、状态、路径和父版本不能被正文编辑入口改变；
- 双语/语义复核状态不能在已发布版本上重新写入。

仍允许更新独立管理事实：版本名称、备注、满意度、迭代总结、代表 Run、家族封面、节点颜色/形状、显示状态和推荐指针。上述操作只能写 `management.json`，或在推荐操作中精确写 `registry.json + management.json`；不得接触正式正文或 Manifest。

## 2. 入口回归矩阵

| 入口 | released 行为 | 自动化或界面证据 | 结果 |
|---|---|---|---|
| 版本树速览 | 显示“正式版 / 不可变”；发布按钮变为禁用的“已发布” | Edge 选择 `MP-ECOM-TROUSERS-001@1.0.0#zh-CN` | 通过 |
| 正文复制与完整详情 | 仍可只读查看、复制中文/英文正文与精确引用；不提供正文编辑 | P8-03 复制反馈 + P8-04 released 速览 | 通过 |
| 草稿选择器 | 不列出 1.0.0；只显示 lifecycle draft | Edge 草稿下拉从 2.0.0 开始；`released_prompt_content_cannot_enter_the_editor` | 通过 |
| Skill 草稿入口 | synthetic released Skill 同样不能进入编辑器 | `released_skill_content_cannot_enter_the_editor` | 通过 |
| Rust 草稿解析器 | registry 和 Manifest 必须同时为 `draft` | `resolve_prompt_draft` 双重状态核验 | 通过 |
| 固定草稿写入器 | 在候选文件、哈希和写入前再次拒绝非 draft registry；随后再核验 Manifest draft | `Set-YuancipuPromptDraftContent.ps1` + 临时目录故障注入 | 通过 |
| 语言复核 | 只允许 draft / release-candidate；released 不能重写同步或语义状态 | Rust 隔离事务 + `Set-YuancipuLanguageWorkflow.ps1` 故障注入 | 通过 |
| 重复发布 | 已发布版本返回 already released；不再次写 registry/Manifest，不建立新历史 | `Publish-YuancipuVersion.ps1` 临时目录实测 | 通过 |
| 管理信息编辑 | 名称、备注、满意度、迭代总结可维护；对话框明确“不改正文、Manifest 或注册表” | Edge 管理对话框 + `released_version_keeps_content_immutable_but_allows_management_annotations` | 通过 |
| 代表 Run、封面和节点外观 | 只写管理引用或本机布局，不改 Run、图片和版本内容 | 速览文案、`management` / `local_state` 既有测试 | 通过 |
| 推荐版本 | 可把 Prompt 或 Skill 设为推荐；只写精确推荐状态，不发布或改正文 | P7 推荐隔离事务；P8-03 Skill 推荐预览 | 通过 |
| Run/Case 收件与评估 | 可继续把新测试证据关联到 released；新增 Run/Case/评分，不改原版本 | P8-03 收件与 Comparison；快速收件隔离事务 | 通过 |
| Codex 创建下一版 | released 只作为父版本；必须确认不同目标版本，任务声明新版本保持草稿 | Edge `1.0.0 → 1.1.0`；`released_parent_only_generates_a_new_draft_task` | 通过 |
| Codex 诊断修复 | 任务文字明确“已发布版本不可原地编辑”；涉及正式内容必须创建补丁草稿 | `build_repair_task_body` 静态断言 | 通过 |
| 新版本脚本 | 拒绝父版本等于目标版本；子 Manifest 强制 draft 并记录 `parent_version`；`-WhatIf` 不创建目录 | `New-MetaPromptVersion.ps1` 临时 released 父版本实测 | 通过 |

## 3. 专用回归入口

从仓库根目录使用 Windows PowerShell 5.1：

```powershell
./scripts/Test-YuancipuReleasedImmutability.ps1
```

2026-08-28 结果：31 项检查，0 失败。测试执行内容包括：

- 静态核验 Rust、固定 PowerShell 写入器和 Codex 任务的 lifecycle 边界；
- 从当前 registry 只读定位真实 released Prompt；
- 在系统临时目录构造最小隔离仓库；
- 直接调用草稿、语言和发布固定脚本；
- 确认 registry 与 Manifest SHA-256 不变，语言拒绝不创建 `management.json`；
- 从 released 父版本运行新版本 `-WhatIf`，确认父版本不变且子目录不存在；
- 完成后只清理已校验位于系统临时目录内的测试目录。

## 4. Rust 与仓库回归

```text
cargo test released -- --nocapture
4 passed; 0 failed

cargo test
92 passed; 0 failed
```

新增的真实隔离事务证明：

1. released Prompt 的 `management.json` 可以新增或更新；
2. 同一操作前后的 registry、Manifest、中文正文和英文正文保持字节一致；
3. 随后的正文编辑、语言状态变更和重复发布均被拒绝；
4. released 父版本只生成新目标版本任务，任务生成前后父目录与 registry 字节一致。

仓库校验结果：元词谱契约 7115 项、完整仓库 1011 项，均 0 警告、0 错误。

## 5. 视觉证据

- `apps/yuancipu-desktop/output/playwright/p8-04-released-management-boundary-960x700.png`
- `apps/yuancipu-desktop/output/playwright/p8-04-released-next-version-960x700.png`

Edge 当前会话为 0 个控制台错误、0 个控制台警告。

## 6. 结论

P8-04 通过。已发布内容在界面、Rust 命令和最终 PowerShell 写入器三层均不可原地修改；独立管理信息、后续测试证据和新版本分支仍可正常维护。下一步进入 P8-05 Git 与 Git LFS 回归。
