# MP-ECOM-TOPS-001@7.2.0 shadow 模块

本目录是7.2.0中英文完整Prompt的字节保真切片，不是新的Prompt版本，也不是当前编辑母版。

- 当前状态：`shadow`。
- 权威内容：上级目录中的`prompt.zh-CN.md`与`prompt.en-US.md`。
- 构建基线：`byte_equal`。
- 模块数量：每种语言8个，顺序见`assembly.json`。
- 本版变化：M10/M20/M30/M40/M50/M70/M80增加图2拉链三分区扫描、`ZIPPER_DNA`子部件独立颜色/材质/数量/位置/边界锁、撞色作用域与可见性核验；禁止用“红色拉链/撞色拉链”等统称扩散颜色。
- 动作变化：M60只把B01—B08完整替换为`MP-ECOM-TOPS-001@6.1.0`的背面动作；H/T主动作、F池、`V01—V28`公式保持7.1.0不变。M40/M50/M80在动作卡外增加背面头部相对躯干约30°上限、视线离开镜头、禁止露脸式回望与额外扭身。
- 视觉母版：图4固定视觉母版、视觉兼容与落地规则保持7.1.0逐字节不变；用户报告的04背景问题本版有意暂缓。
- 正式资源：锁定`ASET-TOPS-001@1.1.0`、`ACT-POSE-0001—0039@1.0.0`、`ACT-POSE-0040@1.1.0`与`ACT-POSE-0041@1.0.0`，以及41个来源资产。
- 最近验证：`BUILD-20260911-006`；中英文均与7.2.0完整Prompt逐字节相等，`direct_edit_detected=false`、`blockers=[]`、`validation_state=passed`。构建器仅提示既有换行基线保留警告，不影响字节一致性。
- canonical授权：`not_requested`；禁止把本目录切换为`canonical`、覆盖完整Prompt、发布或更新推荐/正式版本指针。

这些模块由`scripts/modular-prompt/New-ShadowModules.ps1`按冻结行边界从完整Prompt机械切分，使用仓库规范的UTF-8无BOM与LF换行，并保留末尾换行。