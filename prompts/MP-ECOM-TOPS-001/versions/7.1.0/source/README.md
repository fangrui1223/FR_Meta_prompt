# MP-ECOM-TOPS-001@7.1.0 shadow 模块

本目录是7.1.0中英文完整Prompt的字节保真切片，不是新的Prompt版本，也不是当前编辑母版。

- 当前状态：`shadow`。
- 权威内容：上级目录中的`prompt.zh-CN.md`与`prompt.en-US.md`。
- 构建基线：`byte_equal`。
- 模块数量：每种语言8个，顺序见`assembly.json`。
- 本版变化：M10加入批次商品DNA任务，M20加入图2先冻结及图5具体冲突排除，M30建立两遍商品扫描、部件颜色/材质边界与禁止合并规则，M40/M50/M70/M80加入视角和开合状态可见性核验；M60动作卡正文与7.0.0完全不变。
- 正式资源：继续锁定`ACT-POSE-0001—0041@1.0.0`共41张历史动作卡，以及`ASET-TOPS-001@1.0.0`“女装上衣动作集”。
- 资源锁：`resource-lock.json`沿用7.0.0锁定的1个动作集、41个动作卡版本和41个来源资产；本版本仍不引入6.1.0的B07 1.1动作。
- 最近验证：`BUILD-20260911-004`；中英文均与7.1.0完整Prompt逐字节相等，`direct_edit_detected=false`、`blockers=[]`、`validation_state=passed`。
- canonical授权：`not_requested`；禁止把本目录切换为`canonical`、覆盖完整Prompt、发布或更新推荐/正式版本指针。

这些模块由`scripts/modular-prompt/New-ShadowModules.ps1`按冻结行边界从完整Prompt机械切分，使用仓库规范的UTF-8无BOM与LF换行，并保留末尾换行。
