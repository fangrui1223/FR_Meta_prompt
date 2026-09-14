# MP-ECOM-TOPS-001@8.0.0 模块化源母版

源码状态为 canonical，仅适用于本版本；Prompt生命周期仍为 draft。规则源码、结构化机位/轮换/条件数据、资源锁共同决定产物。完整中英文Prompt及40/60模块由构建器生成，不能直接编辑。

标准产物固定为 V01 + FIT-TOPS-BASE-001@1.0.0，明确是商品原生基线而非宽松卡。日常请在元词谱选择具体版型和V码后导出。首张参考型宽松卡待用户上身图。

构建：scripts/modular-prompt/Build-BatchPlanner.ps1；导出：scripts/modular-prompt/Export-BatchMetaPrompt.ps1；验证：scripts/modular-prompt/Test-BatchPlanner.ps1。

模块修改须完成双语语义审核并更新 bilingual-review.json 的审核哈希，再为后续新版本构建。完整产物哈希只能说明重建一致，不能证明出图质量。详细需求、依据、限制与验收见 docs/TOPS_8_0_0_IMPLEMENTATION_RECORD.md。
