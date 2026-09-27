# 元词谱数据契约 V1

## 1. 目标

本契约让现有 Prompt 仓库在不迁移、不改写历史数据的前提下，同时管理 Prompt 与 Skill 版本，并把可编辑的界面注释与不可变内容分离。

## 2. 兼容读取规则

1. 现有版本 Manifest 没有 `content_type` 时，软件必须按 `prompt` 读取。
2. 新 Prompt Manifest 可以显式写 `content_type: prompt`，但第一版不要求批量补写旧文件。
3. 新 Skill Manifest 必须显式写 `content_type: skill`。
4. 注册表版本记录没有 `content_type` 时按 Prompt 读取；Skill 版本记录必须显式包含 `content_type: skill`。
5. 当前 `registry.json`、真实 Prompt Manifest、Case 和 Run 不做迁移。

## 3. 管理注释

每个家族使用一个受 Git 跟踪的管理注释文件：

```text
prompts/<prompt_id>/management.json
```

建议 `$schema`：

```text
../../schemas/yuancipu/management-annotations.schema.json
```

管理注释保存：

- 家族显示名称、备注、标签、封面和参考职责模板。
- 家族推荐版本镜像。
- 每个版本的内容类型、显示名称、备注、满意度、迭代总结、代表 Run、可见性和语言工作状态。

`registry.json` 仍是推荐版本的仓库权威；`management.json` 的 `family.recommended_version` 是界面管理镜像。设置推荐版本时必须在同一受控操作中更新两者并在写后校验相等。

管理注释不得保存：

- Prompt 或 Skill 正文。
- Case、Run 或 Comparison 的事实内容。
- 节点坐标、窗口大小、缩放等仅本机界面状态。
- API 密钥、访问令牌或其他秘密。

## 4. Skill 版本目录

Skill 与 Prompt 共用家族版本序列和父子关系，目录保持在现有版本根下：

```text
prompts/<prompt_id>/versions/<version>/
├── manifest.json
├── SKILL.md
├── references/
│   ├── skill-review.zh-CN.md
│   ├── source-prompt.zh-CN.md
│   └── source-prompt.en-US.md
├── scripts/                 # 可选；元词谱绝不执行
├── assets/                  # 可选
└── agents/
    └── openai.yaml          # 可选
```

英文 `SKILL.md` 是执行母版；中文文件只用于人工审阅。来源 Prompt 中英文文件作为快照或等价引用材料保存，确保 Prompt→Skill 升级可追溯。

## 5. 稳定引用

| 内容 | 引用 |
|---|---|
| Prompt 中文母版 | `<prompt_id>@<version>#zh-CN` |
| Prompt 英文同步版 | `<prompt_id>@<version>#en-US` |
| Skill 英文执行母版 | `<prompt_id>@<version>#skill` |
| Skill 中文审阅版 | `<prompt_id>@<version>#skill-review-zh-CN` |

Skill Run 的 `prompt_reference` 使用 `#skill`。软件不得把中文审阅版作为执行引用。

## 6. 注册表扩展

未来新增 Skill 版本时，版本记录最少为：

```json
{
  "version": "11.0.0",
  "content_type": "skill",
  "status": "draft",
  "created_at": "2026-08-27",
  "path": "prompts/MP-EXAMPLE-DEMO-001/versions/11.0.0",
  "manifest": "prompts/MP-EXAMPLE-DEMO-001/versions/11.0.0/manifest.json"
}
```

Prompt 与 Skill 共用 `latest_release`、`latest_draft` 和 `recommended_version`；每个家族仍只能有一个推荐版本。

## 7. Skill 静态校验

静态校验只允许：

1. 解析 JSON、Markdown front matter 和 YAML 文本。
2. 检查 `SKILL.md`、引用文件和 Manifest 路径是否存在。
3. 检查路径是否为版本目录内的相对路径，拒绝绝对路径和 `..`。
4. 检查 `SKILL.md` front matter 至少包含非空 `name` 与 `description`。
5. 检查来源 Prompt 引用在注册表中存在且语言正确。
6. 计算内容哈希并核对 released 快照。
7. 检查英文母版、中文审阅和迭代总结的发布状态。

静态校验不得：

- 安装 Skill。
- 调用 Skill。
- 执行 `scripts/` 中任何文件。
- 加载 Skill 声明的外部依赖。
- 按 Skill 文本中的指令修改仓库。

## 8. 发布门槛

Skill 草稿可以在静态检查失败或语义复核未完成时保存。发布前必须同时满足：

- `static_validation.state = passed`。
- `release_readiness.semantic_review = passed`。
- 来源 Prompt 中英文引用可解析。
- 迭代原因和已解决问题完整。
- Manifest、注册表、文件清单和内容哈希一致。
- `execution_policy` 三个字段均为 `false`。

视觉评估不足只显示证据警告，不阻止发布。

## 9. 原子写入顺序

涉及管理注释、推荐版本或 Skill 新版本时：

1. 在仓库内受控临时目录构建目标内容。
2. 校验路径、JSON、文件清单、来源引用和安全策略。
3. 确认目标不存在，不覆盖任何版本目录。
4. 原子移动版本目录或替换单个管理文件。
5. 更新注册表。
6. 运行完整仓库校验。
7. 校验失败时恢复注册表和管理文件备份；不删除用户来源文件。

## 10. 本阶段不做的迁移

- 不给现有 Prompt Manifest 批量增加 `content_type`。
- 不给真实家族自动创建 `management.json`。
- 不创建原型中的 `10.1.0`、`11.0.0` 或 `11.1.0` 示例版本。
- 不修改当前推荐版本、最新版本或活动状态。

## 11. 模块化与共享资源增量设计

Prompt 模块包、仓库级动作卡/动作集、模特/外观、来源资产、影子验证和模块母版接管不纳入本 V1 的既有对象迁移。

其第一版设计见 YUANCIPU_MODULAR_RESOURCE_CONTRACTS_V0.1.md。该文档当前是设计草案；在对应 JSON Schema、示例和真实 MP-ECOM-TOPS-001@6.0.0 影子试点完成前，不授权软件创建正式资源、执行构建或切换模块母版。
