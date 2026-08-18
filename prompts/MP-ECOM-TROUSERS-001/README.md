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
4. 图4：唯一摄影风格参考。

固定优先级：

```text
裤子商品准确度 > 人物与身材一致性 > 搭配完整度 > 姿势与机位变化 > 摄影艺术氛围
```

## 稳定引用

```text
MP-ECOM-TROUSERS-001@1.0.0#zh-CN
MP-ECOM-TROUSERS-001@1.0.0#en-US
```

## 当前状态

- 最新正式版：`1.0.0`
- 推荐版本：`1.0.0`
- 生命周期状态：`released`
- 当前评估证据：`partial-visual-tested`（`RUN-20260818-001`，4/9；已关联 `CASE-ECOM-TROUSERS-001@1.0.0`）

## 文件

- `versions/1.0.0/manifest.json`：不可变版本清单。
- `versions/1.0.0/prompt.zh-CN.md`：中文内容母版。
- `versions/1.0.0/prompt.en-US.md`：英文同步优化版。
- `CHANGELOG.md`：版本变更历史。

## 修改规则

不得原地编辑 `versions/1.0.0/` 中的正式文件。任何变更都必须创建新版本，并在清单中记录 `parent_version`。
