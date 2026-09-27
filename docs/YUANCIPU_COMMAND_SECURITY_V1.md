# 元词谱受控命令与安全边界 V1

## 1. 目标

元词谱把 React WebView 视为低信任界面层。界面不能直接获得任意文件系统权限，只能调用 Tauri `invoke_handler` 中明确登记的白名单命令。

## 2. 当前白名单

| 命令 | 类型 | 允许范围 | 明确禁止 |
|---|---|---|---|
| `health_check` | 只读 | 返回应用版本与后端状态 | 不读取仓库 |
| `run_environment_diagnostics` | 固定系统只读诊断 | 只读取 Tauri WebView2 版本，并依次尝试固定的 `pwsh.exe`/`powershell.exe`、`git.exe --version` 和 `git.exe lfs version`；返回中文恢复指引 | 不接受命令、参数或路径，不安装/下载依赖，不修改环境变量、系统设置、仓库或 Git |
| `validate_repository` | 只读 | 检查用户选择的目录、仓库结构、注册表身份与 Schema | 不遍历 Prompt 正文 |
| `load_repository_selection` | 本机状态只读 | 读取应用配置目录中的单一仓库选择记录 | 不读取仓库内容 |
| `save_repository_selection` | 本机状态写入 | 原子写入单一仓库路径记录 | 不修改仓库、Git 或系统设置 |
| `load_local_ui_state` | 本机状态只读 | 按仓库路径哈希读取家族、版本、语言、复制偏好和树布局 | 不把界面偏好写入仓库 |
| `save_local_ui_state` | 本机状态写入 | 按 P2 Schema 校验并原子保存本机界面状态 | 不保存 API 密钥、Prompt 正文或仓库事实 |
| `build_repository_index` | 仓库只读 | 读取注册表与已登记 Manifest，检查已登记内容文件存在性 | 不读取全量 Prompt/SKILL 正文，不执行 Skill 脚本 |
| `get_or_create_thumbnail` | 受控图片读取与本机缓存 | 仅接收 `evaluations/cases`、`evaluations/runs` 内 JPG/PNG/WebP；输出最长边 160—1024 px 的 PNG 数据 | 不返回任意文件，不修改原图，不把缓存写入仓库 |
| `get_original_image` | 受控原图读取 | 仅按需读取已登记 Case/Run 目录中的单张 JPG、PNG、WebP，并执行体积与像素上限 | 不批量预读，不开放任意路径或 Asset Protocol |
| `read_version_content` | 受控正文读取 | 只读取注册版本 Manifest 登记的 Prompt/Skill 文本选择器 | 不接受任意文件名，不执行 Skill |
| `read_skill_package_index` | Skill 静态清单 | 只枚举已登记 Skill 版本目录并标记文件职责 | 不读取或执行脚本，不安装、不调用 Skill |
| `read_version_run_detail` | 受控详情读取 | 严格解析注册的版本→Run→Case 并返回图片证据摘要 | 不接受未登记关联，不返回目录外文件 |
| `read_run_shot_prompt` | 受控机位提示词读取 | 只读取已登记 Run 的两位机位实际提示词 | 不读取通用 Prompt 路径 |
| `save_version_management_annotations` | 管理注释写入 | 只修改目标家族 `management.json` 中一个已登记版本的名称、备注、满意度与三段迭代总结；完整候选经脚本原子写入、校验和回滚 | 不修改正文、Manifest、registry 推荐指针、Run、图片、Git；不接受输出路径 |
| `set_version_representative_run` | 代表结果引用写入 | 只把属于精确 Prompt 版本的已登记 Run ID 写入该版本管理注释；传入空值恢复自动选择 | 不改写 Run、Case、图片、正文或注册表 |
| `set_family_cover_run` | 家族封面引用写入 | 只把属于目标家族且存在已登记九宫格的 Run ID 与相对图片路径写入家族管理注释；传入空值恢复自动封面 | 不复制、裁剪、改写或删除图片，不接受任意图片路径 |
| `set_version_visibility` | 版本显示管理 | 只把已登记版本的管理可见性设为 `visible`、`hidden` 或 `archived`；恢复始终允许 | 不删除或移动任何事实对象；推荐版、最新正式版和当前草稿在指针调整前不得隐藏/归档 |
| `read_recommendation_preflight` | 推荐版本只读预检 | 重读已登记家族、版本 Manifest 与完整管理镜像；显示当前/目标推荐、生命周期、稳定引用、警告、两个影响文件、双 SHA-256、当前本地分支/HEAD 和目标文件 Git 清洁度 | 不修改 registry、management、正文、Manifest、Run、图片、工作树、索引或分支；不把“建议”当人工确认；目标文件已有改动时阻止 |
| `set_recommended_version` | 推荐版本受控事务 | 只接受预检返回的目标、双 SHA-256 与 HEAD；显式确认后原子更新两个推荐指针、运行双校验，并以临时索引建立仅含两个目标文件的本地提交 | 不发布版本，不修改 `latest_release`/`latest_draft`、正文、Manifest、Run 或图片；不纳入/取消无关暂存，不运行 Git hooks；指纹、HEAD、管理镜像或目标清洁度变化时回滚停止 |
| `read_publication_preflight` | 发布只读预检 | 重读已登记版本、Manifest、管理镜像、Changelog、双语或 Skill 静态包、Run 证据、三份 SHA-256、当前本地分支/HEAD 与两个发布目标 Git 清洁度；区分硬阻断和证据风险 | 不修改生命周期、推荐指针、正文、Run、图片、工作树、索引或分支；不执行 Skill；目标文件已有改动或 Git 冲突时硬阻断 |
| `publish_version` | Prompt/Skill 受控发布事务 | 只接受预检返回的目标、三份 SHA-256 与 HEAD；显式确认后仅更新目标 Manifest 和 registry 生命周期指针、运行双校验，并以临时索引建立精确两文件本地提交 | 不自动推荐，不修改正文、management、Run 或图片；不纳入/取消无关暂存，不运行 Git hooks；除缺少 Run 外的硬阻断均不可绕过，指纹或 HEAD 变化时回滚停止 |
| `inspect_intake_sources` | 明确来源只读检查 | 仅检查用户通过拖放或文件对话框明确选择的图片/文件夹；递归深度、数量、格式、单图体积和像素均有限制，并返回内存缩略预览 | 不写仓库、不移动或删除来源、不跟随符号链接、不接受前端指定输出路径 |
| `read_intake_prompt_sources` | 思考模型输出只读 | 只读取用户明确选择的 UTF-8 TXT/MD 文件或文件夹；最多 20 个文件、单文件 2 MB、目录 3 层，并建议 01—09 机位 | 不读取其他格式，不执行文本内容，不写仓库或删除来源 |
| `match_intake_cases` | Case 精确匹配 | 对已明确投递并确认职责的参考图计算 v1/v2 内容指纹，只在同家族和相同签名版本中检查已登记 Case | 不按文件名或尺寸冒充精确匹配，不创建/合并/覆盖 Case，不执行视觉相似决策 |
| `find_visually_similar_cases` | Case 视觉候选只读 | 对已明确投递并确认职责的参考图计算职责感知 `dHash64`，只与同家族已登记 Case 比较；返回算法版本、阈值、总相似度与逐职责证据；哈希只缓存到应用缓存目录 | 不自动复用、创建、合并、覆盖或删除 Case，不把视觉结果冒充内容一致，不修改仓库或来源图 |
| `execute_quick_intake` | 受控收件事务 | 只接收界面已确认的稳定 Prompt 引用、Case 决策、明确来源、动态职责、机位和批次元数据；Rust 重新校验后在仓库 `inbox/` 组装不可执行投递包，调用项目快速收件脚本创建 Case/Run、预览并执行仓库校验 | 不做视觉评估或评分，不暂存或提交 Git，不删除/移动来源，不执行 Skill 或投递文本，不接受任意输出路径；失败不遗留半成品 Case/Run |
| `read_run_initial_assessment` | Run 初评只读 | 只读取注册 Run 的 `evaluation/human-score.json > initial_assessment` 并返回源文件 SHA-256 并发指纹；旧 Run 缺少该对象时按未开始返回 | 不读取或推断分类评分，不修改 Run、评分、Git 或来源 |
| `save_run_initial_assessment` | Run 初评受控写入 | 只修改注册 Run 的 `human-score.json > initial_assessment`，最多 10000 字；要求界面提交读取时的 SHA-256，候选经独立脚本原子替换、仓库校验和回滚 | 不修改分类分、总分、最终结论、原 `summary`、AI 评分、Run、Case、图片或 registry；冲突时不自动覆盖 |
| `build_codex_task` | Codex 任务只读编译 | 重新解析已登记 Prompt/Skill 版本及可选 Run/Case/覆盖率/模型/人工初评，生成“评估 Run、创建下一版、升级为 Skill、诊断修复”四类中文任务正文和稳定引用；语义版本建议仅为文本 | 不写仓库、不启动或调用 Codex、不发送消息、不创建版本、不执行 Git、不发布或推荐版本、不执行修复、不安装/调用/执行 Skill |
| `run_repository_diagnostics` | 固定仓库只读诊断 | 重新验证仓库身份，并仅调用仓库内固定的 `Test-YuancipuContracts.ps1` 与 `Test-PromptRepository.ps1`；返回逐项状态、摘要、耗时与最长 50000 字符的原始输出 | 不接受任意脚本、参数或输出路径，不修改仓库、不执行修复、不调用 Codex、不执行 Git；失败只允许在界面整理为可复制任务 |
| `inspect_skill_package` | 明确来源 Skill 静态检查 | 仅检查用户当次选择的单一文件夹；预检 500 文件、100 MB、12 层与链接边界，再调用仓库内固定静态检查脚本，返回哈希、分类、结构问题、安全阻断和执行状态 | 不跟随链接，不安装、不调用、不执行 Skill 或包内脚本，不写来源或仓库，不接受前端指定检查脚本 |
| `import_skill_workspace` | 受控未登记 Skill 收件 | 重新检查来源、安全阻断、家族、Prompt/Skill 父版本、目标版本未占用后，调用固定导入脚本，仅复制到 `.fr-meta-prompt/yuancipu/workspaces/skill-imports/<prompt>@<version>`；保留父引用、来源 Prompt 双语与检查报告 | 不覆盖现有工作台，不改 registry、正式版本或来源，不安装/调用/执行 Skill，不运行包内脚本，不发布、不推荐、不执行 Git |
| `assess_comparison_controls` | A/B 受控性只读检查 | 只解析两个已登记 Run 及各自 `run.json`，快照 Prompt、Case、模型链、覆盖率和已生成机位，并报告共同机位、单侧机位与结构化风险 | 不读取或比较图片质量，不评分、不替用户选优，不创建或修改 Comparison、Run、Case、Prompt、图片或 Git；风险确认仅发生在界面状态中 |
| `load_comparison_draft` | 本机对比草稿读取 | 按规范仓库路径哈希与有序 A/B Run 对读取应用配置目录中的单一草稿；重新解析注册 Run 并核对共同机位快照 | 不读取仓库 Comparison，不把 B/A 草稿冒充 A/B，不修改仓库、注册表、Run、图片或 Git |
| `save_comparison_draft` | 本机对比草稿写入 | 重新解析两个注册 Run 并重算共同机位；只接受共同机位的 `a_better`/`b_better`/`equal`、1—2000 字人工原因，以及各不超过 10000 字的整组总体备注和改进要求；原子写入应用配置目录 | 不创建 Comparison ID，不修改仓库、注册表、Run、评分、图片或 Git，不自动产生结论、理由或改进建议；软件汇总值不作为写入参数 |
| `start_repository_watch` | 仓库只读监听 | 仅监听 `registry.json`、`prompts/`、`evaluations/`、已有 `resources/` 与 `compositions/` | 不监听 `.git`、应用构建目录、缓存和仓库外路径 |
| `list_current_resources` / `read_current_resource` | 当前资源读取 | 读取稳定 ID 对应当前内容与单卡来源；list 默认排除已删除卡，显式 includeArchived=true 供资源卡库的已删除／恢复视图使用；旧版本投影明确显示待迁移 | 不改写旧 ID@版本含义，不拼接历史动作正文，不把已删除卡默认提供给组合候选 |
| `create_current_resource` | 当前动作／版型创建 | 仅两类资源；软件分配稳定 ID，共享锁内保存原图与来源清单、最后提交当前卡；图片格式、解码、大小与 LFS 规则校验 | 不覆盖已有资源或外部原图；用户提炼说明只作维护输入；创建不冒充整理完成 |
| `get_current_resource_usage` | 当前卡引用只读预检 | 读取指定稳定 ID 的修订、内容摘要、使用关系摘要及引用组合／动作集，供删除前显示影响 | 不修改引用、不删除卡片、不扫描历史提示词正文 |
| `set_current_resource_archived` | 当前卡可恢复删除／恢复 | 仅切换稳定卡片的 archived 状态；复核当前修订与摘要，删除还须匹配预检 usage_hash；共享锁内提交并增加修订 | 不物理删除卡片或原图，不自动移除组合／动作集引用，不改写旧成品；内容或引用冲突时停止 |
| `update_current_resource_images` | 当前动作／参考版型的受控换图 | 只接受明确选择的新图与 replace／append；图片解码、格式、体积、路径与 LFS 校验后保存来源，核对修订／摘要并标记 source_review_required；保留一次撤销 | 不修改外部原图，不删除历史图片，不改变稳定卡片 ID，不允许给无图原生基线原地换款；保存图片不冒充整理完成 |
| `save_current_resource` / `undo_current_resource` | 当前资源受控写入 | 格式2校验、修订与摘要复核、仓库提交锁、原子提交和一次撤销 | 不修改旧资源版本和原图；冲突或失败保留原内容 |
| `start_resource_update` | Codex 单卡/批量更新执行 | 固定独立资源规范 ID／修订／摘要、本卡及相关图；不把提示词版本作为卡片维护基准；直接启动已安装 Codex 只读任务，候选校验后由软件写回 | 不接受任意命令/脚本/模型参数，不让 Codex 直接写正式卡；不把任务生成冒充更新成功 |
| `get_resource_update_job` / `cancel_resource_update` | 更新任务状态 | 读取该仓库任务逐卡状态；取消仅影响本软件拥有的任务子进程 | 不停止其他 Codex 任务，不删除原卡或原图 |
| `list_compositions` / `check_composition` / `read_composition_artifact` | 组合与产物读取 | 解析所选资源、诊断变化与兼容，按登记结果读取成品 | 不自动重写旧成品，不要求旧资源快照齐全才能复制现有文本 |
| `save_composition` / `build_composition` | 组合/双语草稿受控事务 | 稳定 ID 方案、精确构建依赖；共同提交锁和输入复核后登记双语草稿及结果 | 不发布、不推荐、不执行 Git；已发布或被任何 Run 引用的草稿禁止原地重建 |
| `stop_repository_watch` | 本机进程状态 | 停止当前监听器 | 不删除任何文件 |

资源更新是独立的真实执行入口，使用本机已安装并已登录的 Codex；原 `build_codex_task` 仍只生成可复制任务文字。当前规范必须由界面明确选择基础版本，并显示资源格式。更新任务输入与结果保存在仓库忽略目录 `.fr-meta-prompt/resource-updates/`，逐卡只发送必要事实和参考图。正常候选通过校验后直接写回；批量失败独立处理。模型负责候选语义整理，软件校验格式、身份、物理条件标记及并发一致性，代表卡仍须做图文验收。

参考图更新与卡片删除共用当前修订／内容摘要检查；删除还校验预检时的使用关系摘要。旧 Codex 任务不得越过这些检查覆盖换图或删除后的卡片。新图标记 `source_review_required` 时，不能直接设为可用参与融合；需由规范更新完成复核，或由用户校正字段并明确确认核对，再通过保存校验。

## 3. 路径边界

1. 每个接收仓库路径的命令都先执行完整仓库身份校验。
2. 注册表中的相对路径必须解析到已确认仓库根目录内部；绝对路径、`..` 和越界链接被拒绝。
3. Manifest 中的内容文件仅检查存在性，且必须停留在版本目录内。
4. 当前没有启用 Tauri FS 插件、Shell 插件或 Asset Protocol，因此前端不能自行读取本机文件或执行命令。
5. 收件来源是唯一允许位于仓库外的读取范围；它必须来自当次原生拖放或文件选择结果，只接受 JPG/PNG/WebP，最多 32 个入口、60 张图片、5 层目录，不跟随符号链接。
6. 视觉哈希缓存以规范路径、文件大小、修改时间和算法版本为键，位于操作系统应用缓存目录；缓存可随时删除重建，不进入仓库、Git 或来源目录。
7. 正式收件先写入仓库 `inbox/` 下唯一 `.partial` 目录，内容完整后才原子改名；来源路径必须在 Rust 端逐项复验，投递包中的图片均为副本。失败时恢复调用前的 `registry.json` 与本机活动状态，只清理本次新建的直接 Case/Run 子目录；投递包保留用于诊断。
8. Run 初评候选只允许位于 `.fr-meta-prompt/yuancipu/temp/run-initial-assessment/`；脚本再次核对 Run 注册路径、当前评分文件哈希和候选身份。外部变化会停止保存，界面必须展示本地与仓库两份文字供用户选择。
9. Skill 来源是另一项允许位于仓库外的显式读取范围；必须来自当次文件夹选择或拖放。导入前 Rust 与固定脚本双重检查数量、体积、层级、链接和安全阻断。包内脚本作为普通字节复制和列出，永不执行。
10. A/B 受控性检查只接受两个稳定 Run ID，并通过注册表反查受控路径；共同机位只来自两侧 `generated_shots` 的交集。风险确认不会写入仓库，正式 Comparison 的持久化必须走后续独立写命令。
11. Comparison 草稿按规范仓库路径的 SHA-256 和有序 A/B Run 对隔离保存在应用配置目录。每次读取和写入都重新计算注册 Run 的共同机位；共同机位变化时停止恢复，不自动迁移陈旧判断。草稿不是正式 Comparison，也不进入 Git。

## 4. 统一错误格式

所有可能失败的白名单命令返回：

```json
{
  "code": "repository_index_failed",
  "message": "面向用户的中文说明",
  "recoverable": true
}
```

界面显示 `message`；诊断页保留 `code`；`recoverable` 用于决定是否提供重试或重新选择入口。不得向普通界面泄露调用栈、秘密或无边界的绝对路径清单。

## 5. WebView 防护

应用启用 Tauri CSP，仅允许本地应用资源、IPC、内联样式以及本地 `data:`/`blob:` 图片。当前不允许远程脚本、远程字体、远程图片或任意网络连接。未来启用本机图片 Asset Protocol 时，必须同时增加显式目录范围，不能使用全盘通配。

## 6. 后续写命令规则

任何新增编辑、发布、推荐版本、归档或同步命令都必须：

1. 单独加入白名单并记录目的。
2. 接收稳定对象引用而不是任意输出路径。
3. 在 Rust 端重新解析并验证目标。
4. 复用 P2 的预检、临时文件、原子替换、写后校验与回滚规则。
5. 不把 Git、Shell 或 Skill 执行能力直接暴露给前端。

四个管理写命令 `save_version_management_annotations`、`set_version_representative_run`、`set_family_cover_run` 和 `set_version_visibility` 均使用界面当前持有的 `management.updated_at` 作为乐观并发令牌。若 Codex 或另一应用已改动文件，命令返回 `management_conflict` 并停止保存，不自动覆盖任一侧。

推荐版本事务比普通管理注释更严格：`read_recommendation_preflight` 同时返回 `registry.json`、`management.json` 的 SHA-256 和本地分支 HEAD，`set_recommended_version` 要求三者完全一致。目标为草稿时允许继续，但界面必须显示“未发布推荐版本”；这一风险确认不等于发布授权。

发布事务使用独立的 `read_publication_preflight` 和 `publish_version`：界面必须展示生命周期变化、推荐版本保持不变、硬阻断、证据风险、两个实际写入文件、本地分支与确认 HEAD。registry、目标 Manifest、management 三份 SHA-256 或 HEAD 任一变化都中止；只有“没有登记 Run”可以经第二个明确确认继续，双语、哈希、迭代总结、Changelog、生命周期、Skill 静态安全和 Git 历史失败始终不可绕过。

关键状态本地历史由仓库内固定的 `New-YuancipuLocalHistory.ps1` 执行，前端不能传入文件路径、提交消息或 Git 参数。脚本只从稳定 Prompt ID、版本和操作类型推导两个目标文件；使用独立临时索引、`commit-tree` 与带旧 HEAD 条件的 `update-ref`，不使用 `git add .`、不执行 hooks、不拉取或推送。目标文件必须在操作前相对 HEAD 与主索引干净；其他工作树和暂存区改动允许存在但必须原样保留。

`save_run_initial_assessment` 使用整个 `human-score.json` 的 SHA-256 作为更严格的乐观并发令牌，因为最终人工评分可能由 Codex 或其他流程写入同一文件。指纹变化时命令返回 `run_initial_assessment_conflict`；即使外部变化与初评字段无关，也必须先比较再选择，避免覆盖最终评分新证据。


## 独立规范与资源迭代命令（2026-09-15）

- `get_resource_card_standard`：只读独立规范；校验仓库内路径、固定正文及 Schema 摘要，拒绝未登记变更。
- `start_resource_update`：接收所选 ID 与 `expectedStandardHash`，更新前后检查规范、卡片和参考图；无版本下拉参数，不会按最高提示词版本自动换规则。
- 桌面程序 `--resource-iteration <request.json> <response.json>`：协议 1，仅允许 `preflight`、`create`、`finalize`、`verify`；结构化输入，不接受任意脚本。响应必须是新文件，已有文件不覆盖。
- 迭代创建和完成共用组合编译器、仓库锁及原子事务；明确绑定所选稳定 ID，锁定当前修订；就绪、接口、源码、并发任一检查失败则不提交。正式版及已有 Run 的版本禁止完成阶段原地重编。
- `verify` 只检查指定新版本与当前所选资源及自身规则的对应关系，不重写历史成品，也不会要求所有历史版本保持与当前卡片同步。
