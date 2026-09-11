# MP-ECOM-TOPS-001@7.0.0 shadow 模块

本目录是7.0.0中英文完整Prompt的字节保真切片，不是新的Prompt版本，也不是当前编辑母版。

- 当前状态：`shadow`。
- 权威内容：上级目录中的`prompt.zh-CN.md`与`prompt.en-US.md`。
- 构建基线：`byte_equal`。
- 模块数量：每种语言8个，顺序见`assembly.json`。
- 五图变化：M10新增必填图5及职责隔离，M20新增版型优先级，M30新增商品与版型锁，M40/M50/M70/M80同步版型冻结、背面一致性和输出自检；M60动作卡正文保持6.0.0不变。
- 正式资源：继续锁定`ACT-POSE-0001—0041@1.0.0`共41张历史动作卡，以及`ASET-TOPS-001@1.0.0`“女装上衣动作集”。
- 资源锁：`resource-lock.json`锁定1个动作集、41个动作卡版本和41个来源资产；因父版本明确为6.0.0，本版本不引入6.1.0的B07 1.1动作。
- 最近验证：`BUILD-20260911-003`中英文均与7.0.0完整Prompt逐字节相等，`direct_edit_detected=false`、`blockers=[]`、`validation_state=passed`。
- canonical授权：`not_requested`；禁止把本目录切换为`canonical`、覆盖完整Prompt、发布或更新推荐/正式版本指针。

这些模块由`scripts/modular-prompt/New-ShadowModules.ps1`按冻结行边界从完整Prompt机械切分，使用仓库规范的UTF-8无BOM与LF换行，并保留末尾换行。
