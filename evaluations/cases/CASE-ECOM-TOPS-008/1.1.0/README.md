# CASE-ECOM-TOPS-008@1.1.0：五图输入

用于MP-ECOM-TOPS-001@8.1.9#zh-CN或MP-ECOM-TOPS-001@8.1.9#en-US。此案例为新增五图版本；1.0.0四图案例保留。

思考模型和每条独立生图均按以下顺序上传原始五图，不能只把版型图给思考模型，也不要用参考板代替五张原图：

| 序号 | 职责 | 文件 |
| --- | --- | --- |
| 图1 | 人物身份 | [01-identity.jpg](references/identity/01-identity.jpg) |
| 图2 | 上衣商品设计、颜色与面料 | [02-product.jpg](references/product/02-product.jpg) |
| 图3 | 内搭、裤装、鞋包等穿搭 | [03-styling.jpg](references/styling/03-styling.jpg) |
| 图4 | 场景与光影 | [04-style.jpg](references/style/04-style.jpg) |
| 图5 | 上衣版型视觉依据 | [05-fit.jpg](references/fit/05-fit.jpg) |

图5为FIT-CARD-0001对应的SRC-FIT-0001原图，只取上衣松量、外轮廓、肩袖容量与衣长；不复制其人物、颜色、面料、设计、裤子、动作或背景。裤子使用本卡可选裤装目标。前四图与1.0.0逐字节相同，第五图与resources/source-assets/SRC-FIT-0001/original.jpg逐字节相同。

[参考板](reference-board.jpg)仅作查阅；尚未以本案例生成8.1.9测试Run。
