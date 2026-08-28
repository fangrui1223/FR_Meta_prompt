# B07 动作卡修订提案 V0.1

## 0. 文档控制

| 字段 | 值 |
|---|---|
| 日期 | 2026-08-28 |
| 来源版本 | `MP-ECOM-TOPS-001@6.0.0` 的 `B07` |
| 候选动作卡 | `ACT-POSE-0040@1.0.0` |
| 当前状态 | 修订提案；尚未写入冻结 Prompt、正式动作卡或 resource-lock |
| 修订原因 | 原描述“把发丝完整带到肩前”容易诱导模型抓住整束头发，产生用力、僵硬且不美观的手势 |
| 验证参考 | `resources/source-assets/SRC-POSE-0040/reference-v2.png` |

本提案只固定下一版动作卡应采用的语义，不直接修改 `MP-ECOM-TOPS-001@6.0.0` 的完整 Prompt 或 byte-equal shadow 模块。旧补充图保留为 `resources/source-assets/SRC-POSE-0040/original.png`，用于追溯问题。

## 1. 推荐标题

### 中文

`B07｜正背指尖轻拢发丝至肩前`

### English

`B07 | Straight Back, Fingertips Lightly Sweeping Hair Forward`

## 2. 推荐中文描述

> B｜原生完整头部至上衣后下摆以下的半身/膝上商品细节景别。身体近正背，重心稳定，肩颈自然舒展。主要发量已自然越过同侧肩线并垂向胸前；一侧前臂以柔和弧线抬至耳后或颈侧，手腕保持顺直放松，仅以食指、中指的指腹轻拨最后几缕发丝向前，拇指只作轻微辅助，掌心半开，其余手指自然分离微曲。画面表现“整理即将完成的轻触瞬间”，手不承担发束重量；不得整把抓握、捏夹、攥拳或拉扯头发，肘部不得高抬外张。另一只手臂沿身体低位自然下落。头部只随手势轻偏数度，不形成露脸式回望，视线离开镜头。发丝不得横跨商品后背，后领、肩线、后育克、背部廓形、袖口和后下摆完整清晰。

## 3. Recommended English Description

> B | Native half-body or knee-up product-detail framing from the full head to below the garment's back hem. Keep the body nearly straight to camera from the back, with stable weight and a naturally open neck and shoulder line. Most of the base hair has already passed over the same-side shoulder and falls toward the front of the torso. Raise one forearm in a soft, relaxed curve toward the area behind the ear or at the side of the neck, keeping the wrist long and neutral. Use only the pads of the index and middle fingers to lightly sweep the final few loose strands forward; the thumb gives minimal support, the palm remains half-open, and the other fingers stay softly separated and curved. Capture the finishing touch just before the grooming gesture ends: the hand must not carry the weight of the hair. Do not clutch a full bundle, pinch, close the fist, pull the hair, or flare the elbow high and outward. Let the other arm fall naturally at a low position beside the body. Turn the head only a few degrees with the gesture, never into a face-revealing over-the-shoulder look, and keep the gaze away from camera. No hair may cross the product back; the back neckline, shoulder line, back yoke, silhouette, sleeves, and back hem must remain fully legible.

## 4. 生成约束变化

| 原问题 | 新约束 |
|---|---|
| “完整带到肩前”被解释成抓住整束 | 大部分头发已经在肩前，只整理最后几缕 |
| 手掌握紧、手指聚拢 | 掌心半开，手指自然分离微曲 |
| 手腕弯折、显得用力 | 手腕保持顺直、放松、延长 |
| 手承担发束重量 | 手只作轻触，不承重 |
| 肘部高抬外张 | 前臂形成柔和弧线，肘部不过度展开 |
| 发丝仍遮挡上衣后背 | 明确禁止发丝横跨商品后背 |

## 5. 验收标准

1. 五指数量与关节结构自然，掌心半开。
2. 食指和中指只轻触少量发丝，没有整束抓握、捏夹或拉扯。
3. 手腕顺直，肘部没有紧张地高抬外张。
4. 主要发量已经自然落在肩前，手势像整理完成的最后一下。
5. 后领、肩线、后育克、上衣后背、袖口和后下摆无遮挡。
6. 模特保持正背或极轻微头部偏转，不出现露脸式回望。
7. 该参考的来源类型仍为 AI 后补图；经用户确认后可作为文字定义动作的完整来源证据，但不得改写成历史原图。
