# 四图男装成组拍摄与样片扩展

Prompt ID：`MP-ECOM-MENSHOOT-001`。默认8张成片：每镜头先生成1张；主样片确认一次 → 直接输出余下7个镜头；复用同一批次档案。

## 当前入口

- [MP-ECOM-MENSHOOT-001@5.0.0#zh-CN](versions/5.0.0/prompt.zh-CN.md)
- [MP-ECOM-MENSHOOT-001@5.0.0#en-US](versions/5.0.0/prompt.en-US.md)
- [首次指令](versions/5.0.0/quick-start.zh-CN.txt) / [确认样片后](versions/5.0.0/next-turn.zh-CN.txt)
- [逐步复制卡](versions/5.0.0/templates.zh-CN.md) / [English](versions/5.0.0/templates.en-US.md)
- [操作指南](versions/5.0.0/operator-guide.zh-CN.md) / [English](versions/5.0.0/operator-guide.en-US.md)
- [参考接口](versions/5.0.0/fixed-reference-interface.json) / [批次档案v3结构](versions/5.0.0/product-archive.schema.json)
- [复测方法](versions/5.0.0/test-protocol.zh-CN.md) / [English](versions/5.0.0/test-protocol.en-US.md)
- [迭代依据](versions/5.0.0/iteration-evidence.md) / [校验记录](versions/5.0.0/validation.md)

5.0.0是普通非资源型双语draft，父版本4.0.0，未发布、未推荐、尚未真实模型/生图复测。它针对第二阶段提示词过短、商品细节与空间结构传递不足进行结构升级：把产品JSON扩展为批次档案schema_version 3，并将完整`canonical_product_core`和`canonical_scene_identity_core`逐字带入01—08每个镜头。图3搭配只写本镜头必要内容，禁止项只保留少量有证据的高风险保护，避免注意力被冗长清单分散。

细节说明支持两个自然语言标签：`检查重点`只规定模型观察任务；`人工商品事实`是用户明确提供的商品事实。未标记说明默认是检查重点。档案同时保存原文与规范化结论；清晰图像冲突会暂停受影响提示词，执行提示词不写证据来源、复核状态、字段名或feature ID。2.0.0—4.0.0产品JSON可在核对当前原图后自动迁移；纯迁移不增加`product_revision`。

01—08统一使用同一人物比例模板，图4原人物体型不再覆盖01；但01继续复刻图4的相机、透视、姿态关节点、主体中心与总体占位、裁切和空间关系。15%—20%头顶留白仍只适用于02—08的实际全身镜头，不套到01。

场景不被冻结成固定锚点清单。图4仍是场景真值，扩展可在同一场景身份下改变角度、可见元素，进入逻辑一致的相邻或延伸区域，并允许轻微时间/光线、风、曝光、对焦、颗粒和运动变化；无证据的昼夜、天气或地点跳变仍被禁止。A01只贡献已接受的人物表现、穿着、可见版型和影像质感，其场景漂移不向后传播。

默认一次输出02—08；接近输出上限时只在完整镜头边界分页，绝不压缩商品或场景核心。提示词外的逐镜头覆盖表检查核心、关键事实、场景身份、变化范围和冲突状态；失败先改写，不把失败版交付。该表不需要用户复制或批准，也不代表生图模型必然服从。

固定图1人物、图2产品正背合图、图3搭配、图4主样片蓝本/叙事与场景真值，图5起为用户按需声明的商品细节；扩展在全部原图末尾追加已确认A01。生图模型与画幅由用户在外部控制，无动作卡/版型卡绑定。两张本轮截图仅作为提示词输出结构证据，不是正式Run或视觉改善证明。

历史版本：[1.0.0](versions/1.0.0/prompt.zh-CN.md) · [1.1.0](versions/1.1.0/prompt.zh-CN.md) · [1.2.0](versions/1.2.0/prompt.zh-CN.md) · [1.3.0](versions/1.3.0/prompt.zh-CN.md) · [1.4.0](versions/1.4.0/prompt.zh-CN.md) · [1.5.0](versions/1.5.0/prompt.zh-CN.md) · [1.6.0](versions/1.6.0/prompt.zh-CN.md) · [2.0.0](versions/2.0.0/prompt.zh-CN.md) · [2.0.1](versions/2.0.1/prompt.zh-CN.md) · [3.0.0](versions/3.0.0/prompt.zh-CN.md) · [4.0.0](versions/4.0.0/prompt.zh-CN.md)。
