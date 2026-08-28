# MP-ECOM-TOPS-001@6.0.0 shadow 模块

本目录是现有中英文 Prompt 的字节保真切片，不是新的 Prompt 版本，也不是当前编辑母版。

- 当前状态：`shadow`。
- 权威内容：上级目录中的 `prompt.zh-CN.md` 与 `prompt.en-US.md`。
- 构建基线：`byte_equal`。
- 模块数量：每种语言 8 个，顺序见 `assembly.json`。
- 来源状态：P01—P33/B01—B06 共 39 张历史原图已视觉核对并登记；B07/B08 是文字定义动作，其 AI 后补参考经用户确认后作为完整来源证据。41/41 均为 `complete`，同时保留真实来源类型。
- 正式资源：`ACT-POSE-0001—0041@1.0.0` 共 41 张历史动作卡、B07 优化草稿 `ACT-POSE-0040@1.1.0`，以及唯一动作集 `ASET-TOPS-001@1.0.0`“女装上衣动作集”。
- 资源锁：`resource-lock.json` 已锁定 1 个动作集、41 个历史动作卡首版和 41 个来源资产；不锁定 B07 1.1，以保证 6.0.0 行为不变。
- 最近验证：`BUILD-20260828-005` 中英文均与冻结基线逐字节相等，`blockers=[]`、`validation_state=passed`；canonical 仍需用户另行明确授权。
- 禁止：把本目录切换为 `canonical`、覆盖完整 Prompt、发布或更新注册表指针。

这些模块由 `scripts/modular-prompt/New-ShadowModules.ps1` 按冻结行边界从完整 Prompt 机械切分。切分不解码再编码正文，因此保留 UTF-8 字节、混合 LF/CRLF 和末尾换行。
