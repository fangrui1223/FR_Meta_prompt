# 通用裤装品牌 Campaign 与样板扩展

Prompt ID：`MP-ECOM-TROUSERS-CAMPAIGN-001`。

本家族面向通用人物与裤装品牌情绪摄影。`2.0.0`与`3.0.0`都把图5升级为每批必填的上身版型参考，图6起才是可选商品细节图；两版都默认交付8张独立 Campaign 海报，先生成样板01，用户确认后再一次输出02—08七个独立提示词。

## 当前入口

- [MP-ECOM-TROUSERS-CAMPAIGN-001@2.0.0#zh-CN](versions/2.0.0/prompt.zh-CN.md) / [en-US](versions/2.0.0/prompt.en-US.md)：图5同时提供给推理端与生图端。
- [MP-ECOM-TROUSERS-CAMPAIGN-001@3.0.0#zh-CN](versions/3.0.0/prompt.zh-CN.md) / [en-US](versions/3.0.0/prompt.en-US.md)：图5只供推理，生图端排除图5并由逐镜头文字承载版型。
- [2.0.0 首次指令](versions/2.0.0/quick-start.zh-CN.txt) / [确认样板后](versions/2.0.0/next-turn.zh-CN.txt) / [操作指南](versions/2.0.0/operator-guide.zh-CN.md)
- [3.0.0 首次指令](versions/3.0.0/quick-start.zh-CN.txt) / [确认样板后](versions/3.0.0/next-turn.zh-CN.txt) / [操作指南](versions/3.0.0/operator-guide.zh-CN.md)
- [MP-ECOM-TROUSERS-CAMPAIGN-001@1.0.0#zh-CN](versions/1.0.0/prompt.zh-CN.md)
- [MP-ECOM-TROUSERS-CAMPAIGN-001@1.0.0#en-US](versions/1.0.0/prompt.en-US.md)
- [首次指令](versions/1.0.0/quick-start.zh-CN.txt) / [确认样板后](versions/1.0.0/next-turn.zh-CN.txt)
- [操作指南](versions/1.0.0/operator-guide.zh-CN.md) / [English](versions/1.0.0/operator-guide.en-US.md)
- [参考接口](versions/1.0.0/fixed-reference-interface.json)
- [复测方法](versions/1.0.0/test-protocol.zh-CN.md) / [English](versions/1.0.0/test-protocol.en-US.md)
- [校验记录](versions/1.0.0/validation.md)

`2.0.0`与`3.0.0`是从`1.0.0`分出的并列普通非资源型双语草稿，分别用于比较“视觉直传版型”与“文字转译版型”。两版都尚未进行真实推理或生图复测，不发布、不推荐，也不预判哪版效果更好。运行时默认输出中文；画幅、尺寸与生图后端由用户在平台外部设置。默认执行端可为Nano Banana 2，也可将同一通用提示词用于GPT Image 2.5。

两版共同把权限拆开：图2和图6起细节图决定真实商品设计；图5只决定穿到人体后的腰位、裆深、臀部松量、各段阔窄、外轮廓、垂坠、裤长与离地／接地关系；图4第一张仍决定样板01的机位、构图、动作、裁切、场景和光场。图5的另一品牌设计、人物、姿势、搭配、鞋、场景和光线均不得转移。

本家族不替代固定九机位电商图`MP-ECOM-TROUSERS-001`，也不继承男装限定的`MP-ECOM-MENSHOOT-001`。它采用整组覆盖而非单张全展示：单张可遮挡或弱化商品，但8张中至少4张须在情绪摄影语言内合计覆盖正面／前侧、背面／后侧、左右侧与自动识别的关键设计。
