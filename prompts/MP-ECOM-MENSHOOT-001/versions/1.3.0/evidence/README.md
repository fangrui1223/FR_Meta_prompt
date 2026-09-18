# 本版证据目录

这里保存的是创建 MP-ECOM-MENSHOOT-001@1.3.0#zh-CN / MP-ECOM-MENSHOOT-001@1.3.0#en-US 的历史依据，不是本版模型结果。

- [1.2.0七图同词两次复测](1.2.0-seven-refs-repeat/检查报告.md)：本次直接依据。source为用户的四个原始文件，checksums.json记录文件字节，review-index.json保存当时检查；两图均是同一B提示词重复，不是A/B各一张。报告和局部对比仅用于诊断，不发给GPT作为识图答案。
- 根目录index.json、checksums.json、reasoning-output.txt、candidates/、references/从父版继承，保持原样。其索引记录的是更早的1.0.0测试及当时1.2.0迭代，不能将其中new_prompt_reference当作当前版本。8张references是原始素材池，不代表所有历史调用均接了8张。
- 当前迭代结论见 [iteration-evidence.md](../iteration-evidence.md)。

未登记正式Case/Run，未生成数值评分，未覆盖人工结论。所有原图与生成图由Git LFS跟踪；对比图另存，不修改原图。
