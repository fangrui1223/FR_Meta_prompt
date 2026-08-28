# 元词谱模块化与资源库数据契约 V0.1

## 0. 文档状态

| 字段 | 值 |
|---|---|
| 状态 | Schema 基线与 6.0.0 shadow 构建已实现；canonical blocked |
| 日期 | 2026-08-27 |
| 适用软件 | 元词谱 |
| 通用范围 | FR_Meta_prompt 仓库内的 Prompt 模块包与共享资源 |
| 首个试点 | MP-ECOM-TOPS-001@6.0.0 |
| 当前授权 | 只读查看、未登记草稿和 Codex 任务整理 |
| 未授权 | 软件直接修改正式模块、执行构建、发布或调用 Skill |

本契约是 docs/YUANCIPU_DATA_CONTRACTS_V1.md 的增量设计，不要求迁移现有 Prompt、Skill、Case、Run、Comparison 或 registry.json。

## 1. 设计目标

1. 让大型 Prompt 可以拆成可追溯、可构建、可逐字节回归的模块。
2. 让动作卡、动作集、模特、外观和来源图片跨 Prompt 家族复用。
3. 让历史 Prompt 精确锁定资源版本，避免共享资源升级改变旧结果。
4. 让元词谱可以快速查看模块与资源，但不成为第二个事实来源。
5. 让软件中的新增操作先形成草稿，再交给 Codex正式落库。
6. 为未来薄层 Skill 提供稳定引用，不复制维护另一份完整 Prompt。

## 2. 权威来源

| 内容 | 权威来源 | 软件权限 |
|---|---|---|
| Prompt 中文模块 | 版本目录 source/modules/zh-CN | 只读 |
| Prompt 英文模块 | 版本目录 source/modules/en-US | 只读 |
| 完整中英文 Prompt | 固定构建器生成的 prompt.*.md | 查看、复制 |
| 动作卡与动作集 | resources/ 下的版本化 Manifest 和 YAML | 查看；新增草稿 |
| 模特与外观 | resources/ 下的 Manifest 和 Git LFS 图片 | 查看；新增草稿 |
| 构建与校验结果 | 版本目录 source/builds 下的报告 | 只读 |
| 节点位置、颜色和形状 | Git 忽略的本机 UI 状态 | 可编辑 |
| 资源录入草稿 | Git 忽略的元词谱工作台 | 可编辑、可生成 Codex 任务 |

任何缓存、索引或界面数据库都不得替代上述仓库事实。

## 3. 稳定 ID 与引用

本节格式为 V0.1 约束；进入 JSON Schema 前仍需用真实试点数据验证长度和命名。

| 对象 | ID 或引用示例 | 规则 |
|---|---|---|
| 来源资产 | SRC-POSE-0001 | 一经 verified 不原地替换；另以 SHA-256 校验文件 |
| 动作卡 | ACT-POSE-0001@1.0.0 | 内容或兼容规则变化时创建新语义版本 |
| 动作集 | ASET-TOPS-001@1.0.0 | Prompt 必须锁定精确版本 |
| 模特 | MODEL-0001 | 只表示稳定身份分组，不包含长短发等可变外观 |
| 外观档案 | LOOK-0001@1.0.0 | 必须引用一个 MODEL ID |
| Prompt 模块包 | MP-ECOM-TOPS-001@6.0.0#source | 与现有 Prompt 版本号共生，不是新 Prompt 版本 |
| 中文构建产物 | MP-ECOM-TOPS-001@6.0.0#zh-CN | 沿用现有稳定引用 |
| 英文构建产物 | MP-ECOM-TOPS-001@6.0.0#en-US | 沿用现有稳定引用 |
| 构建记录 | BUILD-20260827-001 | 版本目录内唯一；不进入主版本树 |

显示名称和备注不是稳定引用的一部分，可在独立管理注释中修改。

## 4. 推荐目录

~~~text
resources/
├── source-assets/
│   └── SRC-POSE-0001/
│       ├── manifest.json
│       └── original.ext
├── action-cards/
│   └── ACT-POSE-0001/
│       └── 1.0.0/
│           ├── manifest.json
│           ├── card.zh-CN.yaml
│           └── card.en-US.yaml
├── action-sets/
│   └── ASET-TOPS-001/
│       └── 1.0.0/
│           └── manifest.json
├── models/
│   └── MODEL-0001/
│       ├── manifest.json
│       └── assets/
└── appearances/
    └── LOOK-0001/
        └── 1.0.0/
            ├── manifest.json
            └── assets/

prompts/MP-ECOM-TOPS-001/versions/6.0.0/source/
├── README.md
├── assembly.json
├── resource-lock.json
├── generated-artifacts.json
├── modules/
├── data/
├── provenance/
└── builds/
~~~

图片进入 Git LFS。Manifest、YAML、Markdown、锁文件和构建报告使用普通 Git 文本跟踪。

## 5. 共同生命周期

共享资源采用以下生命周期：

| 状态 | 含义 | 允许操作 |
|---|---|---|
| draft | 未登记或未完成核对 | 可在工作台修改；不能被 canonical Prompt 引用 |
| verified | 来源、结构、双语和引用通过 | 内容不可原地改写；可被 Prompt 精确引用 |
| archived | 退出日常选择 | 历史引用仍可解析；不可删除 |

来源完整性独立记录：

| 状态 | 含义 |
|---|---|
| complete | 可核验来源图、哈希、职责和来源映射完整；来源图可以是历史原图，也可以是用户确认的文字定义后补参考图 |
| source_pending | 旧资料允许暂存，但阻止模块母版接管 |
| invalid | 文件缺失、哈希不符或引用越界 |

## 6. 来源资产契约

来源资产 Manifest 最少包含：

- schema_version。
- source_asset_id。
- asset_kind：pose、model_identity、appearance 或 other。
- relative_path。
- media_type。
- byte_length。
- sha256。
- created_at。
- provenance：来源类型、来源说明、原文件名和可选授权备注。
- sensitivity：normal 或 sensitive。
- lifecycle_status。

规则：

1. 路径必须是仓库内相对路径，拒绝盘符、绝对路径和 ..。
2. verified 后文件字节和 SHA-256 不得改变。
3. 同一文件允许被多个资源引用，不复制原图。
4. 模特身份图和外观图默认 sensitivity 为 sensitive。
5. 日志与 Codex 任务只输出稳定 ID 和仓库相对路径。
6. 来源完整性与来源年代分开判断：`historical_original` 和经用户确认的 `ai_generated_reference` 都可以支撑 `complete`，但 Manifest 必须保留真实 `origin_type`，不得把后补图写成历史原图。
7. 对本来只有文字定义、没有历史原图的动作，后补参考图在人工确认与哈希固定后可升级为 `verified`；未确认或与文字定义不一致时仍为 `draft/source_pending`。

## 7. 动作卡契约

动作卡 Manifest 最少包含：

- action_card_id 与 version。
- lifecycle_status 与 source_status。
- source_asset_references。
- source_language：zh-CN。
- synced_languages：至少允许 en-US。
- native_framing。
- orientation。
- body、hands、head、gaze、expression、hair_state。
- core_locks 与 adaptable_fields。
- compatibility_tags 与 exclusion_tags。
- allowed_action_sets。
- content_hashes。
- created_at、updated_at 和 change_summary。

规则：

1. 一张卡描述一个完整、不可拼贴的姿势证据。
2. 不得把多张来源图肢解后拼成不存在的新动作。
3. 自然语言描述中文为母版，英文由 Codex语义同步。
4. 动作卡可加入多个动作集。
5. 修改动作语义、原生景别或兼容规则时创建新动作卡版本。
6. 仅修改显示名称或备注时使用管理注释，不创建资源版本。

## 8. 动作集契约

动作集 Manifest 最少包含：

- action_set_id 与 version。
- display_name 与 purpose。
- lifecycle_status。
- member_action_cards：精确动作卡引用列表。
- selection_policy：硬过滤、软偏好和回退原则。
- supported_product_types：例如 tops、trousers、dresses。
- inherited_sets：可选；必须锁定精确版本且不得形成循环。
- content_hash。
- created_at 与 change_summary。

规则：

1. 动作集独立版本化。
2. 新增、移除或替换成员时创建动作集新版本。
3. Prompt 不能引用“最新版动作集”。
4. 一张动作卡可以同时属于上衣、裤子和连衣裙动作集。
5. 动作集只组织与筛选卡，不复制动作卡正文。

## 9. 模特与外观契约

### 9.1 模特

模特 Manifest 最少包含：

- model_id。
- lifecycle_status。
- identity_source_assets。
- identity_notes。
- sensitivity：固定为 sensitive。
- created_at。

模特只表示稳定身份。姓名、昵称和界面备注应与事实字段分离，避免显示名称变化破坏历史引用。

### 9.2 外观档案

外观 Manifest 最少包含：

- appearance_id 与 version。
- model_reference。
- lifecycle_status 与 source_status。
- appearance_source_assets。
- hair_length、hair_color、bangs、hairstyle、makeup 等可选特征。
- content_hash。
- created_at 与 change_summary。

### 9.3 Case 与 Run 关联

- Case 可以记录推荐 model_reference 与 appearance_reference。
- Run 必须保存本次实际使用的精确外观引用。
- 同一测试组默认只能锁定一个外观档案。
- 检测到长发与短发等冲突时返回 warning，不自动合并；用户确认后允许继续并记录 acknowledged。
- 新外观不得覆盖旧外观资产。

## 10. Prompt 模块包契约

每个模块化 Prompt 版本拥有独立 source 目录。核心文件：

### 10.1 assembly.json

- prompt_id 与 version。
- source_language 与 synced_languages。
- ordered_modules：按语言列出确定顺序。
- structured_data_files。
- resource_lock_file。
- builder_contract_version。
- baseline_mode：byte_equal 或 semantic。
- baseline_hashes。

### 10.2 resource-lock.json

- 精确动作集引用。
- 必要的精确动作卡引用。
- 来源资产 ID 与 SHA-256。
- 可选模特和外观引用。
- `integrity`：算法固定为 SHA-256，作用域固定为排除 `integrity` 字段后的规范化 JSON。

不得把“包含哈希字段本身的完整文件哈希”写回同一文件，否则会形成无法稳定复算的自引用。资源锁只能由 Codex或固定构建流程生成。共享资源升级后，旧锁文件不自动变化。

### 10.3 generated-artifacts.json

- 构建器版本。
- 输入模块和资源哈希。
- 中文与英文输出路径、字节数和 SHA-256。
- build_id 与 generated_at。
- validation_state。
- direct_edit_detected。
- baseline_comparison。

## 11. 模块化状态机

| 状态 | 权威内容 | 行为 |
|---|---|---|
| legacy | 现有完整 Prompt | 尚未建立可信模块包 |
| shadow | 现有完整 Prompt | 模块只用于重建、比较和只读查看 |
| canonical | 模块源 | 完整 Prompt 只能由构建器生成 |
| blocked | 取决于进入阻断前的状态 | 禁止正式构建、接管或发布 |

shadow → canonical 必须同时满足：

1. 中英文输出与冻结基线逐字节一致。
2. baseline SHA-256 一致。
3. 所有模块和资源引用可以解析。
4. 没有 source_pending 或 invalid 来源。
5. 中文母版与英文同步状态通过。
6. 没有直接修改生成文件。
7. 用户明确确认接管。

脚本不得自动完成最后一步。

## 12. 构建记录与错误等级

### 12.1 blocker

- JSON/YAML/Markdown 结构不可解析。
- 模块缺失、顺序重复或路径越界。
- 资源引用不存在、版本不存在或哈希不符。
- 来源资产 invalid 或 source_pending。
- 动作集继承循环。
- 模特与外观归属不一致。
- 英文待同步或待语义复核。
- 生成产物被直接修改。
- byte_equal 模式下任一字节不一致。

### 12.2 warning

- 模特外观冲突已由用户确认。
- 动作卡未被任何动作集使用。
- 动作集候选数量不足。
- 标签过少或存在语义重复风险。
- 模块长度异常增长。
- 敏感资源将随 Git LFS 同步。

### 12.3 report

- 模块长度与哈希。
- 资源使用关系。
- 动作集覆盖与轮换情况。
- 中英文差异。
- 与基线的文本和字节比较。
- 受影响模块、动作卡、Prompt 和 Run。

## 13. 元词谱读模型

为了避免卡顿，软件默认只索引：

- 对象 ID、版本、状态、显示名称和标签。
- 小型 Manifest、哈希和引用关系。
- 缩略图路径。
- 最近一次构建摘要。
- blocker 与 warning 数量。

模块正文、完整动作卡、原图和完整构建报告只在用户打开时按需读取。资源库页面使用分页或虚拟列表，不在版本树中渲染资源节点。

版本详情中的只读模块区最少展示：

- 模块列表与装配顺序。
- 中文/英文同步状态。
- 资源锁。
- 最近构建状态。
- 基线一致性。
- 阻断与警告。

## 14. 资源草稿工作台

软件新增资源时只写入：

~~~text
.fr-meta-prompt/yuancipu/workspaces/resources/<draft-id>/
├── workspace.json
├── inputs/
├── preview/
└── codex-task.md
~~~

workspace.json 必须声明：

- registration_state：unregistered。
- may_update_registry：false。
- may_write_formal_resources：false。
- may_build_prompt：false。
- may_publish：false。
- target_resource_type。
- user_inputs 与缺失字段。
- source_file_fingerprints。
- created_at 与 updated_at。

Codex正式落库前重新读取原文件、重新计算哈希并再次确认目标 ID/版本不存在。软件不得把工作台路径当作稳定引用。

## 15. 节点颜色与形状

节点外观继续属于 local-ui-state.schema.json 的 tree_layouts：

~~~json
{
  "node_appearances": {
    "6.0.0": {
      "color": "#159A80",
      "shape": "leaf"
    }
  }
}
~~~

shape 当前允许 rounded、pill、square 和 leaf。color 使用 #RRGGBB。

节点外观：

- 只影响本机显示。
- 不进入 management.json、Manifest 或 registry.json。
- 不改变业务状态颜色的含义。
- 删除对应记录即可恢复默认。
- 旧本机状态缺少 node_appearances 时按空对象读取。

## 16. MP-ECOM-TOPS-001@6.0.0 试点顺序

1. 冻结现有中英文文件、编码、换行、EOF、字节数和 SHA-256。
2. 建立旧动作卡、来源图和缺失来源清单。
3. 为已找到的来源图建立 Git LFS 资产与 SHA-256。
4. 使用已落地的动作卡、动作集与来源资产 Schema 建立真实对象草稿。
5. 建立中文与英文模块映射，不修改 Prompt 文本。
6. 创建 assembly.json、resource-lock.json 和 generated-artifacts.json 契约。
7. 实现固定构建、校验和比较脚本。
8. 进入 shadow 并在元词谱中只读展示。
9. 清除全部 blocker。
10. 由用户确认是否切换到 canonical。

## 17. V0.1 实施状态与后续工作

- 已把来源资产、动作卡、动作集、模特、外观、Prompt 模块包、资源锁和构建记录转成 JSON Schema Draft 2020-12。
- 已建立不进入注册表且互相引用的最小示例。
- 已扩展 Test-YuancipuContracts.ps1，只校验存在的模块化对象，不要求旧数据迁移。
- 定义资源管理注释与敏感信息显示规则。
- 定义 Case/Run 对 model_reference 与 appearance_reference 的兼容扩展。
- 定义元词谱只读索引 DTO。
- 用 MP-ECOM-TOPS-001@6.0.0 的真实动作卡验证字段是否过度或不足。

当前 Schema 基线不授权软件直接创建正式资源、发布或切换模块母版。真实 6.0.0 资源和拆分只能由 Codex 按 M0 计划推进，并先进入 shadow。
