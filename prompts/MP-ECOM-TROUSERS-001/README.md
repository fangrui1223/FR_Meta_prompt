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

当前正式版：

```text
MP-ECOM-TROUSERS-001@1.0.0#zh-CN
MP-ECOM-TROUSERS-001@1.0.0#en-US
```

已测试历史草稿：

```text
MP-ECOM-TROUSERS-001@2.0.0#zh-CN
MP-ECOM-TROUSERS-001@2.0.0#en-US
```

备选草稿分支：

```text
MP-ECOM-TROUSERS-001@3.0.0#zh-CN
MP-ECOM-TROUSERS-001@3.0.0#en-US
```

最新待发布草稿：

```text
MP-ECOM-TROUSERS-001@4.0.0#zh-CN
MP-ECOM-TROUSERS-001@4.0.0#en-US
```

## 当前状态

- 最新正式版：`1.0.0`
- 推荐版本：`1.0.0`
- 最新草稿：`4.0.0`（移除纯背面机位、左右轻侧产品特写、四组五动作库及自然面部变化；待用户决定是否发布）
- 正式版当前评估证据：`partial-visual-tested`（`RUN-20260818-001`，4/9；已关联 `CASE-ECOM-TROUSERS-001@1.0.0`）
- `2.0.0`草稿评估证据：`partial-visual-tested`（`RUN-20260818-002`，5/9；已关联同一案例）
- `3.0.0`草稿评估证据：`text-validated`
- `4.0.0`草稿评估证据：`text-validated`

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
- `CHANGELOG.md`：版本变更历史。

## 修改规则

不得原地编辑任何 `released` 版本目录。任何后续变更都必须创建新版本，并在清单中记录 `parent_version`。
