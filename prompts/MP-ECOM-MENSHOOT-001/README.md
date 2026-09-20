# 四图男装成组拍摄与样片扩展

Prompt ID：MP-ECOM-MENSHOOT-001。默认8张成片：主样片确认一次 → 直接输出余下7个镜头；复用首次成功样片对应的产品JSON。

## 当前入口
- [MP-ECOM-MENSHOOT-001@2.0.0#zh-CN](versions/2.0.0/prompt.zh-CN.md)
- [MP-ECOM-MENSHOOT-001@2.0.0#en-US](versions/2.0.0/prompt.en-US.md)
- [首次指令](versions/2.0.0/quick-start.zh-CN.txt) / [确认样片后](versions/2.0.0/next-turn.zh-CN.txt)
- [逐步复制卡](versions/2.0.0/templates.zh-CN.md) / [English](versions/2.0.0/templates.en-US.md)
- [RunningHub说明](versions/2.0.0/runninghub-guide.zh-CN.md) / [English](versions/2.0.0/runninghub-guide.en-US.md)
- [参考接口](versions/2.0.0/fixed-reference-interface.json) / [产品JSON结构](versions/2.0.0/product-archive.schema.json)
- [复测方法](versions/2.0.0/test-protocol.zh-CN.md) / [English](versions/2.0.0/test-protocol.en-US.md)
- [迭代依据](versions/2.0.0/iteration-evidence.md) / [校验记录](versions/2.0.0/validation.md)

2.0.0是普通非资源型双语draft，未发布、未推荐、尚未模型实测。父版本1.6.0保留。新契约移除独立扩展验证及第二次样片批准，取消日常批次/修订/候选ID/批准表与续接台账。输出是单独的产品JSON代码块和每镜头可直接复制的text代码块，不再是整份嵌套JSON；这是不兼容升级。

每次独立GPT调用带完整母版、真实图片及一句话要求；后续再带产品JSON和选中的已确认A01。产品JSON保存有来源的商品事实、未知项及少量沿用设置，不需要用户编辑；有明确原图证据才能纠错。相关特征必须写入每条生图词。默认一个镜头同词独立运行2次、每次1张，不再按候选ID查找两份词。

固定图1模特、图2产品正背合图、图3搭配、图4场景；图5起可选细节按用户实际声明。完整原图顺序不变，扩展只在末尾追加A01。没有细节或局部不清可继续，未知不冒充验证通过；缺真实附件/明确样片选择时处理具体缺项。补换原图后重做主样片，仍只有一次确认。

无动作卡/版型卡绑定。历史证据不代表2.0.0效果；减少了流程中的手工字段和一道批准，但商品稳定性、实际耗时和执行可靠性仍待实测。图片连接、代码块复制、生图执行和保存仍由用户完成。

历史版本：[1.0.0](versions/1.0.0/prompt.zh-CN.md) · [1.1.0](versions/1.1.0/prompt.zh-CN.md) · [1.2.0](versions/1.2.0/prompt.zh-CN.md) · [1.3.0](versions/1.3.0/prompt.zh-CN.md) · [1.4.0](versions/1.4.0/prompt.zh-CN.md) · [1.5.0](versions/1.5.0/prompt.zh-CN.md) · [1.6.0](versions/1.6.0/prompt.zh-CN.md)。
