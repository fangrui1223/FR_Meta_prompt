# 四图男装成组拍摄与样片扩展

Prompt ID：MP-ECOM-MENSHOOT-001。默认8张成片：每镜头先生成1张；主样片确认一次 → 直接输出余下7个镜头；复用成功样片对应的产品JSON。

## 当前入口
- [MP-ECOM-MENSHOOT-001@2.0.1#zh-CN](versions/2.0.1/prompt.zh-CN.md)
- [MP-ECOM-MENSHOOT-001@2.0.1#en-US](versions/2.0.1/prompt.en-US.md)
- [首次指令](versions/2.0.1/quick-start.zh-CN.txt) / [确认样片后](versions/2.0.1/next-turn.zh-CN.txt)
- [逐步复制卡](versions/2.0.1/templates.zh-CN.md) / [English](versions/2.0.1/templates.en-US.md)
- [RunningHub说明](versions/2.0.1/runninghub-guide.zh-CN.md) / [English](versions/2.0.1/runninghub-guide.en-US.md)
- [参考接口](versions/2.0.1/fixed-reference-interface.json) / [产品JSON结构](versions/2.0.1/product-archive.schema.json)
- [复测方法](versions/2.0.1/test-protocol.zh-CN.md) / [English](versions/2.0.1/test-protocol.en-US.md)
- [迭代依据](versions/2.0.1/iteration-evidence.md) / [校验记录](versions/2.0.1/validation.md)

2.0.1是普通非资源型双语draft，父版本2.0.0，未发布、未推荐、尚未模型实测。每镜头先运行1次、生成1张，满意即用；偶发问题按需同词重试，商品结构误判先依据原图修正档案与提示词。只有用户明确要求更多候选时才出2—3张。

每次独立GPT调用带完整母版、真实图片及一句话要求；后续再带产品JSON和选中的已确认A01。响应是单独的完整产品JSON块及逐镜头text块。产品JSON保存原图支持的事实、未知项及少量设置，无需用户编辑；有明确原图证据才能纠错，相关特征仍须写入每条生图词。

已有2.0.0产品JSON可继续带入，GPT核对原图后自动更新引用并将旧默认候选数归一为1，保留商品事实与有效特征ID；不把设置迁移计为商品事实修订。已有明确批准且参考设置未变的A01可继续用，无须仅为升级重做。主样片确认只有一次，之后直接出余下镜头。

固定图1模特、图2产品正背合图、图3搭配、图4场景；图5起可选细节按实际声明。完整原图顺序不变，扩展只在末尾追加A01。视觉未知明确保留，缺真实附件/明确样片选择时处理具体缺项。补换原图后重做主样片。

无动作卡/版型卡绑定。独立调用中的图片连接、代码块复制、生图执行和保存仍由用户完成；商品稳定性、实际耗时与执行可靠性待实测，继承历史证据不等于本版效果。

历史版本：[1.0.0](versions/1.0.0/prompt.zh-CN.md) · [1.1.0](versions/1.1.0/prompt.zh-CN.md) · [1.2.0](versions/1.2.0/prompt.zh-CN.md) · [1.3.0](versions/1.3.0/prompt.zh-CN.md) · [1.4.0](versions/1.4.0/prompt.zh-CN.md) · [1.5.0](versions/1.5.0/prompt.zh-CN.md) · [1.6.0](versions/1.6.0/prompt.zh-CN.md) · [2.0.0](versions/2.0.0/prompt.zh-CN.md)。
