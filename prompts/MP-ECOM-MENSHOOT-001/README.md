# 四图男装成组拍摄与样片扩展

Prompt ID：MP-ECOM-MENSHOOT-001。默认8张成片：每镜头先生成1张；主样片确认一次 → 直接输出余下7个镜头；复用成功样片对应的产品JSON。

## 当前入口
- [MP-ECOM-MENSHOOT-001@4.0.0#zh-CN](versions/4.0.0/prompt.zh-CN.md)
- [MP-ECOM-MENSHOOT-001@4.0.0#en-US](versions/4.0.0/prompt.en-US.md)
- [首次指令](versions/4.0.0/quick-start.zh-CN.txt) / [确认样片后](versions/4.0.0/next-turn.zh-CN.txt)
- [逐步复制卡](versions/4.0.0/templates.zh-CN.md) / [English](versions/4.0.0/templates.en-US.md)
- [操作指南](versions/4.0.0/operator-guide.zh-CN.md) / [English](versions/4.0.0/operator-guide.en-US.md)
- [参考接口](versions/4.0.0/fixed-reference-interface.json) / [产品JSON结构](versions/4.0.0/product-archive.schema.json)
- [复测方法](versions/4.0.0/test-protocol.zh-CN.md) / [English](versions/4.0.0/test-protocol.en-US.md)
- [迭代依据](versions/4.0.0/iteration-evidence.md) / [校验记录](versions/4.0.0/validation.md)

4.0.0是普通非资源型双语draft，父版本3.0.0，未发布、未推荐、尚未模型实测。第一阶段不再默认半身商品展示：主样片01把每批图4作为绝对镜头蓝本，复刻相机与透视、主体占位、姿态、裁切、遮挡、背景物件和光影，只替换图1人物、图2产品和图3搭配，并排除文字、品牌、水印与叠加版式。严格复刻是提示词约束目标，不等于像素级结果保证。

图1决定人物身份，图2与实际细节图决定商品事实，图3决定搭配单品，图4决定主样片的具体表演/穿着状态及整组叙事镜头语言。状态与单品结构不兼容时只做情绪等价转译；服装真实廓形可自然偏离图4原衣服轮廓，商品可辨部分不能生成错，环境光可带来合理颜色变化。第一阶段先显示一小段叙事氛围与镜头语言摘要，不增加批准或保存步骤。

02—08不复制图4同一动作，而采用“同一叙事世界＋弱叙事节奏”，允许图4支持的动态模糊、失焦、遮挡、颗粒和非常规构图，仅补全同地点相邻空间。默认8张整组至少2张“叙事内清晰”镜头，A01符合时计入1张；编号、景别与动作动态决定，不变成目录商品图。3.0.0的人物比例和15%—20%全身留白只用于扩展镜头。

每次独立推理模型调用带完整母版、真实图片及一句话要求；扩展再带产品JSON和已确认A01。固定图1人物、图2产品正背合图、图3搭配、图4镜头/叙事母版；图5起可选细节按实际声明。完整原图顺序不变，扩展只在末尾追加A01。产品JSON保存原图支持的事实、未知项及少量设置，无需用户编辑。

生图模型由用户在外部选择，母版不记录或输出模型/平台名称；已有2.0.0/2.0.1/3.0.0产品JSON可迁移。无动作卡/版型卡绑定。独立调用中的图片连接、代码块复制、生图执行和保存仍由用户完成；镜头复刻、叙事理解、商品稳定性与执行可靠性待真实Run验证，继承历史证据及本轮需求示例不等于本版效果。

历史版本：[1.0.0](versions/1.0.0/prompt.zh-CN.md) · [1.1.0](versions/1.1.0/prompt.zh-CN.md) · [1.2.0](versions/1.2.0/prompt.zh-CN.md) · [1.3.0](versions/1.3.0/prompt.zh-CN.md) · [1.4.0](versions/1.4.0/prompt.zh-CN.md) · [1.5.0](versions/1.5.0/prompt.zh-CN.md) · [1.6.0](versions/1.6.0/prompt.zh-CN.md) · [2.0.0](versions/2.0.0/prompt.zh-CN.md) · [2.0.1](versions/2.0.1/prompt.zh-CN.md) · [3.0.0](versions/3.0.0/prompt.zh-CN.md)。
