# 试验工作台接口契约 v1

本契约对应实施计划 E1。H1 完成后据此实现；所有写入测试使用隔离资料。

## 对象

JSON 使用 camelCase，仓库原有正式对象保持其 snake_case 格式。

- `Experiment`：`schemaVersion:1`、`id`、`promptId`、`baseVersion`、`title`、`status:active|ended|retained`、`revision`（每次写入递增的乐观锁）、`currentRevisionId`、`activeReferenceGroupId`（可空）、`createdAt`、`updatedAt`、`revisions[]`、`referenceGroups[]`、`batches[]`、`rating:null|C|B|A|S|SS|SSS`、`feedback`、`iterationRecord`、`messages[]`、`archive`、可空`activeJobId/pendingCandidateId`。
- `Revision`：`id`、`createdAt`、`draft:{"zh-CN":string,"en-US":string}`、`resourceBound:boolean`、`ruleSources`（普通稿为空；资源稿按语言、模块文件名保存规则正文）、`resourceFingerprint`、`resourceRecipe`、`resourceSnapshot`（资源实际内容、依赖和生成模块/规范快照）、`reason`。修改提示词产生不可变内部修订，不登记正式版本。
- `ReferenceGroup`：`id`、`title`、`images[]`。已被结果批次引用的参考组不能改变图片或职责；调整时派生新组，旧批次关联保持。
- `ResultBatch`：`id`、`title`、`revisionId`、`referenceGroupId`（可空）、`createdAt`、`images[]`、可选`platform/model/executedPrompt`。每批明确绑定实际稿和参考组，允许给旧批次补图。
- `Image`：`id`、`path`（仓库内相对路径）、`originalName`、`sha256`、`width`、`height`、`role`（参考图）、`shot`（结果图可选）。图片ID独立，shot不是唯一键；顺序以数组顺序为准。
- `iterationRecord`：`reason`、`actualChanges[]`、`confirmedImprovements[]`、`remainingIssues[]`。AI只填实际改动与待验证目标，人工确认才能记录视觉改善。
- `archive`：`status:none|pending|complete`、可选`id/path/commit/error/primaryReference`；失败保留同一ID，重试不重复登记。
- `Message`：`id`、`role:user|assistant`、`content`、`createdAt`。

试验数据保存到 `.fr-meta-prompt/yuancipu/experiments/<id>/`。图片只复制，不移动原文件；保留后正式资料保存到 `evaluations/experiments/<id>/`，由整轮索引关联正式Prompt、Case与Run。

## 软件命令

三个命令均接收 `{repositoryPath, action, payload}`，返回 JSON 或清晰的中文错误。后端操作放入 blocking worker，UI不阻塞。记录改变均携带 `id` 与 `expectedRevision`，冲突保留用户输入并重新读取，不静默覆盖。

### experiment_command

| action | payload补充字段 | 结果 |
|---|---|---|
| list | 无 | `{experiments:[Experiment]}` |
| read | id | Experiment |
| create | promptId, baseVersion, title | Experiment |
| save | draft或ruleSources, reason, 可选iterationRecord/title | 新内部修订后的Experiment |
| restore_revision | revisionId | 从旧内容派生新内部修订后的Experiment |
| set_status | status:active或ended | Experiment |
| rate | rating, feedback, 可选iterationRecord | Experiment |
| new_reference_group | title，可选cloneFromId | 更新activeReferenceGroupId后的Experiment |
| new_batch | title, revisionId, referenceGroupId，可选platform/model/executedPrompt | Experiment |
| update_batch | batchId，可选title/platform/model/executedPrompt；不能更改稿与参考绑定 | Experiment |
| expand_sources | paths（文件/文件夹路径） | `{sources:[{path,name,bytes}],rejected:[{name,error}]}`；递归拒绝链接，不截断 |
| import_images | kind:reference或result, groupId或batchId, sources:[{path}或{name,dataUrl}] | `{experiment,accepted:[id],rejected:[{name,error}]}` |
| update_images | kind, groupId或batchId, images:[{id,role?,shot?}] | 按给定ID排序/改职责的Experiment；需覆盖容器全部图片ID |
| move_images | sourceBatchId,targetBatchId,imageIds | Experiment |
| list_roles | promptId | `{roles:[{id,label}]}` |
| save_role | promptId,label | `{roles:[{id,label}]}` |

单次import最多16个文件，单文件最多100MiB、最多100百万像素；桌面路径逐文件读取，浏览器dataUrl单批原始字节总量最多100MiB。前端按数量及字节分批，可取消未开始的批次；不得截断剩余图片后宣称全部成功。每张图片校验实际格式、尺寸、大小、路径与哈希；目录递归导入不能越过链接边界。职责role存稳定ID。全部参考图使用者可在上传后选择职责，持久自定义职责必须出现在新旧收件下拉。

图片预览复用`get_or_create_thumbnail({repositoryPath,relativeImagePath,maxEdge:512})`和`get_original_image({repositoryPath,relativeImagePath})`，原有返回字段不变。主代理增加严格的试验assets路径范围；不放开整个本机状态目录。写冲突统一返回含`conflict`标识的错误（UI保留编辑内容并重新读取当前revision）。

### experiment_ai_command

- `chat_start`：id、expectedRevision、message、可选imageIds。只读讨论，持久化消息，返回 Job。
- `chat_confirm`：id、expectedRevision、direction、可选imageIds。记录已确认方向，启动候选生成，返回 Job。
- `chat_poll`：jobId。返回 Job。
- `chat_cancel`：jobId。取消子进程，返回 Job。
- `candidate_apply`：id、expectedRevision、candidateId。核验确认时输入指纹及当前资源，应用校验通过的双语候选，返回 Experiment。
- `read_candidate`：id、candidateId，返回Candidate。
- Job：`jobId`、`kind:discussion|candidate`、`status:running|complete|failed|cancelled`、`progress`、`context:{revisionId,imageIds,imageCount}`、可选`error/message/candidateId/experimentRevision`。重启后未完成进程标记中断，已有消息和候选可恢复；通过Experiment.activeJobId继续poll，通过pendingCandidateId读取候选。
- Candidate持久保存到试验目录candidates中：`id,kind:"candidate",experimentId,confirmedDirection,inputFingerprint,baseRevisionId,draft,ruleSources,summary,actualChanges,remainingIssues,createdAt,status`。AI不得写confirmedImprovements。未传imageIds时不自动发送图片，UI显示实际选择和发送数量。

UI确认方向后可自动应用有效候选，显示差异和恢复入口。取消、错误、过期候选均不改试稿；discussion输出不能调用candidate_apply。上下文包含本轮已确认目标和选择的图片，传输范围可见。不能把模拟provider测试当作真实连接验收。

### experiment_archive_command

- `overview`：无payload，返回 `{experiments, pendingRuns, technicalChanges, otherChanges}`，按业务对象展示真实保存状态。
- `experiments`为Experiment列表；后三项为`{id,title,status,path,fileCount,actions:[]}`数组。pendingRuns的status为pending_commit，technicalChanges为technical，otherChanges为uncommitted；id为稳定业务ID或相对路径，actions本轮可为空（信息展示），不提供未经实现的按钮。试验可执行retain/retry/reopen由其status/archive.status决定。
- `retain` / `retry`：id、expectedRevision；返回 Experiment，失败时仍可读取 `archive.status=pending` 和错误。
- `fork_pending`：id、expectedRevision，返回复制后可编辑的新Experiment。旧记录保留计划及证据，`archive.supersededBy`指向新记录，`resolution:"forked"`；界面提供打开新试验并排除旧记录的待完成计数。CAS尚未发生时只解除可证明属于旧事务的锁，不为解锁提交过期资源；CAS已经成功时完成索引恢复。
- 同一次保留固定archiveId、版本和Run/Case分配。最终稿登记为可继续优化的正式草稿版本；历史已执行修订独立保存并具有明确稳定映射。不同参考、不同修订或同镜头重试可拆成多个内部Run，由整轮索引聚合；全轮人工满意度不伪造逐Run视觉评分。
- 历史执行稿正式保存在 `evaluations/experiments/<archiveId>/revisions/<revisionId>/`，具有稳定execution_reference与全文哈希。Run的`execution_artifact`指向实际执行稿；`prompt_reference`只有与正式Prompt全文等价时才填写，否则为空，`primary_prompt_reference`仅用于整轮归属，不能当作效果归因。Run读取、索引和校验同步支持此区别，不为每次内部修订生成隐藏Prompt节点。
- 提交仅包含整轮资料和所需依赖。共享注册表/家族元数据按本操作语义增量投影到HEAD；已有暂存内容和意图保留。目标已有暂存或并发HEAD变化则明确阻止/恢复，不夹带其他待办。
- 提交前对待提交树校验引用、JSON和LFS；图片指针与实际对象均验证。历史待完成不是本机丢失。归档恢复日志覆盖复制、登记、校验、提交中断。
- 一个用户批次超过60张时映射为多个内部Run，`batch.run_ids`聚合，全部图片仍属于原用户批次。`measurement_basis:"received_outputs"`和`planned_coverage_status:"not_assessed"`区分收件数量与计划机位覆盖；新Run在详情显示收到的张数，不把内部1.0收件比率冒充家族全机位覆盖。
- retain预检失败不分配正式ID；建立计划后固定源revision/文件哈希与全部目标ID，试验进入只读pending；retry只执行原计划。提交保存唯一archive标识与预期树，状态回写失败时按提交真实内容恢复，不能重复提交。

## Rust协作边界

存储模块 `experiments.rs` 提供 `pub(crate) read_experiment(root:&Path,id:&str)->Result<Value,String>` 与 `write_experiment(root:&Path,value:&Value,expected_revision:u64)->Result<Value,String>`。内部write检查并发并原子保存，调用者负责取得 `resource_current::lock_repository(root)`，避免嵌套锁。ID和路径验证由存储模块共享；AI与归档不可绕过。

主代理在composition模块提供 `pub(crate) experiment_preview(root:&Path,prompt_id:&str,version:&str,rule_sources:Option<&Value>)->Result<Value,String>`，返回 `{draft,resourceBound,ruleSources,resourceFingerprint,resourceRecipe}`；调用者持锁，函数不登记或修改父版。资源包生成另提供受控无登记stage入口，由同一编译器生成完整双语及规则/资源依赖，不能手工拼接旧模块。正式归档前重算资源并比较实际测试稿，不将新编译正文冒充旧结果。

## 共享验收样本

同稿初测3张 → 同镜头补4张 → 新参考组 → 修改提示词 → 给旧稿旧参考补图 → 整轮评级 → 结束/恢复 → 保留中断 → 重试。断言所有图片仍有唯一ID及原始稿/参考映射，评分与保留独立，只有保留后才登记正式节点。额外覆盖已有暂存、无关脏registry、资源变化和AI取消/过期候选。
