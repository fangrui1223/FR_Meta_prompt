# 历史与本轮证据说明

本目录保存 `MP-ECOM-MENSHOOT-001` 的历史迭代材料和5.0.0用户反馈截图。它们用于追溯规则来源，不自动构成当前版本生成结果。

- `5.0.0-user-feedback/`：本轮直接依据。两张用户提供的推理输出截图分别展示第一阶段详细主样片提示词和第二阶段较短扩展提示词。它们不是参考图、不是生图结果、不是正式Case/Run，也没有数值评分；解释见该目录 `review.md`。
- `1.4.0-four-outputs/`：1.5.0迭代的直接历史依据，含四份原始推理输出、两张既有结果、七张原始参考及哈希清单；模型身份未完整提供，不构成四模型同条件生图比较。
- `1.3.0-order-and-observation/`：继承的1.3.0排序与误识别测试原始记录。
- `1.2.0-seven-refs-repeat/`：继承的1.2.0七图重复测试。
- 根目录 `index.json`、`checksums.json`、`reasoning-output.txt`、`references/` 和 `candidates/`：更早1.0.0测试及当时1.2.0迭代的历史记录，保留原文；其旧引用和旧D编号不属于当前接口。

接图以5.0.0母版和 `fixed-reference-interface.json` 为准，不从历史证据选择素材。当前迭代解释见 `../iteration-evidence.md`。原始证据不作为预填商品答案发送给模型，未虚构正式Case/Run、模型测试或人工数值评分。
