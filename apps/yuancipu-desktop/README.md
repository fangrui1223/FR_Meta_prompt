# 元词谱桌面应用

本目录是元词谱的 Tauri 2 + React + TypeScript 桌面工程，与仓库中的 Prompt、Skill、Case、Run 和 Comparison 正式数据目录隔离。

## 开发命令

```powershell
npm install
npm run check
npm run build
npm run tauri dev
```

Rust 使用 stable MSVC 工具链。应用的仓库读取和写入必须通过 `src-tauri` 中明确声明的命令；前端不得获得任意 shell 或任意文件系统权限。

`bundle.active` 保持为 `false`，第一版不生成安装器。P8-10 已建立受控 Windows x64 便携目录/ZIP 流程：

```powershell
./scripts/New-YuancipuPortablePackage.ps1 -Revision r3 -WhatIf
./scripts/Test-YuancipuPortablePackage.ps1 `
  -PackageDirectory './apps/yuancipu-desktop/output/portable/元词谱-0.1.0-Windows-x64-r3' `
  -ZipPath './apps/yuancipu-desktop/output/portable/元词谱-0.1.0-Windows-x64-r3.zip'
```

打包脚本默认拒绝覆盖已有产物。便携包使用系统 WebView2 Evergreen；随包 `检查运行环境.ps1` 会以中文检查 WebView2、PowerShell、Git 与 Git LFS。当前 EXE 未签名，详细结果见 `docs/YUANCIPU_P8_PORTABLE_COMPATIBILITY_V1.md`。

## 当前资源与融合工作台

资源库新增“当前资源”和“组合与融合”。结构化字段是动作内容唯一来源；按所选基础规则执行真实 Codex 单卡／批量更新、校验写回及一次撤销。组合保存稳定资源 ID，构建登记双语融合草稿；资源变化只显示待检查。

使用步骤见 [当前资源与融合版本使用说明](../../docs/RESOURCE_COMPOSITION_USER_GUIDE.md)。维护规范见 [资源卡规范](../../docs/RESOURCE_CARD_SPECIFICATION.md)。

## 自适应收件

收件按所选版本分别读取参考图和输出数量。单张成片自动关联唯一结果，支持 1、2、3 张参考图的相应版本；多机位家族继续支持部分测试。实现、兼容性和验收结果见 [自适应收件记录](../../docs/YUANCIPU_ADAPTIVE_INTAKE_IMPLEMENTATION.md)。

## 各版本参考图使用说明

0.2.2起，版本速览和完整详情显示本版参考图顺序与简短操作步骤，可复制并在管理信息中自由编辑。现有77版已逐一补齐；后续读取明确输入契约自动显示，不明确时提示补充。详见 [使用说明维护](../../docs/YUANCIPU_VERSION_USAGE_GUIDE.md) 和 [软件变更记录](CHANGELOG.md)。

## 紧凑工作台

0.2.4起，各页面使用紧凑标题栏，页面介绍可通过右上角“说明”展开。版本树缩放和节点外观工具位于画布右下角；家族列表和各工作台随窗口宽度调整布局。正文、图片和业务操作保留，详见[布局与验收记录](../../docs/YUANCIPU_COMPACT_WORKSPACE.md)。

## 正式版构建与页面验收

正常使用`npm run tauri -- build --no-bundle`。需要直接调用Cargo时，必须先`npm run build`，再在`src-tauri`运行`cargo build --release --offline --features custom-protocol`；普通release构建会被拒绝，避免产物依赖开发服务器。

打包与验收脚本现要求EXE内嵌生产资源自检通过。启动验收还要求真实前端通过IPC写出一次性回执并加载`http://tauri.localhost/`；这不是监听localhost的服务器。测试在隔离设置、无Node/Cargo的PATH与中文解压目录中进行。

0.2.2的`reference-usage-verified`包存在开发地址加载错误，请使用0.2.3。版本说明数据无需重建。
