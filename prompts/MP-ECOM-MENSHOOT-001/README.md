# 四图男装成组拍摄与样片扩展

Prompt ID：MP-ECOM-MENSHOOT-001。默认8张成片：每镜头先生成1张；主样片确认一次 → 直接输出余下7个镜头；复用成功样片对应的产品JSON。

## 当前入口
- [MP-ECOM-MENSHOOT-001@3.0.0#zh-CN](versions/3.0.0/prompt.zh-CN.md)
- [MP-ECOM-MENSHOOT-001@3.0.0#en-US](versions/3.0.0/prompt.en-US.md)
- [首次指令](versions/3.0.0/quick-start.zh-CN.txt) / [确认样片后](versions/3.0.0/next-turn.zh-CN.txt)
- [逐步复制卡](versions/3.0.0/templates.zh-CN.md) / [English](versions/3.0.0/templates.en-US.md)
- [操作指南](versions/3.0.0/operator-guide.zh-CN.md) / [English](versions/3.0.0/operator-guide.en-US.md)
- [参考接口](versions/3.0.0/fixed-reference-interface.json) / [产品JSON结构](versions/3.0.0/product-archive.schema.json)
- [复测方法](versions/3.0.0/test-protocol.zh-CN.md) / [English](versions/3.0.0/test-protocol.en-US.md)
- [迭代依据](versions/3.0.0/iteration-evidence.md) / [校验记录](versions/3.0.0/validation.md)

3.0.0是普通非资源型双语draft，父版本2.0.1，未发布、未推荐、尚未模型实测。它把人物比例、全身构图边界及机位姿态拆成独立规则：完整人物视觉约8.3—8.6头身，近正面含发型头宽约为自然肩架35%—40%，腰部至鞋底约占完整身高58%—61%；所有实际全身镜头保留15%—20%画面高度的头顶留白并完整纳入鞋脚。

每次独立推理模型调用带完整母版、真实图片及一句话要求；后续再带产品JSON和选中的已确认A01。响应是单独的完整产品JSON块及逐镜头text块。每块按商品与穿法、人物身份与比例、构图边界、机位与姿态、场景与光线、禁止改动分区。产品JSON保存原图支持的事实、未知项及少量设置，无需用户编辑。

生图模型由用户在外部选择，母版不要求、不记录也不输出模型或平台名称。已有2.0.0/2.0.1产品JSON可继续带入，推理模型核对原图后自动更新引用、移除旧image_backend并将旧默认候选数归一为1，保留商品事实与有效特征ID；不把设置迁移计为商品事实修订。已有明确批准且参考设置未变的A01可继续用，无须仅为升级重做。

固定图1模特、图2产品正背合图、图3搭配、图4场景；图5起可选细节按实际声明。完整原图顺序不变，扩展只在末尾追加A01。视觉未知明确保留，缺真实附件/明确样片选择时处理具体缺项。补换原图后重做主样片。

无动作卡/版型卡绑定。独立调用中的图片连接、代码块复制、生图执行和保存仍由用户完成；商品稳定性、实际耗时与执行可靠性待实测，继承历史证据不等于本版效果。

历史版本：[1.0.0](versions/1.0.0/prompt.zh-CN.md) · [1.1.0](versions/1.1.0/prompt.zh-CN.md) · [1.2.0](versions/1.2.0/prompt.zh-CN.md) · [1.3.0](versions/1.3.0/prompt.zh-CN.md) · [1.4.0](versions/1.4.0/prompt.zh-CN.md) · [1.5.0](versions/1.5.0/prompt.zh-CN.md) · [1.6.0](versions/1.6.0/prompt.zh-CN.md) · [2.0.0](versions/2.0.0/prompt.zh-CN.md) · [2.0.1](versions/2.0.1/prompt.zh-CN.md)。
