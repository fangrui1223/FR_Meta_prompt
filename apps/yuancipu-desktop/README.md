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
