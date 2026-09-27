# 元词谱 P8 Windows 便携兼容性报告 V1

## 1. 结论

P8-10 基线通过；P8-11 的 r4、r5、r6a、r6b、r6c 与本轮交互及资源安全修订 r6d，均重新通过同一兼容测试。当前候选包可以在本机 Windows x64 上从包含中文和空格的目录直接解压运行；启动前可用中文检查 WebView2、PowerShell、Git 和 Git LFS，运行时不需要 Node.js、Cargo 或 Rust。

当前用户验收候选仅指 `r6d`；无修订版、`r2—r6c` 以及误封装旧 release EXE 的 `r6` 只保留为历史、问题关闭或失效检查证据，不再作为交付候选。

## 2. 最终候选

| 项目 | 值 |
|---|---|
| 应用版本 | `0.1.0` |
| 目录 | `apps/yuancipu-desktop/output/portable/元词谱-0.1.0-Windows-x64-r6d/` |
| ZIP | `apps/yuancipu-desktop/output/portable/元词谱-0.1.0-Windows-x64-r6d.zip` |
| ZIP 字节数 | `4,960,660` |
| ZIP SHA-256 | `30C5138A80F0739F1FDE1C1BC2833405D9E04B7FB8441CA82F032C2B61AA10FE` |
| EXE 字节数 | `15,159,296` |
| EXE SHA-256 | `4436DDE84A0E6234CC7E179EB469D3792D562B957F5AFC28D6E6911E2507259E` |
| 安装器 | 无；解压即用 |
| 固定 WebView2 | 未内置；使用系统 Evergreen Runtime |
| 代码签名 | 当前未签名 |

目录内包含 `元词谱.exe`、`启动元词谱.cmd`、`检查运行环境.ps1`、`使用说明.txt`、`构建信息.json` 和 `SHA256SUMS.txt`。ZIP 旁另有 `.sha256.txt`。

## 3. 兼容性实测

| 验收项 | 结果 |
|---|---|
| Windows PowerShell 5.1 解析打包器与测试器 | 通过 |
| Windows PowerShell 5.1 执行中文环境预检 | 通过 |
| 中文与空格路径解压 | 通过 |
| 包内 5 个内容文件 SHA-256 | 全部通过 |
| ZIP SHA-256 | 通过 |
| 冷启动就绪 | `460.00 ms` |
| 热启动就绪 | `85.40 ms` |
| 12 秒空闲后应用进程 RSS | `44,146,688 B`，约 `42.10 MiB` |
| 观察期 RSS 变化 | `-94,208 B`，约 `-0.09 MiB` |
| WebView2 进程归属 | 当前 Evergreen 由系统在应用直接子进程树之外托管；独立运行时预检通过 |
| Node/npm/Cargo/rustc 子进程 | `0` |
| 诊断页 960×700 | 7 张检查卡；页面 `960/960`、主区 `856/856`，无横向溢出 |

启动就绪定义为应用专属原生主窗口出现并持续存活；WebView2 可用性由随包环境预检独立确认，不再假定当前 Evergreen 实现一定作为应用的直接子进程出现。测试使用隔离的 `APPDATA`、`LOCALAPPDATA`，并从 `PATH` 中移除 Node 与 Cargo。

本机环境记录：

- Microsoft Edge WebView2 Evergreen `152.0.4191.53`；
- Windows PowerShell 5.1 兼容执行通过，另安装 PowerShell `7.6.4`；
- Git for Windows `2.52.0.windows.1`；
- Git LFS `3.7.1`。

## 4. 本轮发现并关闭的问题

1. 初始包使用 ASCII 写 `SHA256SUMS.txt`，中文文件名被替换成问号。打包器已改为 UTF-8，并保留旧产物而不覆盖。
2. `r2` 中的 `检查运行环境.ps1` 仍是 UTF-8 无 BOM，Windows PowerShell 5.1 会按系统代码页误读中文并解析失败。打包器现在把 PowerShell/说明/元数据/哈希清单稳定写为 UTF-8 BOM。
3. 新增 `-Revision` 参数；同版本兼容性修订生成独立目录和 ZIP，既有验收产物不会被静默覆盖。
4. r3 用户验收发现图片裁切、字号、宽屏利用和动作集编号输入问题；r4 修复后沿用相同 PowerShell 5.1、中文路径、哈希、启动和无开发运行时依赖测试，未引入新的便携兼容问题。
5. r4 第二轮验收发现顶部空间、三层滚动、画布平移和详情操作顺序问题；r5 修复后再次通过相同的便携兼容测试，未新增安装或开发运行时依赖。
6. r5 第三轮验收发现侧栏裁切、画布滚轮/可见滚动条、全局滚动条和 4:3 封面问题。首次生成 `r6` 后发现 EXE 哈希仍与 r5 相同，证明 release 未重编译；该包不覆盖也不作为候选。明确执行 `npm run tauri -- build --no-bundle` 后，新 EXE 哈希变为 `7BAFE6...1FCB2`，再生成并验证 r6a。
7. r6b 增加 Codex 自动迭代总结与用户可编辑覆盖。首次便携探针因当前 Evergreen WebView2 不再表现为应用直接子进程而误报超时；r6a 在同一旧探针下也会复现。测试器已改为检查应用专属主窗口存活，并保留独立 WebView2 环境预检，避免把进程托管变化误判成启动失败。
8. r6c 增加家族显示名称与备注编辑。名称只写独立 `management.json`，不改稳定 Prompt ID、注册表中英文正式标题或任何版本 Manifest；浏览器预览证明家族卡片与版本树即时刷新，隔离 Rust 测试证明正式对象字节不变。
9. r6d 增加 TXT/MD 与文件夹拖入预检、统一深色下拉、无漂移画布相机、动作类型/动作集筛选，以及按动作 ID 保留历史版本的资源聚合。Playwright 验证两份提示词文件均进入预检，“背面”与 `b` 均返回 8 项；资源专项测试 6/6，通过同一便携启动与哈希验收。

## 5. 运行时依赖决策

第一版继续使用系统 WebView2 Evergreen，不内置固定运行时。理由是本机已经可用，Evergreen 可随系统安全更新，且可保持便携包约 4.69 MiB。缺少 WebView2 时，启动预检把它显示为阻断并停止启动。

Git 与 Git LFS 缺失只影响本地历史、推荐/发布和未来同步相关能力，不妨碍只读浏览，因此显示警告而非启动阻断。应用内诊断共检查仓库身份、数据契约、仓库一致性、WebView2、PowerShell、Git 和 Git LFS 七项，失败只显示诊断和 Codex 修复任务，不自行修改系统。

## 6. 可重复命令

从仓库根目录执行：

```powershell
npm run tauri -- build --no-bundle
./scripts/New-YuancipuPortablePackage.ps1 -Revision r6d -WhatIf
./scripts/Test-YuancipuPortablePackage.ps1 `
  -PackageDirectory './apps/yuancipu-desktop/output/portable/元词谱-0.1.0-Windows-x64-r6d' `
  -ZipPath './apps/yuancipu-desktop/output/portable/元词谱-0.1.0-Windows-x64-r6d.zip' `
  -IdleSeconds 12
```

打包器拒绝覆盖既有 `r6d`。需要重新生成时必须先明确重编译 release，再使用新的明确修订名，不能删除或覆盖已有验收证据。

## 7. 全量回归

- TypeScript `npm run check`：通过；
- 前端生产构建：2184 个模块，无构建错误；
- Rust 资源索引专项：6 项通过、0 失败；全量 Rust 为 101 项通过、6 项受未完成 8.0.0 模块契约草稿阻断、1 项显式压力测试忽略；
- 元词谱完整契约：当前受 `MP-ECOM-TOPS-001@8.0.0` 未完成的三份模块契约草稿阻断；Canonical Prep 专项 12 项通过、0 警告、0 错误；
- 完整仓库：1314 项，0 警告，0 错误。
- r6d：TXT/MD 拖入 2/2；“背面”与 `b` 均返回 8 项；滚轮锚点误差小于 0.3 逻辑像素，工具栏中心锚点误差小于 0.7，节点逻辑坐标未变化；浏览器控制台 0 错误、0 警告，release 主窗口和便携环境已实测。详细证据见 `YUANCIPU_P8_R6D_INTERACTION_AND_RESOURCE_FIXES_V1.md`。

## 8. 已知限制

- 当前 EXE 未签名，Windows SmartScreen 可能在部分电脑首次运行时提示；
- 只在当前 Windows x64 电脑完成兼容性实测，未来其他电脑仍需执行随包环境检查；
- 第一版没有安装器、自动更新、中央同步和固定 WebView2；
- 软件管理 Prompt/Skill 迭代，但不调用 Skill，也不内置复杂 AI 评估。

这些限制不阻断 P8-10，通过 P8-11 用户验收和 P8-12 交付记录继续跟踪。
