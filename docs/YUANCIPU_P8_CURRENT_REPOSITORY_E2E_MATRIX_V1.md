# 元词谱 P8 当前仓库端到端验收矩阵 V1

## 1. 验收目标与安全边界

P8-03 验证第一版主流程能够围绕当前 `FR_Meta_prompt` 仓库中的真实家族、版本关系、Run、Case 和图片工作。验收采用三层证据：

1. Edge 中使用当前仓库预览索引验证完整交互、中文文案、状态门禁和视觉布局；
2. Rust 直接读取当前仓库或在系统临时目录复制最小对象，执行真实文件事务；
3. PowerShell 写入安全矩阵复用 P8-02 的 `-WhatIf` 与故障注入结果。

正式写入只发生在系统临时隔离仓库或浏览器临时状态中。没有修改用户现有 Prompt、Case、Run、Comparison、图片或推荐/发布指针，没有执行 Git 暂存、提交、拉取或推送。

## 2. 主流程验收结果

| 流程 | 真实对象/场景 | 关键验收点 | 结果 |
|---|---|---|---|
| 家族与版本树 | `MP-ECOM-TROUSERS-001`、`MP-ECOM-TOPS-001` | 独立家族、由下往上演进、Prompt/Skill 节点、当前/推荐标记、自定义颜色与形状入口 | 通过 |
| Prompt 复制 | `MP-ECOM-TROUSERS-001@10.0.0` | 中文正文、英文正文和精确版本引用分别复制；成功反馈互不混淆 | 通过 |
| Skill 浏览与复制 | Skill 11.0.0/12.0.0 预览对象 | 英文 `SKILL.md` 母版、中文审阅版、`#skill` 精确引用、只管理不执行说明 | 通过 |
| 版本完整详情 | 10.0.0 + `RUN-20260825-001` + `CASE-ECOM-TROUSERS-005@1.0.0` | 优先九宫格/代表 Run；参考图与九张生成图同页；机位 01—09 可逐张复制实际生图提示词；Prompt 增删差异可展开 | 通过 |
| 图片与 Run 收件 | 裤装家族与 12 个版本选择项 | 必须先选家族和关联版本；同版本允许多 Run、各自 Case/参考图；参考图/生成图分区拖入；思考模型 TXT/MD 入口；批次、模型、平台、日期、变体码和备注齐全 | 通过 |
| 收件字段记忆 | `gpt5.6`、`runninghub.cn`、`gpt image 2`、`V01` | 思考模型、生图平台和生图模型恢复上次值，仍可修改；日期和整组备注独立 | 通过 |
| Skill 收件 | `MP-ECOM-TROUSERS-001@12.0.0#skill` → 12.1.0 | 只读取文件夹；要求英文 `SKILL.md`；不安装、不调用、不执行；只创建未登记工作台；可生成带父版本、目标版本和双语职责的 Codex 任务文字 | 通过 |
| A/B 受控检查 | `RUN-20260818-001` ↔ `RUN-20260825-001` | 正确发现 Case、模型、覆盖率和机位重合四类风险；4 个共同机位、5 个单侧机位；风险确认后仍允许比较 | 通过 |
| 逐机位与整组汇总 | A 1.0.0 ↔ B 10.0.0 | 4/4 共同机位均保存 A/B/相当和一句原因；整组结论为 B 2、A 1、相当 1；总体备注和下一版要求可保存并在重新加载后恢复 | 通过 |
| 正式 Comparison | 浏览器临时 `CMP-20260828-001` | 证据不足时按钮禁用；4/4 后创建并重新打开；显示稳定路径与风险快照；真实仓库不存在该目录 | 通过 |
| Skill 草稿 | `MP-ECOM-TROUSERS-001@12.0.0#skill` | 英文母版和中文审阅文件分离；Markdown 块编辑；1.8 秒恢复点；保存后静态检查与中文语义复核重置为待处理 | 通过 |
| 推荐版本 | Skill 12.0.0 浏览器临时状态 | 未发布风险明确；必须勾选确认；推荐徽标与速览状态更新；不发布版本 | 通过 |
| 发布版本 | Skill 12.0.0 正常与阻断预览 | 评估证据不足是唯一可人工确认风险；中文复核待处理和 `SKILL.md` 静态失败均为不可覆盖阻断，阻断态不显示确认发布按钮 | 通过 |

## 3. 自动化与事务证据

### 3.1 当前轮定向 Rust 结果

```text
cargo test isolated -- --nocapture
6 passed; 0 failed
```

覆盖：快速收件、Run 人工初评、Skill 未登记工作台、语言状态、推荐精确两文件事务和发布风险覆盖事务。后两项在真实临时 Git 仓库中执行，分别运行超过 60 秒后成功完成。

```text
cargo test comparison -- --nocapture
9 passed; 0 failed
```

覆盖：真实 Run 受控风险、共同机位、A/B 本机草稿原子往返、缺少原因拒绝、正式 Comparison 完整证据要求、已登记记录列表和重新打开。

```text
cargo test skill_save_is_atomic_and_invalidates_static_and_semantic_release_gates -- --nocapture
1 passed; 0 failed
```

覆盖：Skill 正文与 Manifest 原子保存、内容哈希更新、静态检查和中文语义复核失效。

### 3.2 复用基线

- P8-01：Rust 90/90、元词谱契约 7115/7115、完整仓库 1011/1011。
- P8-02：Windows PowerShell 5.1 写入安全 126/126。
- 当前 Edge 会话：0 个控制台错误、0 个控制台警告；仅有 React DevTools 开发提示。

## 4. 真实仓库零污染复核

- 浏览器创建 `CMP-20260828-001` 后，`evaluations/comparisons/CMP-20260828-001` 在真实仓库中不存在。
- Git 状态没有出现该 Comparison 或新评估目录。
- 浏览器中的草稿保存、推荐和发布结果均为预览状态；真正的写入行为由隔离 Rust 事务覆盖。
- P8-03 没有运行 `git add`、`git commit`、`git pull` 或 `git push`。

## 5. 视觉证据

- `apps/yuancipu-desktop/output/playwright/p8-03-comparison-formal-reopen-960x700.png`
- `apps/yuancipu-desktop/output/playwright/p8-03-intake-version-association-960x700.png`
- `apps/yuancipu-desktop/output/playwright/p8-03-skill-draft-gates-960x700.png`
- `apps/yuancipu-desktop/output/playwright/p8-03-skill-publication-blocked-960x700.png`

## 6. 环境限制与结论

本轮两次初始化 Codex Windows Computer Use 均在应用启动前失败，错误为 Windows sandbox helper 的 `setup refresh` 故障。该故障同时影响本地图片查看工具，不是元词谱运行错误。为避免把环境故障误判成产品缺陷，本轮使用 Edge 全交互 + Rust 真实隔离事务完成 P8-03；原生便携窗口、WebView2 和目标电脑兼容性仍在 P8-10 独立复验。

结论：P8-03 验收通过，可以进入 P8-04 发布版本不可变回归。
