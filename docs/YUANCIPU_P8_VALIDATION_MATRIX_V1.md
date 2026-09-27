# 元词谱 P8 验证矩阵 V1

## 1. 目的

本文件把 P4—P7 已分散在 Rust、TypeScript、PowerShell 和真实浏览器中的验证证据，整理为 P8 可重复执行的验收矩阵。它只记录验证入口、覆盖边界和结果，不替代产品数据契约或项目计划书。

## 2. P8-01 单元与 Schema 基线

| 验收维度 | 自动化证据 | 关键正向边界 | 关键拒绝边界 | 2026-08-28 结果 |
|---|---|---|---|---|
| 解析与无损往返 | `draft_editor`、`markdownDocumentModel` | 混合 LF/CRLF/CR、UTF-8 BOM、末尾换行、Prompt 与 Skill Markdown | 无效 UTF-8、空正文、NUL、不可逆块往返 | 通过 |
| 稳定引用 | `content`、`codex_task`、`management`、`Test-YuancipuContracts.ps1` | Prompt `#zh-CN/#en-US`、Skill `#skill/#skill-review-zh-CN`、推荐和发布完整引用 | 未登记 ID/版本、路径式版本、选择器与内容类型不匹配 | 通过 |
| 语义化版本 | `codex_task::tests`、Schema/契约检查 | patch/minor/major、父子版本、Prompt→Skill 主版本建议 | 未确认目标、已存在目标、非三段版本、倒退版本 | 通过 |
| 内容哈希与并发 | `draft_editor`、`run_initial_assessment`、`management` | 正文/Manifest/management/registry 双或三指纹写后重读 | 陈旧 SHA-256、正文或 Manifest 外部变化、哈希格式错误 | 通过 |
| 路径与文件边界 | `indexer`、`content`、`resources`、`thumbnail`、`draft_editor` | 已登记相对路径、版本目录包含、仓库内恢复目录 | 绝对路径、`..`、Prefix、仓库/版本目录逃逸、符号链接 | 通过 |
| 状态机 | `management::tests`、发布/推荐事务测试 | Prompt 中文母版→英文同步；Skill 英文母版→中文审阅；draft→released | released 原地编辑、缺少人工语义确认、结构/静态检查失败发布 | 通过 |
| 本机页面状态兼容 | `local_state::tests`、`local-ui-state.schema.json` | `families/tree/resources/compare/intake/drafts/diagnostics` 可恢复 | 旧 `detail` 迁移到 `tree`；未知值回到 `families`，不误报仓库断开 | 通过 |
| 动作集选择契约 | `resources::tests`、动作集图库浏览器流程 | 有序动作卡引用、自动/手动封面、同卡可跨动作集复用 | 空成员禁止保存；封面不属于成员时拒绝 | 通过 |
| Schema 与对象关系 | `scripts/Test-YuancipuContracts.ps1` | 管理注释、Skill Manifest、收件工作区、Comparison、模块化资源及示例 | 必填字段、枚举、日期、稳定 ID、相对路径、哈希、引用关系错误 | 7115 项，0 警告，0 错误 |
| 真实仓库不变量 | `scripts/Test-PromptRepository.ps1` | registry 路径、Prompt/Case/Run/Comparison、LFS、双语、模块化资源锁 | 缺文件、状态不一致、引用失效、发布对象不完整 | 1018 项，0 警告，0 错误 |

## 3. 固定执行命令

从仓库根目录执行：

```powershell
Set-Location apps/yuancipu-desktop
npm run check
npm run build
Set-Location src-tauri
cargo test
Set-Location ../../..
./scripts/Test-YuancipuContracts.ps1
./scripts/Test-PromptRepository.ps1
```

## 4. 当前基线

- TypeScript：`tsc --noEmit` 通过。
- 前端生产构建：2180 个模块转换成功；P8-06 完成职责分包，最大块为 192.97 kB，原 554.37 kB 主入口警告已关闭，最终无构建警告。
- Rust：100 项通过，0 失败；另有 1 项 P8-07 真实图片压力测试按需显式运行。
- 元词谱契约：7115 项检查，0 警告，0 错误。
- 完整仓库：1018 项检查，0 警告，0 错误。
- PowerShell 5.1：打包器、便携测试器和随包中文环境预检均通过。

## 5. 后续 P8 路由

- P8-02：逐个写入脚本验证 `WhatIf`、并发失败和事务回滚。
- P8-03：已由 `YUANCIPU_P8_CURRENT_REPOSITORY_E2E_MATRIX_V1.md` 固定真实对象界面与隔离事务证据。
- P8-04：已由 `YUANCIPU_P8_RELEASED_IMMUTABILITY_MATRIX_V1.md` 固定界面、Rust 与最终 PowerShell 三层不可变证据。
- P8-05：已由 `YUANCIPU_P8_GIT_LFS_MATRIX_V1.md` 固定 91/91 图片 LFS、43 项精确提交/并发/冲突隔离证据；第一版中央同步仍不实现。
- P8-06：已由 `YUANCIPU_P8_TREE_PERFORMANCE_MATRIX_V1.md` 固定 50 节点、49 条边、持续缩放/选择/切换/滚动/拖动和生产分包证据。
- P8-07：已由 `YUANCIPU_P8_IMAGE_CACHE_PRESSURE_MATRIX_V1.md` 固定 159 张/463.83 MiB 真实图片、4 worker、缓存淘汰、损坏/并发边界及累计 1200 次大图循环证据。
- P8-08：已由 `YUANCIPU_P8_LIGHT_VISUAL_ACCEPTANCE_V1.md` 固定七个主页面、正常/空/失败/阻断状态、三类主要对话框、嵌套大图焦点和 960/1280 双视口证据；本轮关闭主按钮换行与模态焦点逃逸两项缺陷。
- P8-09：已由 `YUANCIPU_P8_DARK_VISUAL_ACCEPTANCE_V1.md` 固定深色版本树、完整详情、A/B 风险与逐机位工作区证据；主/次/强调文字对比度、真实键盘焦点、零溢出和控制台均通过。
- P8-10：已由 `YUANCIPU_P8_PORTABLE_COMPATIBILITY_V1.md` 固定便携包、中文/空格路径、PowerShell 5.1、WebView2、冷/热启动、RSS 和无开发环境依赖证据；P8-11 r4、r5、r6a 均使用同一入口复验通过。
- P8-11：r3 首轮问题由 `YUANCIPU_P8_R3_ACCEPTANCE_FIXES_V1.md` 固定，r4 第二轮问题由 `YUANCIPU_P8_R5_INTERACTION_FIXES_V1.md` 固定，r5 第三轮问题由 `YUANCIPU_P8_R6_CANVAS_AND_VISUAL_FIXES_V1.md` 固定；`YUANCIPU_P8_USER_ACCEPTANCE_V1.md` 已切换到 r6a，仍必须由用户确认核心流程、流畅度和审美，不以自动化代替。
- P8-12：待 P8-11 关闭后生成第一版最终交付记录。
