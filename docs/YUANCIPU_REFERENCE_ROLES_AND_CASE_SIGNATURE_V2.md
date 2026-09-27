# 元词谱动态参考职责与 Case 指纹 V2

## 1. 结论

新建 Case 使用 v2；现有 Case 保持 v1 原样读取，不迁移、不重写。精确复用只由同一家族内可重复计算的内容指纹决定；视觉相似度只生成候选建议，必须由用户确认。

## 2. 动态职责

每个职责同时拥有：

- 稳定内部 ID，例如 `identity`、`garment-front`、`lighting-mood`。
- 可编辑中文显示名称和说明。
- 是否为本次 Case 必需职责。
- 一张或多张图片；每张图片有从 1 开始且在职责内唯一的 `sequence`。

显示名称不进入指纹，因此重命名不会造成相同图片被误判为新 Case。职责 ID 一旦用于正式 Case 就不可原地修改；需要改变语义时创建新 ID。

家族 `management.json` 的 `reference_role_templates` 保存今后可复用的职责模板。导入时临时创建的职责先写入本次 Case；只有用户确认后才追加为家族模板。

## 3. v1 兼容规则

- `schema_version: 1` 且没有 `reference_signature_version` 时按 v1 处理。
- v1 按职责 ID、文件名排序，规范行是 `<role_id>|<sha256>`。
- 行用 LF 连接，UTF-8 无 BOM，不附加尾随换行，再计算小写 SHA-256。
- 缺少 `required_reference_roles` 的旧 Case 默认要求 `identity/product/styling/style`。
- 旧 Case 不补字段、不重算并写回文件。

2026-08-27 对仓库内 8 个既有 Case 复算，全部与已存指纹一致。

## 4. v2 指纹算法

v2 规范行格式：

```text
v2|<role_id>|<sequence 四位补零>|<sha256>
```

计算步骤：

1. 校验职责 ID 为小写短横线格式。
2. 校验每个职责内 `sequence` 为 1—9999 的唯一整数。
3. 按职责 ID 的序数规则升序，再按 `sequence` 升序。
4. 生成规范行并以 LF 连接，不附加尾随换行。
5. 使用 UTF-8 无 BOM 编码并计算 SHA-256，保存为 64 位小写十六进制。

文件名、显示名称、磁盘绝对路径、图片尺寸和备注不进入 v2 指纹。图片内容、职责语义或顺序改变都会产生新指纹。

## 5. 精确复用边界

只有以下条件全部相同才可自动建议“精确复用”：

- `prompt_family`
- `reference_signature_version`
- `reference_signature`

软件仍在正式导入前展示完整 Prompt 引用、Case、职责、图片顺序和模型信息，由用户确认。

## 6. 视觉相似建议

尺寸、文件名、重新压缩或轻微裁剪可能让内容哈希改变。后续相似匹配可以使用感知哈希或嵌入，但结果必须：

- 标明“视觉相似候选”，不得标成精确相同。
- 分职责展示相似度和差异缩略图。
- 不自动替换、不自动合并、不自动删除来源文件。
- 用户选择复用已有 Case 或创建新 Case 后，记录该决定。

相似度、阈值和算法版本不得参与或覆盖 `reference_signature`。

## 7. 相关文件

- `schemas/yuancipu/evaluation-case-v2.schema.json`
- `schemas/yuancipu/examples/evaluation-case-v2.example.json`
- `scripts/Get-YuancipuReferenceSignature.ps1`
- `scripts/Test-YuancipuContracts.ps1`
