# MP-ECOM-TOPS-001@7.2.1 shadow 模块

本目录是7.2.1中英文完整Prompt的字节保真切片，不是新的Prompt版本，也不是当前编辑母版。

- 当前状态：`shadow`。
- 权威内容：上级目录中的`prompt.zh-CN.md`与`prompt.en-US.md`。
- 构建基线：`byte_equal`。
- 模块数量：每种语言8个，顺序见`assembly.json`。
- 本版唯一行为变化：基于`RUN-20260912-001`第06张用户反馈，将06—07背面机位的头部相对躯干水平偏转从约30°收紧为不得超过20°的硬上限；后脑与后侧轮廓必须占主导，不得形成可读完整侧脸。
- 约束优先级：若B卡定性文字可被误解为更大偏转，20°硬上限优先；仅缩小头部角度，保留B卡原生躯干、手势、承重、表情、发丝状态和景别。
- 保持不变：7.2.0的`ZIPPER_DNA`、图1—图5职责、六项锁、H/T与F池、B01—B08正文和顺序、`V01—V28`轮换、图4视觉母版及全部成像规则。
- 正式资源：继续锁定`ASET-TOPS-001@1.1.0`、`ACT-POSE-0001—0039@1.0.0`、`ACT-POSE-0040@1.1.0`与`ACT-POSE-0041@1.0.0`，以及41个来源资产。
- 最近验证：`BUILD-20260912-001`；中英文均与7.2.1完整Prompt逐字节相等，`direct_edit_detected=false`、`blockers=[]`、`validation_state=passed`。构建器仅提示既有换行基线保留警告，不影响字节一致性。
- canonical授权：`not_requested`；禁止把本目录切换为`canonical`、覆盖完整Prompt、发布或更新推荐/正式版本指针。

这些模块由`scripts/modular-prompt/New-ShadowModules.ps1`按冻结行边界从完整Prompt机械切分，使用仓库规范的UTF-8无BOM与LF换行，并保留末尾换行。