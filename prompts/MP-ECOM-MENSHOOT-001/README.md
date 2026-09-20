# 四图男装成组拍摄与样片扩展

Prompt ID：MP-ECOM-MENSHOOT-001。约8张成片：主样片确认 → 扩展验证 → 独立补齐整组。

## 当前入口
- [MP-ECOM-MENSHOOT-001@1.6.0#zh-CN](versions/1.6.0/prompt.zh-CN.md)
- [MP-ECOM-MENSHOOT-001@1.6.0#en-US](versions/1.6.0/prompt.en-US.md)
- [首次使用](versions/1.6.0/quick-start.zh-CN.txt) / [每轮续接](versions/1.6.0/next-turn.zh-CN.txt)
- [RunningHub说明](versions/1.6.0/runninghub-guide.zh-CN.md) / [English](versions/1.6.0/runninghub-guide.en-US.md)
- [任务模板](versions/1.6.0/templates.zh-CN.md) / [English](versions/1.6.0/templates.en-US.md)
- [参考接口](versions/1.6.0/fixed-reference-interface.json) / [续接包结构](versions/1.6.0/resume-packet.schema.json)
- [复测方法](versions/1.6.0/test-protocol.zh-CN.md) / [English](versions/1.6.0/test-protocol.en-US.md)
- [迭代依据](versions/1.6.0/iteration-evidence.md)

1.6.0为普通非资源型双语draft，未发布、未推荐、尚未模型实测。面向每次重新调用的RunningHub操作：固定母版＋最新续接包＋本轮简短操作＋真实图片。明确“批准并继续”后同轮进入下一阶段；流程维护修订、候选、批准和收片记录。两次人工样片批准与最终选片保留。原结构化输入及关键输出路径继续兼容。

固定图1模特、图2产品正背合图、图3搭配、图4场景；图5起可选细节由用户声明，完整原图顺序不变；扩展仅末尾追加批准A01为图N+1。V01和审核候选不进入生图。没有细节或局部看不清可继续出词，未知不能伪装通过；缺真实附件或批准须处理。补图后自动更新修订并回PLAN。不填写平台上限、画幅或分辨率。

无动作卡/版型卡绑定。本次仅改善交互契约，尚未证明节省时间、阶段执行稳定性或视觉改善。历史证据和旧版本保留。未接自动工作流时，复制续接包、上传图片和执行生图仍由用户完成。

历史版本：[1.0.0](versions/1.0.0/prompt.zh-CN.md) · [1.1.0](versions/1.1.0/prompt.zh-CN.md) · [1.2.0](versions/1.2.0/prompt.zh-CN.md) · [1.3.0](versions/1.3.0/prompt.zh-CN.md) · [1.4.0](versions/1.4.0/prompt.zh-CN.md) · [1.5.0](versions/1.5.0/prompt.zh-CN.md)。
