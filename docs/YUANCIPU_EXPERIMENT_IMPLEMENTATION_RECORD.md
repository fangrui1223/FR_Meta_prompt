# 试验工作台 0.2.0 实施与交付记录

日期：2026-09-27。依据用户“好的，确认执行计划书”，完成H1及E1—E9。此次验收证明软件行为与资料保护，不代表任何提示词已经达到用户满意的视觉效果。

## 交付入口

- 软件：`apps/yuancipu-desktop/output/portable/元词谱-0.2.0-Windows-x64-experiment-workbench/启动元词谱.cmd`。
- EXE：同目录`元词谱.exe`，18,362,880字节。
- ZIP：`apps/yuancipu-desktop/output/portable/元词谱-0.2.0-Windows-x64-experiment-workbench.zip`，5,952,504字节。
- EXE SHA-256：`601FE8739E8B6E083AC477E66EADAC9656DD055F812899BDF6C049791212702D`。
- ZIP SHA-256：`4EF9E382566E95627EEB0A8502A430F5BD3E96D34D0A704022510C13A3BEA8E0`。
- [使用说明](YUANCIPU_EXPERIMENT_USER_GUIDE.md)、[实施计划](YUANCIPU_EXPERIMENT_WORKBENCH_PLAN.md)、[数据契约](YUANCIPU_EXPERIMENT_CONTRACT_V1.md)、[界面验收](YUANCIPU_EXPERIMENT_UI_VALIDATION.md)。

包及缓存按精确规则被Git忽略，源码与构建脚本进入Git。旧包保留；构建前旧release EXE另存在`.fr-meta-prompt/implementation-20260927/pre-0.2.0/`。这是本机保存，不是异地备份。

## 结果与实现

日常试验连续改稿、追加图片、整轮评分，确认方向后由AI改稿。每次改稿保留内部修订，只有主动保留才生成版本树节点。批次绑定实际稿和参考组；同镜头重试、重复文件名和中途换参考都不覆盖旧证据。

资源型试稿使用现有组合编译器预览，不修改父版或登记临时版本。规则编辑与当前资源刷新会产生新内部稿；保留前复核当前依赖，实际执行稿另存全文和资源快照。归档主稿与每批实际稿分开标识，人工整轮评级不换算成逐Run或单稿评级。

整轮保留包含全部图片、参考、执行稿、评价和讨论，提交器使用独立索引、共享元数据语义投影、LFS对象验证及提交前HEAD/分支/资料复核。失败保留固定计划与证据；已提交恢复索引，未提交且依赖变化时只解除可证明属于自己的锁。复制恢复生成可继续修改的新试验，旧记录仍可追溯。

保存总览区分当前试验、历史待完成、旧记录与技术变化。版本树可默认聚焦主动保留成果，仍能切回历史；隐藏行为在相关列表与选择入口一致。没有启用自动删除，没有把未评分的历史资料补成已评分。

## H1历史整理

- 软件基础：`80588ec80a465c151e64bf00e9f2aedd99b92141`，206文件。
- 历史业务：`546fcdffa7113929e908cf0d3bf80d7ad5e08440`，802文件。
- 完整恢复副本：4396文件、3,705,858,249字节，逐文件哈希核对，位于`.fr-meta-prompt/implementation-20260927/historical-before/`。
- 26个待提交Run及相关10组Case按现状保存；未补评分、未改发布状态。核实实际提交和无后续改动后，才清除本机pending标记。
- 251张新增业务/输出图片的Git LFS指针、实际对象和原图哈希一致。技术缓存仅忽略，不删除原始资料。

## 实际验收

| 检查 | 结果与范围 |
|---|---|
| TypeScript与生产前端 | `npm run check`、发行构建中的`tsc && vite build`通过 |
| Rust库测试 | 195项中190个非忽略测试最终全部通过；5项默认忽略。完整运行后的2项管理事务因当时并发修改测试脚本而遇到Git short-read，源码冻结后管理模块18项全部重跑通过，未修改断言绕过事务保护 |
| Rust示例 | `cargo check --locked --examples`通过 |
| 真实Codex | `experiments_ai::tests::codex_live_synthetic_discussion`显式执行通过；合成文字、零图片，讨论后稿件不变。候选/取消/过期保护由隔离provider测试验证，没有宣称已执行真实视觉优化验收 |
| 普通原生链路 | `Test-YuancipuExperimentNative.ps1`65项通过：5次内部改稿不生5个正式版，3+4补图、中途换参考、旧批次补图、121张单批导入、整轮评分、结束恢复、完整130张归档、用户暂存和脏registry保护、LFS校验 |
| 资源原生链路 | `Test-YuancipuExperimentResource.ps1`80项通过：以`MP-ECOM-TOPS-001@8.1.16#zh-CN`及同步英文为明确父版，在隔离仓库修改规则及当前卡；必要未提交卡进入保留提交，无关卡保持未提交，父版逐文件哈希不变，目标资源新鲜度通过 |
| 当前资源脚本回归 | `Test-MetaPromptResourceIteration.ps1 -ParentVersion 8.1.16`22项通过。旧默认8.1.2绑定已归档卡，预检正确拒绝；未恢复旧卡或修改历史来让旧默认通过 |
| 新Git事务 | `Test-YuancipuExperimentHistory.ps1`32项通过，含锁前/锁后/CAS后恢复、资源变化、外来锁、分支变化、共享元数据投影、CRLF及用户暂存意图保护 |
| 真实复制恢复 | 在隔离夹具暂时移开历史保存脚本，制造pending；原生命令`fork_pending`保留旧证据、复制图片并允许新修订，通过后恢复夹具脚本 |
| 项目校验 | `Test-PromptRepository.ps1`4410项，0警告/0错误 |
| 契约校验 | `Test-YuancipuContracts.ps1`25030项，0警告/0错误 |
| 安全回归 | 写入安全138项、已发布不可变31项、原Git/LFS安全43项通过 |
| 界面 | Edge/Playwright的普通与异常流程、有效PNG文件选择和浏览器拖放、键盘与焦点、浅/深色及CSS150%通过；详见独立界面记录 |
| 发行构建 | `npm run tauri -- build --no-bundle`通过，0.2.0四处版本一致 |
| 便携交付 | `Test-YuancipuPortablePackage.ps1`通过：包内5个哈希、ZIP、中文路径解压、Windows PowerShell 5.1预检、冷/热启动；主窗口就绪约445/114ms，运行无需Node/Cargo |
| 发行版原生重开 | 使用最终便携EXE及显式进程等待读取隔离保存记录，确认0.2.0、历史完成及130张结果完整；两个原生测试脚本的调用辅助函数也验证了GUI发行版输出读取 |

普通原生夹具：`.fr-meta-prompt/test-n-89fc08b340ca/`；资源夹具：`.fr-meta-prompt/test-r-f6fb1e986b9a/`；事务夹具：`.fr-meta-prompt/yuancipu/test-sandboxes/history-1cfa87cf96ed430087abdd815ad4db2e/`。夹具中的评级、版本及提交仅是测试数据，不属于用户真实成果。

本轮修复了Git长路径读取、Windows PowerShell模块/UTF-8兼容、LFS导出已展开原图的识别和中断恢复。导出临时关闭LFS smudge，验证图片用硬链接读取实际对象，避免每次保留复制全部历史图片。

## 验证边界与保留限制

- 实际生图仍由RunningHub、ComfyUI完成；软件不评定用户是否满意，不自动宣称稳定性。
- 原生Windows拖放、真实系统150%DPI、目录选择器没有通过UI自动化实测；浏览器交互与原生命令链路分别验证，不能互相替代。
- 单图上限100MiB/一亿像素，导入按16张分批；归档每60张映射一个内部Run。现有仓库的通用Run契约仍使用每日3位序号，同日1000个Run涉及旧收件、对比及管理规则整体升级，不在本轮扩展范围。
- 尚未保留的试验为Git忽略的本机资料；不自动清理，也不等于已备份到远程。此轮只提交本地Git，没有推送。
- 默认忽略的真实业务写入、资源AI更新和大规模历史图片压力测试未擅自执行；新增真实Codex连接测试已单独执行。
