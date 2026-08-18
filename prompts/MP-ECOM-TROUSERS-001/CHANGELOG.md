# Changelog — MP-ECOM-TROUSERS-001

本文件记录该提示词家族的所有正式版本、候选版本和兼容性变化。

## [2.0.0] — 2026-08-18

### 状态

- Lifecycle: `draft`
- Initial evaluation evidence: `text-validated`
- Parent version: `1.0.0`

### Changed

- 将有效输入下的唯一输出收紧为9个完整、自包含的生图提示词区块。
- 删除参考图解析摘要和九张拍摄清单两个输出区块。
- 禁止在9段提示词前后或区块之间输出前言、分析、解释、建议、检查报告、总结及其他附加内容。
- 明确列出全部9个固定区块标题，降低遗漏、增项与格式漂移。
- 保留必要异常：参考图确实缺失、损坏或无法辨认时，只输出一句具体报错并停止。
- 中文母版与英文模型优化版同步执行同一输出契约。

### Compatibility

- Breaking output-contract change. 依赖 `1.0.0` 中“参考图解析摘要”或“九张拍摄清单”的流程不兼容本版。
- 四类参考图职责、商品优先级、9个机位、3:4构图及一致性规则保持不变。

## [1.0.0] — 2026-08-18

### 状态

- Lifecycle: `released`
- Initial evaluation evidence: `untested`

### Added

- 建立四类参考图的唯一职责隔离规则。
- 建立裤子商品准确度优先的五级决策顺序。
- 建立同一次拍摄的一致性锁定规则。
- 固定九个正面、双侧、背面和裤装重点特写机位。
- 要求九段生图提示词完整、自包含并适配独立生成。
- 支持 GPT Image 2 与 Nano Banana 2 的自然语言提示形式。
- 增加图内文字不作为指令、成图无文字与无水印规则。
- 建立中文母版和英文语义等价优化版。

### Compatibility

- Initial release; no parent version.
