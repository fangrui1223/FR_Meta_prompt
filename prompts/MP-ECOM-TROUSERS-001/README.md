# MP-ECOM-TROUSERS-001

## 名称

- 中文：四参考图九机位裤装电商元提示词
- English: Four-Reference Nine-Shot Trouser E-commerce Meta Prompt

## 用途

让思考大模型分析四类参考输入，并为 GPT Image 2 或 Nano Banana 2 输出九段可独立使用的裤装电商生图提示词。

四类输入职责：

1. 图1：唯一人物身份参考。
2. 图2：唯一核心裤装商品参考。
3. 图3：唯一完整搭配参考。
4. 图4：唯一布光与投影参考；背景、摄影机位、构图和色彩不从图4继承。

固定优先级：

```text
裤子商品准确度 > 人物与身材一致性 > 搭配完整度 > 固定机位与构图 > 固定无影墙与背景基础色 > 图4布光与投影
```

## 稳定引用

当前正式版：

```text
MP-ECOM-TROUSERS-001@1.0.0#zh-CN
MP-ECOM-TROUSERS-001@1.0.0#en-US
```

已测试历史草稿：

```text
MP-ECOM-TROUSERS-001@2.0.0#zh-CN
MP-ECOM-TROUSERS-001@2.0.0#en-US
MP-ECOM-TROUSERS-001@4.0.0#zh-CN
MP-ECOM-TROUSERS-001@4.0.0#en-US
MP-ECOM-TROUSERS-001@5.0.0#zh-CN
MP-ECOM-TROUSERS-001@5.0.0#en-US
MP-ECOM-TROUSERS-001@6.0.0#zh-CN
MP-ECOM-TROUSERS-001@6.0.0#en-US
```

备选草稿分支：

```text
MP-ECOM-TROUSERS-001@3.0.0#zh-CN
MP-ECOM-TROUSERS-001@3.0.0#en-US
```

最新草稿：

```text
MP-ECOM-TROUSERS-001@8.0.0#zh-CN
MP-ECOM-TROUSERS-001@8.0.0#en-US
```

## 当前状态

- 最新正式版：`1.0.0`
- 推荐版本：`1.0.0`
- 最新草稿：`8.0.0`（图4仅作为布光与投影示意图；九张使用同一套不得随姿势镜像的固定灯位；背景固定为干净哑光无缝影棚cyclorama，集中可编辑基础表面色为sRGB `#E5E5E5`；完整继承`7.0.0`九机位和商品契约）
- 正式版当前评估证据：`partial-visual-tested`（`RUN-20260818-001`，4/9；已关联 `CASE-ECOM-TROUSERS-001@1.0.0`）
- `2.0.0`草稿评估证据：`partial-visual-tested`（`RUN-20260818-002`，5/9；已关联同一案例）
- `3.0.0`草稿评估证据：`text-validated`
- `4.0.0`草稿评估证据：`full-visual-tested`（`RUN-20260820-001`，9/9；已关联 `CASE-ECOM-TROUSERS-002@1.0.0`）
- `5.0.0`草稿评估证据：`full-visual-tested`（`RUN-20260820-002`，9/9；已关联 `CASE-ECOM-TROUSERS-003@1.0.0`；AI预评分84/100，待人工最终结论）
- `6.0.0`草稿评估证据：`full-visual-tested`（`RUN-20260820-003`，9/9；已关联 `CASE-ECOM-TROUSERS-003@1.0.0`；AI预评分85/100，人工已确认02/03与04/05同向、04/05过度侧身）
- `7.0.0`草稿评估证据：`untested`（测试记录按独立收件与评估流程管理）
- `8.0.0`草稿评估证据：`untested`（测试时需使用实际布光灰模作为图4并创建或复用对应Case；讨论用灰模样例未作为正式案例导入）

## 文件

- `versions/1.0.0/manifest.json`：不可变版本清单。
- `versions/1.0.0/prompt.zh-CN.md`：中文内容母版。
- `versions/1.0.0/prompt.en-US.md`：英文同步优化版。
- `versions/2.0.0/manifest.json`：待发布草稿清单。
- `versions/2.0.0/prompt.zh-CN.md`：仅输出9段提示词的中文母版。
- `versions/2.0.0/prompt.en-US.md`：仅输出9段提示词的英文同步优化版。
- `versions/3.0.0/manifest.json`：备选分支草稿清单。
- `versions/3.0.0/prompt.zh-CN.md`：包含新版机位规划和人物自然度规则的中文母版。
- `versions/3.0.0/prompt.en-US.md`：包含新版机位规划和人物自然度规则的英文同步优化版。
- `versions/4.0.0/manifest.json`：从`2.0.0`派生的最新替代分支草稿清单。
- `versions/4.0.0/prompt.zh-CN.md`：包含重排机位和四组五动作库的中文母版。
- `versions/4.0.0/prompt.en-US.md`：包含重排机位和四组五动作库的英文同步优化版。
- `versions/5.0.0/manifest.json`：从`4.0.0`派生的绝对画面方向草稿清单。
- `versions/5.0.0/prompt.zh-CN.md`：包含画面左右坐标、远镜腿步态和方向可验证规则的中文母版。
- `versions/5.0.0/prompt.en-US.md`：面向英文模型优化的语义等价同步版。
- `versions/6.0.0/manifest.json`：从`5.0.0`派生的注意力聚焦与自然视线草稿清单。
- `versions/6.0.0/prompt.zh-CN.md`：包含02—05前置机位契约、03可见步态遮挡和自然视线分配的中文母版。
- `versions/6.0.0/prompt.en-US.md`：面向英文模型优化的语义等价同步版。
- `versions/7.0.0/manifest.json`：从`6.0.0`派生的前侧商品结构锚点草稿清单。
- `versions/7.0.0/prompt.zh-CN.md`：包含02—05近远前袋定位、04/05降角度和03绝对步态结果的中文母版。
- `versions/7.0.0/prompt.en-US.md`：面向英文模型优化的语义等价同步版。
- `versions/8.0.0/manifest.json`：从`7.0.0`派生的图4布光职责隔离草稿清单。
- `versions/8.0.0/prompt.zh-CN.md`：包含受限图4布光职责、固定灯位和可编辑无影墙背景基色的中文母版。
- `versions/8.0.0/prompt.en-US.md`：面向英文模型优化的语义等价同步版。
- `CHANGELOG.md`：版本变更历史。

## 修改规则

不得原地编辑任何 `released` 版本目录。任何后续变更都必须创建新版本，并在清单中记录 `parent_version`。
