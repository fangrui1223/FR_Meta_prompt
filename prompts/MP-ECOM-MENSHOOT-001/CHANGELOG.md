# Changelog

## 1.3.0 — 2026-09-18 — draft

依据父版1.2.0七图正确排序、同一B提示词两次生图复测和用户明确的通用性要求创建。两图重复出现商品结构偏差，且相关形状信息已在GPT分析/提示词中丢失；不把责任全部归于生图后端。

- 逐张观察实际产品整体/细节图，建立product_observations，交叉核对形状、连接、层次和表面。重要基础结构也须保留，简单款不虚构特殊设计。
- 写完prompt后回看原图，输出source_image_recheck和逐特征feature_checks，防止只在自己的文字之间闭环核对。
- 分析证据池与生图参考分开；精简附件不丢必要事实。同批前序事实变更记录证据，新批次重建，通用母版不写入本次商品答案或品类禁词。
- 固定batch_lock字段路径和实际附件连续编号；每个image_task只有一个候选，默认同词重复，计划变化单独说明；下一步列清实际图片顺序。
- 同步双语、任务说明和独立复测包，保留原有两次人工批准；上限与尺寸限制不恢复。冻结原始复测证据，不创建虚构评分或Run。

兼容性：parent_version=1.2.0，普通非资源型双语草稿。输入任务表不增加必填项；输出新增观察、复核、事实变化和候选模式字段。依赖旧candidate_count批量循环或嵌套product_signature的接入方需按新契约调整。本版尚未实际模型测试，规则修改不等于视觉问题已解决。

English: Adds image-grounded observations, original-image rechecks, feature carry-through, same-batch fact-change records and explicit separation of analysis evidence from generation references. One task now represents one candidate, with identical-prompt repetition by default and explicit planned variations. No product-specific answers or category blacklist are prefilled. Original approval gates and the absence of manual image-count/dimension limits remain. Draft only; no visual improvement is claimed.

## 1.2.0 — 2026-09-18 — draft

依据用户提供的1.0.0完整推理输出与两张主样片候选创建；父版1.1.0已取消参考图上限。用户确认8张实际生图参考顺序正确。领口可见结构被泛化描述，成片领口错误，另有穿法与衣身连续性问题；不能据此认定唯一原因。

- 取消画幅、像素尺寸、分辨率的必填项、默认值和未确认阻断；继续不填参考图上限。实际生图模型名称仍保留。
- GPT从本批图片提取product_signature，并用must_preserve_feature_ids将关键形状关系带入各相关提示词；不写死本次衣服的结论。
- 核对实际附件和文件名，避免未传图片、错误部位和unknown在下游变成确定事实。
- 检查穿法、衣物连续性与遮挡；保留原来的两次样片批准和独立扩展阶段。
- 保存原始输出、参考和两张候选及定性诊断。两个候选均为镜头01，已生成镜头覆盖率1/8；没有虚构评分、正式Run或整组稳定性结论。

兼容性：parent_version=1.1.0，普通非资源型双语草稿。删除尺寸参数字段，增加GPT生成的关键结构与逐镜头引用字段；旧版保持原样。1.2.0未实际模型测试，规则修订不等于视觉问题已解决。

English: Based on the supplied 1.0.0 primary-sample test, this draft derives from 1.1.0. Removes required output-format settings and their gates while retaining the no-reference-cap policy. Adds image-derived product signatures, structural carry-through, attachment reconciliation and clothing-continuity checks. Original evidence is retained; no visual success or stability is claimed for 1.2.0.

## 1.1.0 — 2026-09-18 — draft

根据用户在实际PLAN操作中的要求，移除MAX_REFERENCE_IMAGES字段以及数量上限未知导致的阻断，不再要求用户预先查询和填写参考图上限。

- 双语正文和批次/继续执行/验收模板同步移除字段。
- 四类主参考按当前视角组织；扩展加固定样片，细节仅在本镜头必需时选择，不默认全部附上。
- 操作说明同步简化；真实平台返回附件数量错误时再处理。

兼容性：parent_version=1.0.0；普通非资源型草稿。1.0.0保持原样，其他模型参数、批准条件和逐调用映射不变。本版尚未进行推理模型或生图验证。

English: Removes the user-entered reference-image maximum and unknown-limit gate; selects necessary references per shot. Parent 1.0.0 remains unchanged. No visual test is claimed.

## 1.0.0 — 2026-09-18 — draft

新增四图男装成组拍摄家族。原因：用户确认约 8 张独立成片、商品严格保真、上身版型以已确认样片为准、场景氛围连续并允许计划内穿法变化，需要分阶段确认及扩展，现有单张换装/版型迁移或女装九机位契约不适用。

- 中文母版与语义等价英文版，共用 PLAN、EXPAND（VERIFY/BATCH）、REVIEW 阶段。
- 产品原图与确认样片分工，主样片和验证图批准与批次、修订、候选 ID 绑定。
- 逐调用附件排序、角色映射、上限检查、独立扩展和每镜头候选筛选。
- 可调整的 8 张镜头结构、自然光影与穿法变化、产品硬伤优先的验收和修正。
- 提供批次、继续执行、验证批准、验收模板及双语 RunningHub 说明。

兼容性：新独立家族，parent_version=null；不替换既有版本，无动作卡/版型卡绑定。元提示词仍为 draft。未创建测试 Case/Run，尚未证明生图一致性或后端优劣。

English: Initial independent bilingual draft for a sample-approved menswear shoot. Adds whole-set planning, primary and expansion-validation gates, per-call reference mapping, independent expansion and product-first review. No parent or resource bindings; no visual test or superiority claim.
