# 元词谱数据契约

本目录保存元词谱桌面软件使用的版本化 JSON Schema。Schema 只描述数据，不授权执行 Skill 文件包中的脚本或安装依赖。

## 当前契约

- `management-annotations.schema.json`：家族与版本的可编辑管理注释。
- `skill-version-manifest.schema.json`：同一家族版本树中的 Skill 版本 Manifest。
- `local-ui-state.schema.json`：Git 忽略的界面、布局、偏好和恢复会话索引。
- `evaluation-case-v2.schema.json`：动态参考职责、显式图片顺序和可重复 Case 指纹。
- `evaluation-comparison-v2.schema.json`：两个 Run 的逐机位判断、汇总和非受控风险快照。
- `modular-resources/common.schema.json`：模块化资源共用的稳定 ID、精确引用、哈希和路径定义。
- `modular-resources/source-asset.schema.json`：来源图片、溯源、敏感级别与 Git LFS 文件元数据。
- `modular-resources/action-card.schema.json`：双语动作卡、原生景别、兼容规则和来源证据。
- `modular-resources/action-set.schema.json`：独立版本化的动作集、成员和筛选策略。
- `modular-resources/model-profile.schema.json`：稳定模特身份与敏感来源资产。
- `modular-resources/appearance-profile.schema.json`：隶属于模特的发型、妆容等可变外观。
- `modular-resources/prompt-source-package.schema.json`：Prompt 模块顺序、双语基线和 shadow/canonical 状态。
- `modular-resources/resource-lock.schema.json`：Prompt 对资源精确版本与来源哈希的锁定。
- `modular-resources/generated-artifacts.schema.json`：构建输入、输出、基线比较与阻断记录。
- `examples/`：不进入注册表的纯示例数据。

## 兼容规则

1. 现有 Prompt Manifest 不需要迁移；未声明 `content_type` 时按 `prompt` 读取。
2. 新 Skill 版本必须声明 `content_type: skill`，并使用 `#skill` 稳定引用。
3. 管理注释不得修改或替代 Prompt/Skill 不可变内容文件。
4. Schema 采用 JSON Schema Draft 2020-12。
5. Schema、示例和实际数据都必须保持严格 JSON，不允许注释或尾随逗号。
6. 现有 Case 保持 v1 原样读取；新建动态职责 Case 使用显式 `reference_signature_version: 2`。
7. 模块化资源为存在即校验：旧仓库无需补建 `resources/` 或 `source/`；对象一旦存在就必须通过对应契约。
8. 模特身份与外观分离；长发、短发、发色、刘海和妆容不得写成稳定身份事实。
9. `resource-lock.json` 的完整性哈希覆盖排除 `integrity` 字段后的规范化 JSON，避免自引用哈希悖论。

详细目录、权威语言、发布门槛和注册表扩展规则见 [`../../docs/YUANCIPU_DATA_CONTRACTS_V1.md`](../../docs/YUANCIPU_DATA_CONTRACTS_V1.md)。

动态职责和指纹算法见 [`../../docs/YUANCIPU_REFERENCE_ROLES_AND_CASE_SIGNATURE_V2.md`](../../docs/YUANCIPU_REFERENCE_ROLES_AND_CASE_SIGNATURE_V2.md)。

模块化 Prompt、动作卡/动作集、模特/外观和来源资产的设计与试点边界见 [`../../docs/YUANCIPU_MODULAR_RESOURCE_CONTRACTS_V0.1.md`](../../docs/YUANCIPU_MODULAR_RESOURCE_CONTRACTS_V0.1.md)。Schema 与不登记示例已建立，但仍不要求旧数据迁移。
