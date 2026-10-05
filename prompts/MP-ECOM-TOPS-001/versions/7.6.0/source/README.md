# 7.6.0 五图基准与可选细节图

父版本：MP-ECOM-TOPS-001@7.4.0#zh-CN / MP-ECOM-TOPS-001@7.4.0#en-US。新草稿：MP-ECOM-TOPS-001@7.6.0#zh-CN / MP-ECOM-TOPS-001@7.6.0#en-US。

图1—5原职责及V01—V28保持，细节图从图6起可选、连续编号且不设提示词侧上限。图序在两个模型中必须一致；末尾直接输入的说明可为中英文，简短用途由模型读图总结，括号内及其他明确强调为硬约束。说明必须由推理模型解析后写入独立下游提示词。

`rules/<language>/`为经审查的双语规则；`frozen/`及`provenance/`保存本次明确授权的7.4.0动作、轮换与资源锁原始快照。`preservation-map.json`逐项记录父模块和变更，`historical-resource-exception.json`记录本次用户授权。`modules/`及完整Prompt只能由版本内组装器生成。

检查：`py -3 -X utf8 prompts/MP-ECOM-TOPS-001/versions/7.6.0/source/build.py`。
重组草稿：同一命令加`--write`；不得重组released版本。

本版例外只适用于7.6.0，不读取当前动作卡，不更改资源规范，不宣称通过当前资源freshness。以后迭代仍执行项目当前资源规则，除非用户再次明确授权。原9个单段输出、3:4、41张动作及轮换、背面20°、身材/皮肤/场景与图5版型规则保留；局部细节输入和不可开启装饰结构规则为新增行为。尚无实际推理输出或生图验证。
