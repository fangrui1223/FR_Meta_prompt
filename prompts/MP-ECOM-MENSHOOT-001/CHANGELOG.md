# Changelog

## 5.0.0 — 2026-09-21 — draft

用户在4.0.0测试中确认：主样片01应与扩展使用统一人物比例；第一阶段提示词足够详细，但第二阶段即使带入产品JSON和三张细节图，逐镜头提示词仍明显过短并容易丢失商品细节与空间结构。经逐项确认，本版升级为可复用批次档案和逐镜头完整编译。用户截图仅记录提示词输出行为，不是正式Run或生图效果证据。

- 01—08统一使用自然时装模特比例模板；01仍最大限度保持图4机位、透视、姿态关节点、主体中心/总体占位、裁切和空间关系。15%—20%头顶留白仍只适用于02—08实际全身镜头。
- 细节输入明确分为`检查重点`与`人工商品事实`；未标记说明默认是检查重点。原文与规范化观察/事实分开保存，清晰图像冲突会阻断受影响提示词，执行提示词不写证据来源或复核状态。
- 产品JSON升级为批次档案schema_version 3，增加`user_detail_inputs`、`canonical_product_core`、`targeted_negative_guards`、`scene_profile`、`narrative_camera_language`和`approved_anchor_profile`。2.0.0—4.0.0可核对后自动迁移，纯迁移不增加`product_revision`。
- 每个01—08镜头逐字复制完整`canonical_product_core`，再追加本镜头可见细节与穿法；不可见商品部分仍是约束但不强迫露出。搭配只写本镜头必要内容，禁止项缩为少量有证据的高风险保护。
- 每镜头完整带入`canonical_scene_identity_core`。场景不固定物件坐标，可改变角度和可见元素，可进入建筑、材质、植被、尺度与光影逻辑一致的相邻或延伸区域，并允许轻微时间/光线推进；无依据的昼夜、天气或地点跳变禁止。
- 图4始终是场景真值；A01只贡献已接受的可见版型、穿着状态、人物表现与影像质感，A01场景漂移不传播。
- 新增细节或事实不自动重做A01：不可见、不清或一致时更新档案继续；清晰可见且冲突时暂停受影响镜头，由用户决定是否重做。
- 默认同一响应输出02—08；接近上限时只按完整镜头分页，不压缩核心、不新增批准、不重写已完成镜头。
- 新增提示词外逐镜头传递覆盖检查表；失败先修正提示词再交付。覆盖表只证明文本包含关系，不证明生图模型服从。

兼容性：`parent_version=4.0.0`；普通非资源型重大草稿。档案schema由2升至3，逐镜头输出契约与人物比例权限发生不兼容变化，因此采用major版本。旧档案需自动迁移；旧A01在原始参考角色未变且用户继续认可时可使用，但场景漂移不能成为后续基准。尚未执行5.0.0真实推理或生图复测，不声称实际视觉问题已解决。

English: Breaking draft from 4.0.0. Adds batch archive schema v3, explicit inspection-focus versus asserted-fact handling, verbatim canonical product and scene cores in every shot, one shared physique across shots 01–08, flexible but evidence-bounded scene continuity, an external carry-through coverage table, and complete-shot pagination. User screenshots document prompt-output compression only; no 5.0.0 visual test has been completed.

## 4.0.0 — 2026-09-21 — draft

用户要求从3.0.0创建新版本，第一阶段不再固定半身商品展示，而是“参考图4是什么样，主样片就出什么样”：只替换图1人物、图2产品和图3搭配。经逐项确认，图4对主样片拥有最高镜头结构权限；扩展镜头则继承其叙事主体氛围与镜头语法，但不复制同一动作或组成严格连续故事板。本轮示例图只用于需求说明，不是3.0.0运行结果或4.0.0成功证据。

- 主样片01严格复刻图4的相机视点与透视、主体相对位置和占比、关节点与姿态、裁切、前后景遮挡、背景结构/物件和光影落点；删除固定头至大腿构图。图4实际人物比例与构图优先于扩展阶段的数值规则。
- 图1负责人物身份、五官与基础发型；图4负责表情、视线、头部角度、动作和表演强度。图2与实际细节图负责商品事实，图3负责搭配单品，图4负责穿着、拿持、脱下或摆放状态。
- 单品结构与图4状态不兼容时做情绪/状态等价转译，不虚构商品结构；真实单品长度、厚度、松量和垂坠可自然改变原服装轮廓。图4文字、品牌、水印和叠加版式排除。
- 02—08采用“同一叙事世界＋弱叙事节奏”：动作、表情、机位和取景可以变化，不要求严格时间、因果或逐帧连续；只补全同地点相邻空间。
- 图4呈现或强烈暗示时可延续动态模糊、失焦、遮挡、颗粒和非常规构图。氛围可以降低商品可见度，但不能让可辨结构错误；环境光可合理改变画面颜色表现。
- 默认8张整组至少2张“叙事内清晰”镜头，A01符合时计入1张；镜头编号、景别和动作动态选择，仍保留整组影像语言，不转成目录商品图。
- 新增可见的叙事氛围与镜头语言摘要；删除固定“松弛、自然的男装店铺”基调。画幅与尺寸仍由用户在平台端控制。
- 3.0.0的人物比例和15%—20%全身留白只约束02—08；产品JSON、一次样片批准、直接扩展、完整原图＋末尾A01、默认单张起步及模型/平台外置保持。

兼容性：parent_version=3.0.0；普通非资源型重大草稿。主样片构图、图4权限、输出顺序和扩展规划契约发生不兼容变化，因此采用major版本。2.0.0/2.0.1/3.0.0产品JSON可核对后迁移；已有A01若参考设置未变且用户明确确认，可继续扩展。尚未执行4.0.0真实推理或生图复测，不声称镜头复刻、叙事识别或商品稳定性已经改善。

English: Breaking draft from 3.0.0. Primary shot01 now treats Image4 as the absolute shot blueprint while replacing identity, product and styling and excluding overlays. Expansion derives one narrative world with weak rhythm, supported cinematic effects and at least two narratively clear frames across the default set. Expansion-only body/headroom targets no longer alter shot01. No 4.0.0 reasoning or visual test has been completed.

## 3.0.0 — 2026-09-21 — draft

用户完成2.0.1流程后确认主样片头部略大、部分扩展图头部更大、全身腿不够显长且头顶留白不足；逐项确认比例、构图与输出契约后创建本版。父版本2.0.1；用户提供的全身图仅用于本轮规则设计，没有加入运行时参考接口或作为视觉测试结果。

- 新增独立人物比例板块：完整人物视觉约8.3—8.6头身；近正面含发型头宽约为自然肩架35%—40%；斜侧与侧面继承三维尺度；腰部至鞋底约占完整身高58%—61%。数值只作视觉引导，不得机械拉伸身体或上衣。
- 图1继续决定身份与发型，A01继续决定上衣版型、穿法和摄影风格；人物比例规则可纠正A01略大的头部或不足的腿身比例。核心上衣肩线、衣长、袖长、松量、下摆和廓形保持商品保真。
- 所有实际采用全身景别的镜头，从画面上沿到发型最高点保留15%—20%画面高度，鞋脚完整入画。构图边界不规定机位或姿态。
- 每镜头仍为一个可复制text块，内部将商品与穿法、人物身份与比例、构图边界、机位与姿态、场景与光线、禁止改动分区。
- 生图模型选择完全外置：不再要求或显示实际后端，产品档案schema_version升级为2并删除image_backend，逐镜头提示词禁止模型/平台名。模型切换不更新JSON、不重做主样片。
- 2.0.0/2.0.1产品JSON可自动迁移：更新稳定引用、删除image_backend、按当前要求归一候选数；商品事实、有效特征ID、未知项及product_revision保持。

兼容性：parent_version=2.0.1；普通非资源型重大草稿。删除image_backend并提升产品档案schema_version，依赖旧字段的解析接入需迁移，因此采用major版本。固定原图顺序、末尾A01、一次主样片确认、直接扩展和默认单张起步保持。尚未进行3.0.0真实推理或生图复测，不声称比例与构图问题已经稳定解决。

English: Breaking draft from 2.0.1. Adds independent visual body-proportion targets, full-body headroom and complete-feet framing, keeps camera/pose separate, and divides each self-contained shot block into six content sections. Removes image-model/backend names from runtime input, output and product archive; archive schema becomes v2, with automatic fact-preserving migration from 2.0.0/2.0.1. No 3.0.0 model or visual test has been completed.

## 2.0.1 — 2026-09-20 — draft

用户确认将“默认同词生成两次”改为“先生成1张，满意即用，不满意再重试”。父版本2.0.0；没有新增模型或视觉测试证据。

- 每镜头默认候选数改为1，主样片满意即可确认；扩展镜头同样单张起步。只有用户明确要求多候选时才使用2—3次独立生成。
- 偶发画面问题可同词重试；原图支持的商品结构误判先修正产品JSON与相关提示词。重试不增加目标镜头数，不要求另建产品档案。
- 支持沿用2.0.0产品JSON，核对原图后自动更新引用，并在无本轮多候选要求时将旧默认2归一为1。商品事实、有效特征ID与未知项保留；仅设置迁移不增加product_revision或商品事实变化记录。
- 双语母版、首次/续接指令、复制卡、RunningHub说明、Schema默认值与复测清单同步；仍只确认一次主样片，直接扩展其余镜头。

兼容性：parent_version=2.0.0；普通非资源型补丁草稿。产品档案字段、图片顺序和输出分块结构保持兼容；新输出引用更新为2.0.1。已有明确批准且参考设置未变的A01无需仅因升级而重做。2.0.0与历史证据保持原样；仍untested，不声称实际生图稳定性提高。

English: Defaults to one image per shot, accepting satisfactory results immediately and retrying only as needed. Multiple candidates remain explicitly optional. Reuses2.0.0 archives after checking originals, updating references and resetting the old default count without changing supported product facts or their revision. Bilingual prompts and instructions are synchronized. Compatible patch draft; no model/platform or visual improvement claim.

## 2.0.0 — 2026-09-20 — draft

用户实际操作中仍不清楚首次输入、完整JSON复制范围及候选取词位置，要求移除第二步验证，并确认保留第一次成功样片对应的产品JSON。父版本1.6.0；本次没有新增视觉测试证据。

- 只保留一次主样片人工确认；选定A01并要求继续后，同一次调用直接输出剩余镜头。默认8张含主样片，因此新增02—08共7张，02是普通交付镜头。
- 移除扩展验证阶段、第二样片批准、日常批次/修订/候选ID/批准表/续接台账；自然语言说明当前动作与实际选图即可。
- 产品档案作为独立完整JSON块输出，保留原图支持的观察、特征、未知项、来源与少量设置；后续保持有效事实，只有证据支持才纠错并记录变更。
- 每镜头输出自包含text块，相关商品几何必须写入生图词；默认同块词独立运行2次，每次1张，用户不再查找R1-01-1/R1-01-2。
- 同步双语母版、首次/续接指令、逐步复制卡、RunningHub说明、档案Schema与复测清单；完整原图顺序、末尾A01和原图优先规则保留。

兼容性：parent_version=1.6.0，普通非资源型双语草稿。不再输出single_json_object、batch_lock嵌套产品路径或MENSHOOT-RESUME/1续接包，旧结构化输入/自动解析接入需迁移，因此采用major版本2.0.0。旧输出只能作为可由实际原图核对的迁移资料，不能直接继承旧批准。换后端不插入第二验证；参考设置改变需要重做主样片。原版本和历史证据保持不变；新版本untested，不声称提高了商品视觉稳定性。

English: Breaking change from1.6.0. One primary-sample approval leads directly to the remaining shots; no separate expansion validation or second approval. Replaces nested full-response JSON and resume ledgers with a compact, independently copyable product archive and self-contained per-shot text blocks. Preserves original-image authority, supported facts/IDs, evidence-based corrections, all-original ordering and A01 last. Legacy consumers must migrate. Bilingual draft only; no model/platform or visual consistency improvement has been demonstrated.

## 1.6.0 — 2026-09-20 — draft

用户确认在RunningHub每阶段重新调用并手工粘贴前序输出，批准执行结构分析中的减负方案。父版本为1.5.0，本次未新增视觉测试证据。

- 兼容新增OPERATION/RESUME_PACKET入口，用户只表达本轮选择与要求，流程维护批次、修订、阶段和批准字段。
- 明确人工“批准并继续”在同一次调用记录并转换阶段；只批准、含糊表态、空输入分开处理，保留两道批准门槛。
- 新增完整非递归续接包、候选台账、去重任务模板和操作摘要；实际附件仍逐轮核对，旧文件名不冒充图片。
- 补图一次原子修订；换A01/后端使旧验证失效；收片按当前有效人工决定派生；重复批准复用待执行任务。
- 新增双语首次/续接文本模板与JSON入口、续接包结构定义，更新RunningHub说明和复测矩阵；保留原四个结构化模板供旧接入方使用。

兼容性：parent_version=1.5.0，普通非资源型草稿。旧输入及batch_lock.product_*等输出路径保留，新增顶层operator_summary和resume_packet，采用minor版本；严格拒绝额外输出键的接入方需要允许新增字段。新续接包协议MENSHOOT-RESUME/1；旧版前序输出可经兼容入口导入，不能把未知来源包静默迁移。提示词不提供平台自动执行、自动保存或全局去重能力；本版仍untested，不声称商品视觉问题已修复。

English: Adds compatible short-operation/resume inputs for independent RunningHub calls, explicit human-approval conversion and same-call continuation, complete snapshots and operator summaries. Retains original fields, approval gates and image ordering. New output keys require allowance in strict consumers. Draft only; no model, platform or visual performance claim.


## 1.5.0 — 2026-09-18 — draft

用户确认固定前四张、细节按需自由添加及声明用途；先出候选，局部不清不强制补图；补细节后重新生成；确认样片始终追加末尾。

- 原始参考从固定7图改为N=4+D，D可以为0；可选细节的部位、数量、名称和顺序由用户决定。GPT保留完整清单，不选择或重排。
- 细节说明支持JSON字符串或独立多行区域，不预填当前商品答案。asset_register使用generation_reference_index，替换旧fixed_reference_index语义。
- 区分真实输入/批准阻断与视觉未知；后者记录uncertain并继续可执行词。观察先描述可见几何，不无据确定部件、左右、尺度或成分。
- A01在N+1，V01/待审图仍只用于分析；原始清单变化提升REVISION并回PLAN，修正统一重新生成。
- 双语正文、接口、任务表、操作说明及四图默认复测包同步；保留原有两次批准、单候选任务与同词重复，不恢复上限/尺寸填写。

兼容性：parent_version=1.4.0，普通非资源型双语草稿。输入增加可空DETAIL_REFERENCE_NOTES；A01图号动态，不能复用固定七图接线假设。evidence_status增加limited语义，uncertain允许ready；local_edit移除可执行/推荐分支，使用regenerate。本版尚未模型实测，规则变更不等于领口或其他结构问题已修复。

English: Four fixed main references plus zero or more user-declared details; all originals retain their order and A01 is appended at N+1. Visual uncertainty remains explicit without blocking candidates, while input/approval errors retain gates. Supplemented references raise revision and restart primary generation. Bilingual draft only; no proven visual improvement.


## 1.4.0 — 2026-09-18 — draft

用户要求固定七图接口，禁止GPT为生图重排；并确认扩展时只追加批准主样片为图8。父版1.3.0实际测试存在两套图片顺序不一致，以及商品结构误识别；本次集中修改接口。

- 原始图1—7固定为模特、产品正背、搭配、场景、领口、下摆、面料；文件名与D编号按用户本次指定，正背合图只占一项。
- 取消按镜头挑选、删减和重新编号；所有主样片任务恰好7图，扩展恰好8图且A01始终在最后。
- V01和待审图只用于GPT分析；local_edit保留建议，可执行修正沿用固定接口重生，不引入第9张底图。
- 增加fixed-reference-interface.json，同步双语正文、任务模板与独立七图复测包。原始8图、旧版本和旧测试证据保留。
- 缺图或错放时恢复固定接口，不能让GPT通过临时重排修正。维持无平台数量上限填写、无输出尺寸阻断和已有人工批准。

兼容性：parent_version=1.3.0，普通非资源型草稿。固定7图替代动态附件选择，D02/D03重新绑定为下摆/面料，旧批次附件表不可直接复用。实际图片内容按新批次更新，母版不预填商品答案。本版未实测，不声称解决结构误判。

English: Freezes seven original references in the user-specified order, shared by reasoning and generation, with approved A01 appended only as Image8 for expansion. Removes dynamic selection and renumbering, keeps V01/review candidates analysis-only and limits executable correction to regeneration through the same interface. Bilingual templates and a separate seven-image retest package are synchronized. Parent1.3.0 is preserved; visual recognition remains unverified.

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
