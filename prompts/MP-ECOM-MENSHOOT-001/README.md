# 四图男装成组拍摄与样片扩展

Prompt ID：MP-ECOM-MENSHOOT-001。规划约8张男装成片，先确认主样片，再验证并独立扩展。

## 当前入口

- [MP-ECOM-MENSHOOT-001@1.4.0#zh-CN](versions/1.4.0/prompt.zh-CN.md)
- [MP-ECOM-MENSHOOT-001@1.4.0#en-US](versions/1.4.0/prompt.en-US.md)
- [固定接口](versions/1.4.0/fixed-reference-interface.json)
- [RunningHub说明](versions/1.4.0/runninghub-guide.zh-CN.md) / [English guide](versions/1.4.0/runninghub-guide.en-US.md)
- [任务模板说明](versions/1.4.0/templates.zh-CN.md) / [English forms](versions/1.4.0/templates.en-US.md)
- [复测方法](versions/1.4.0/test-protocol.zh-CN.md) / [Retest protocol](versions/1.4.0/test-protocol.en-US.md)
- [迭代依据](versions/1.4.0/iteration-evidence.md)

1.4.0为普通非资源型双语draft，未发布、未推荐。按用户要求锁定原始7张：1模特、2产品正背合图、3搭配、4场景、5领口、6下摆、7面料。GPT分析与生图共用顺序，禁止删减、重排、改号。扩展仅追加已批准主样片A01为图8。

原图决定商品事实；批准样片决定版型和摄影风格。具体商品观察仍由GPT从当前图片完成，不写入母版。参考上限、画幅和分辨率继续不作必填或就绪前提。原有两次人工批准保留，V01只用于GPT检查；本版可执行修正使用同接口重生，不增加编辑底图。

## 证据与限制

1.3.0测试同时存在GPT生图附件重排与实际固定接线不一致、局部结构被过度解释为衣身装饰两类问题。固定接口只针对前者及其操作衔接，不能宣称后者已经解决。

1.4.0尚未实际调用模型。历史原始材料保持不变，未虚构正式Case/Run、数值评分或人工批准。普通非资源型家族，无动作卡/版型卡绑定。

历史版本：[1.0.0](versions/1.0.0/prompt.zh-CN.md) · [1.1.0](versions/1.1.0/prompt.zh-CN.md) · [1.2.0](versions/1.2.0/prompt.zh-CN.md) · [1.3.0](versions/1.3.0/prompt.zh-CN.md)。
