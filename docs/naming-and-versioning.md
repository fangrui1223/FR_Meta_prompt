# 命名与版本规范

## 1. 对象 ID

### 元提示词

格式：

```text
MP-<DOMAIN>-<SUBJECT>-<NNN>
```

规则：

- 只使用大写 ASCII 字母、数字和连字符。
- ID 表示稳定的提示词家族，不包含版本号和语言。
- 核心输入契约和用途仍属于同一产品时创建新版本；用途已经 materially different 时创建新 ID。

示例：`MP-ECOM-TROUSERS-001`。

### 评估案例

格式：`CASE-<DOMAIN>-<SUBJECT>-<NNN>`。

案例拥有独立版本号。正式案例中的参考图和职责映射不可原地修改。

### 实际运行

格式：`RUN-<YYYYMMDD>-<NNN>`。

Run 是一次事实记录，不做版本升级；需要重新运行时创建新的 Run ID。

### 对比记录

格式：`CMP-<YYYYMMDD>-<NNN>`。

## 2. 完整提示词引用

```text
<prompt_id>@<semantic_version>#<language>
```

示例：

```text
MP-ECOM-TROUSERS-001@1.0.0#zh-CN
MP-ECOM-TROUSERS-001@1.0.0#en-US
```

## 3. 语义化版本

使用 `MAJOR.MINOR.PATCH`：

- **MAJOR**：核心输入职责、输出契约、主要工作逻辑或兼容方式发生变化。
- **MINOR**：增加向后兼容的能力、变量、规则、输出附加项或可选行为。
- **PATCH**：修复错字、翻译、歧义或不改变主要行为的表达问题。

草稿可以使用预发布后缀：

```text
1.1.0-draft.1
1.1.0-rc.1
```

## 4. 版本不可变规则

- 正式版本目录一旦标记为 `released`，其正文和清单视为不可变快照。
- 修改时复制父版本到新目录并更新 `parent_version`。
- 不使用 `final`、`final2`、`latest-copy` 等文件名表达版本。
- 回退通过修改注册表中的 `recommended_version` 完成，不删除新版本。

## 5. 生命周期与评估证据

两类状态必须分别记录。

### 生命周期状态

- `draft`：工作草稿。
- `release-candidate`：准备发布，等待确认。
- `released`：正式发布且不可原地修改。
- `deprecated`：保留但不再推荐。

### 评估证据状态

- `untested`：未执行文字或图片测试。
- `text-validated`：只完成结构与规则检查。
- `partial-visual-tested`：完成部分机位图片测试。
- `full-visual-tested`：完成规定全部机位测试。
- `benchmark-validated`：通过多个案例、重复运行或跨模型测试。

正式发布不强制要求图片测试，但必须如实显示评估证据状态。

## 6. 语言同步

- 中文 `zh-CN` 为内容母版。
- 英文 `en-US` 与中文共用版本号。
- 英文应保持规则、优先级和输出契约等价，同时采用自然英文表达。
- 只有英语表达修复时也升级整个版本包的 PATCH，并在变更日志中注明英文专属修正。
