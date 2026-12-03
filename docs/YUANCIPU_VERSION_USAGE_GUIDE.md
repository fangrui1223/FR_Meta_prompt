# 版本参考图顺序与使用方式

2026-10-05新增使用说明功能；2026-10-06可运行交付修正版为元词谱0.2.3。0.2.2的`reference-usage-verified`包有开发地址加载错误，请改用0.2.3；77份介绍数据保留。

在版本树选中版本后，右侧名称、创建时间等信息下方显示“参考图顺序与使用方式”。完整详情同样显示。图序支持任意文字与多行表达，例如`图1＝底图，图2＝产品`、`图6及以后（可选）＝细节`，以及推理端、生图端或不同阶段分别使用的顺序，不预置固定六张图模板。

点击“编辑使用说明”或“编辑管理信息”，在“参考图顺序”和“怎么使用”中按本版真实用法填写，然后保存。复制使用说明只复制这两个字段，不混入Prompt正文。维护说明不会改变实际执行契约。

## 已有版本核对

现有10个家族的77个版本均已依据本版中文正文、Manifest和家族演进说明回填到家族级`management.json`。重点差异包括：

| 稳定引用 | 使用差异 |
| --- | --- |
| `MP-ECOM-TOPS-001@1.0.0#zh-CN`、`MP-ECOM-TOPS-001@2.0.0#zh-CN` | 两图输入，输出六条提示词；后续九机位分别说明。 |
| `MP-ECOM-TOPS-001@7.7.0#zh-CN` | 五张基础图，图6起可选商品或搭配局部细节；用途可注明或可靠识别。 |
| `MP-ECOM-TOPS-001@8.1.9#zh-CN` | 五张图，第五张必须对应本版已选版型卡的确认参考。 |
| `MP-ECOM-TOPFIT-001@2.0.0#zh-CN` | 原模特图在图1、产品在图2；1.x两者顺序相反。 |
| `MP-ECOM-MENSHOOT-001@1.4.0#zh-CN` | 固定七图，图5领口、图6下摆、图7面料均必需；扩展A01固定图8。 |
| `MP-ECOM-TROUSERS-CAMPAIGN-001@3.0.0#zh-CN` | 图5版型仅供推理；生图排除图5，可选细节前移，A01仍追加最后。 |
| `MP-ECOM-TROUSERS-001@10.0.0#zh-CN` | 第四张AI参考为图4A；图4B只用于外部后期和验收。 |
| `MP-ECOM-TROUSERS-STORYBOARD-001@1.0.0#zh-CN` | 先规划并审核九宫格，再逐次以完整原图＋最后一张当前分镜裁片独立定稿。 |

旧版本文件和资源快照维持原样；本次为使用介绍补充，不是Prompt规则或资源规范迭代，也不改变发布、推荐或视觉评估状态。

## 后续版本

读取优先级：本版`management.json`中的有效`usage_guide` → 本版`input_contract`的明确图号 → 待补充。自动提取支持`image_roles.image_N`、直接`image_N`职责和明确的`Image N`引用；按数字排序并核对数量和连续性，支持明确的可选补图起点、批次码与内嵌版型卡要求。只读取本版契约，不从版本名、家族默认图数、Run参考图或父版本猜测。

自动结果标注“自动识别，请核对”。复杂分阶段附件映射、无明确图号或冲突契约不会伪造固定顺序，显示“待补充”并提供填写入口。用户填写后优先使用该介绍；“恢复自动识别”清除覆盖，保存后重新根据本版契约显示。自动提取发生在索引读取时，后续创建的版本无需执行历史回填脚本。

管理字段为可选对象：

```json
"usage_guide": {
  "reference_order": "图1＝人物\n图2＝产品\n图3及以后（可选）＝细节",
  "instructions": "完整元提示词与原图先交给推理模型，再按对应提示词生图。"
}
```

字段可省略或为null以使用自动提取。顺序最多4000字符，使用方式最多10000字符，不强制角色、数量或阶段结构。原有管理Schema与旧文件保持可读；涉及管理信息写入时应使用0.2.2及以后，避免旧软件写回丢失其不认识的新字段。

## 完整覆盖清单

以下是本次核对正文并补齐软件介绍的77个稳定引用；仅修改其独立管理说明，未创建新Prompt版本。

| 稳定引用 | 使用介绍 |
| --- | --- |
| `MP-ECOM-TROUSERS-001@1.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-001@2.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-001@3.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-001@4.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-001@5.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-001@6.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-001@7.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-001@8.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-001@9.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-001@10.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-CAMPAIGN-001@1.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-CAMPAIGN-001@2.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-CAMPAIGN-001@3.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-CAMPAIGN-001@4.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@1.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@2.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@3.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@4.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@5.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@5.1.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@6.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@6.1.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@6.2.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@7.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@7.1.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@7.2.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@7.2.1#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@7.3.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@7.4.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.1#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.2#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.3#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.4#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.5#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.6#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.7#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.8#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.9#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.10#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.11#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.12#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.13#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@7.5.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.14#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.15#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@8.1.16#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@7.6.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPS-001@7.7.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-REFSWAP-001@1.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-REFSWAP-001@1.1.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-REFSWAP-001@1.1.1#zh-CN` | 已核对并补齐 |
| `MP-ECOM-REFSWAP-001@1.1.2#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPFIT-001@1.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPFIT-001@1.1.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPFIT-001@1.2.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TOPFIT-001@2.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-MENSHOOT-001@1.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-MENSHOOT-001@1.1.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-MENSHOOT-001@1.2.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-MENSHOOT-001@1.3.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-MENSHOOT-001@1.4.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-MENSHOOT-001@1.5.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-MENSHOOT-001@1.6.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-MENSHOOT-001@2.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-MENSHOOT-001@2.0.1#zh-CN` | 已核对并补齐 |
| `MP-ECOM-MENSHOOT-001@3.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-MENSHOOT-001@4.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-MENSHOOT-001@5.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERSWAP-001@1.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERSWAP-001@2.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERSWAP-001@2.1.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERSWAP-001@2.2.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERSWAP-002@1.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-LOWERBODY-001@1.0.0#zh-CN` | 已核对并补齐 |
| `MP-ECOM-TROUSERS-STORYBOARD-001@1.0.0#zh-CN` | 已核对并补齐 |
