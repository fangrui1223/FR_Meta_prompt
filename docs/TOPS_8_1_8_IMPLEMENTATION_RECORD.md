# TOPS 8.1.8 实施记录

## 交付与用户决策

- `MP-ECOM-TOPS-001@8.1.8#zh-CN`、`MP-ECOM-TOPS-001@8.1.8#en-US`；父版本8.1.7，draft / untested，不发布或推荐。
- 用户确认：裤装目标随本卡长期生效，适用于兼容长裤；按每批图4保留真实入镜墙影，仅排除画外地影；明确批准增加可选裤装能力并同步规范、界面与编译器。
- 当前组合：`CMP-1789523564984869100-62080-0`，V01。9张动作ID及顺序保持8.1.7：0001、0002、0003、0005、0007、0017、0030、0034、0035；完整ID均以ACT-POSE-开头。
- `FIT-CARD-0001#revision-4`；上衣五项几何与revision 3完全一致。规范为`FR-RESOURCE-CARD#revision-2`。
- 依赖摘要：`sha256:a81c0bcb115b9fe4657d39947ba2b15d27b8ec81f1b88b94a58976a905912866`。

## 证据与判断

依据用户对RUN-20260916-001的定性反馈，复核该Run九宫格、CASE-ECOM-TOPS-008@1.0.0的图4及实际九条英文提示词。图4为浅色无缝影棚，脚旁地影向画面右侧延伸；04—07膝上结果在腿旁背景出现明显斜影。九条共享段都正向要求地面接触/地面投影，局部才声明地面或投影在画外，04还留下“地面大部分在画外”的模糊空间。这是可直接修正的文本冲突，不能据此断言是生成偏差的唯一原因。

06/07已经写70mm/75mm，仍出现斜影，故单独加长焦不能解决已观察问题。更长焦段可以收窄视野；机位/取景需要与图4空间一致，不能靠极低角度把未知背景带入。原机位焦段和高度范围保留，只在兼容范围内辅助排除画外区域。基础光学参考：[Nikon Understanding Focal Length](https://www.nikonusa.com/learn-and-explore/c/tips-and-techniques/understanding-focal-length)。

只记录本轮证据和改动，不改Run的人工结论或评分；没有新图，不声称视觉问题已经解决。

## 规则变更

1. 共享Scene and lighting只承载固定空间与光场，排除所有人物投影和脚底接触暗部。
2. 局部先解析来源、接收面与实际取景，再描述入镜投影。脚部出框不等于远处地面必然出框；无法确认接收面时不额外造影。禁止把全身地影抬到腰腿旁当墙影。
3. 画外地影不作为任何小节的正向成像要求；禁止先要求地影、再声明它不可见。真实入镜墙影、主体自身明暗和全身自然地面接触保留。
4. 可选裤装几何只覆盖兼容长裤的松量与长度；图3继续定义单品、颜色、材质、洗水、腰头、口袋、接缝及鞋款。新字段缺省的卡不继承阔腿目标。
5. 本卡目标为髋下到裤口连续阔腿，前裤脚覆盖鞋面并形成克制自然折落，后裤脚近地且允许轻触；避免夸张堆积、穿模或拖尾。动作可局部抬脚，不强制每张接地；半身不为裤脚扩大取景。
6. 九动作、四图直传、原生裁切、5%—8%头顶留白、小头长腿体态、五固定小节和英文800—1200词软目标保留。

## 可选资源与软件实现

`fit.companion_trousers`含applicability、leg_volume、hem_landmark、structural_constraints、evidence_scope五个双语字段。仅裤管容量和裤脚落点增加裤装几何；其他字段限制使用范围。对象缺省保持旧卡行为，启用时校验字段完整性与双语内容。

界面提供可选开关和双语编辑，资源摘要展示裤装要点；自动整理禁止悄悄丢掉已有裤装目标、禁止从上衣图偶然推断裤装。保存继续使用期望revision/hash与当前规范依据；编译器只从实际选中当前卡重建双语正文。本次通过同一软件安全保存接口得到revision 4，再经New-MetaPromptVersion/Complete-MetaPromptVersion编译，未手工修改生成模块、完整Prompt或旧版内容。

测试覆盖：旧卡不启用、缺失/未知字段拒绝、保存后上衣五项不变、过时期望值拒绝、旧成品不变直到显式重编、双语新字段落地、自动整理不能丢字段或引用旧正文。

## 验证与限制

- 项目校验：2726项，0错误、0警告。
- 8.1.8当前资源新鲜度检查通过，双语字段完整进入编译正文。
- 646个预存TOPS版本文件SHA256与本轮开始时相同；本卡上衣五项几何完全相同。
- 8文件精确补丁通过git apply --check、实际重放及逐文件SHA256一致性检查。

前端`npm run build`（TypeScript + Vite）通过；后端`cargo build --release --offline`通过，工作区release程序已更新。没有完成交互界面端到端点击测试。

`cargo test --lib --offline`：162通过、6失败、4忽略。新增资源/编译回归均通过；失败项为：

- diagnostics::tests::current_repository_passes_all_read_only_diagnostics
- management::tests::family_display_name_is_editable_without_mutating_registry_or_manifest
- management::tests::language_workflow_transaction_writes_only_an_isolated_repository
- management::tests::publication_requires_the_only_risk_override_and_writes_an_isolated_repository
- management::tests::recommendation_transaction_writes_only_the_two_isolated_files
- management::tests::released_version_keeps_content_immutable_but_allows_management_annotations

失败输出集中在Test-YuancipuContracts对已有8.1.3—8.1.7的compiled module source policy、direct edit flow及compiled build ID检查。本轮没有修改这些历史文件，也没有通过删除旧版本、放松历史校验掩盖失败。未进行基线全套复跑，故不将这些失败宣称为已证实的基线通过/失败对比。

8.1.8尚无新的九条思考输出或生成图；重复运行稳定性not_assessed。下一批重点复核04—07背景接收面和08/09阔腿/盖鞋/后裤脚表现。

## Git隔离与实现归档

本轮开始时整个桌面软件目录及资源规范配置/当前资源schema尚未纳入Git，已有大量其他开发内容。工作树已经实装并构建本次修改；为避免将整套先前未提交软件作为本轮新增，提交[精确补丁](patches/TOPS_8_1_8_RESOURCE_EXTENSION.patch)及[基线/结果哈希清单](patches/TOPS_8_1_8_RESOURCE_EXTENSION.json)，只包含本轮对这8个已有文件的差异。补丁需要清单指定的工作树基线，不是独立软件发行包。

新规范2、当前卡/undo、本次Prompt/组合及迭代文档直接归档；共享注册表/README/CHANGELOG/蓝图只暂存本轮变化，保留其他工作树记录和待处理Run。
