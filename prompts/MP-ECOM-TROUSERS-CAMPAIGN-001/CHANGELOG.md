# Changelog — MP-ECOM-TROUSERS-CAMPAIGN-001

## 4.0.0 — 2026-09-23 — draft

从`2.0.0`建立“图5直传＋动态版型强化”后继草稿；不修改并列的文字转译分支`3.0.0`。

- 一次GPT-5.5提示词输出与Nano Banana 2样板／扩展结果显示：01在完整图1—5与显式图5引用下仍出现大腿贴身、腿形透出、裤管体积不足；02—04继续继承较合体直筒，且部分逐镜头词丢失相关图号。该证据用于定义问题，不作为4.0.0成功证明。
- 图5解析新增原始版型类别、身体接触、衣身脱离起点、腿形可见、两裤管负空间、各段宽度递进和张力褶／重力褶判断。
- 仅当图5已有宽松、阔腿或明显松量证据时，允许适度减少大腿贴合与腿形透出、增强既有裤管体积和重力垂坠；修身、小脚、锥形或贴身图5明确禁用强化。
- “人物显瘦”改为身体—衣身空间结果，禁止主动收窄人物胯部、大腿或骨架，也禁止改变图5版型类别和轮廓方向。
- 样板与02—08在商品、版型、场景、人物、搭配或A01贡献的对应正文处就地引用实际参考；图2、图5和图4第一张通常为核心，镜头未呈现的非核心参考不机械点名。
- 允许提示词适度加长，但新增内容只服务版型几何、身体—衣身空间、动作褶皱与参考绑定。
- Nano Banana 2为主要视觉验收端；通过后再对GPT Image 2.5做兼容性抽测。

兼容性：`parent_version=2.0.0`；固定附件顺序与图5直传方式不变，输出中的图5摘要字段和逐镜头引用要求增强。状态为draft，初始证据为untested；尚未完成4.0.0真实复测，不发布、不推荐。

English: Successor to the direct-Image-5 branch. Adds relational fit analysis, evidence-gated emphasis for already-relaxed fits, body-to-garment slimness without anatomy narrowing, and contextual reference binding. Nano Banana 2 is the primary acceptance target; the new wording remains untested.

## 3.0.0 — 2026-09-23 — draft

从`1.0.0`建立“图5仅推理、版型文字转译”并列分支，不以`2.0.0`为父版。

- 图5升级为必填的单视角上身版型参考；图6起为可选商品细节图。
- 推理端读取完整图1—5及细节图；生图端手动排除图5，细节图自动前移，扩展阶段A01仍为最后一张。
- 建立推理附件与生图附件两套序号映射；逐镜头词必须完整写出版型结论，不得写“参考图5”等无效指代。
- 图2／细节图掌管商品设计，图5掌管腰位、裆深、臀松量、裤管阔窄、外轮廓、垂坠、裤长与离地关系；其他品牌设计和人物／场景信息不得泄漏。
- 站立版型基准必须适配图4动作、承重、遮挡及裆胯／膝／脚踝自然褶皱；不复制静态纹理，不虚构未展示的精确后侧褶皱。
- 显式输出紧凑的图5版型解析摘要；图5持续高于A01的版型偏差，图3搭配仍保持自然遮挡。

兼容性：`parent_version=1.0.0`；与`2.0.0`为同一问题的并列试验分支。状态为draft，初始证据为untested；尚未证明文字转译比图5直传更优。

English: Sibling draft that analyzes mandatory Image 5 only in the reasoning stage, excludes it from generation attachments, shifts details forward, and serializes resolved fit into every shot prompt. Untested.

## 2.0.0 — 2026-09-23 — draft

从`1.0.0`建立“图5同时直传生图端”并列分支。

- 图5升级为必填的单视角上身版型参考；图6起为可选商品细节图。
- 图2／细节图掌管商品设计，图5掌管腰位、裆深、臀松量、裤管阔窄、外轮廓、垂坠、裤长与离地关系；另一品牌设计和人物／场景信息不得转移。
- 对齐可比全身尺度后尽量复现绝对视觉宽度等级与两腿间负空间，不照抄像素宽度，也不通过缩小人物实现。
- 站立版型基准必须适配图4动作、承重、遮挡及裆胯／膝／脚踝自然褶皱；不复制静态纹理，不虚构未展示的精确后侧褶皱。
- 优先保持图5离地／接地关系，最终鞋款只自然改变鞋面覆盖；不从照片臆造厘米。
- 显式输出紧凑的图5版型解析摘要；图5持续高于A01的版型偏差，图3搭配仍保持自然遮挡。

兼容性：`parent_version=1.0.0`；固定主参考从4张增为5张，旧调用需补充图5并把细节图顺延。状态为draft，初始证据为untested。

English: Sibling draft that directly passes mandatory Image 5 to both reasoning and generation, with strict fit-only domain isolation. Untested.

## 1.0.0 — 2026-09-22 — draft

建立独立的通用裤装品牌 Campaign 家族，不修改现有固定九机位裤装或男装成组拍摄家族。

- 固定图1人物、图2裤子正背组合、图3搭配方向、图4背景／光影／摄影语言组合；图5起支持自动识别的可选裤子细节图，用户部位说明只作为对应位置的检查重点。
- 图4组合中的第一张是样板01的强镜头蓝本和场景／光场最高真值；其余图片仅提供不冲突的扩展镜头候选语汇，不做一一复刻。
- 默认8张：第一阶段输出可见的图4解析与一个样板提示词；明确人工确认后，第二阶段用完整原图加末尾A01，一次输出02—08。
- A01只锁定用户认可的人物表现、时装化比例、裤子可见上身版型、穿着状态与成片质感；场景与光场继续以图4第一张为准，隐藏商品事实继续以图2和细节图为准。
- 整组至少4张“情绪内清晰”镜头，合计覆盖正面／前侧、背面／后侧、左右侧与自动识别的关键设计；其余镜头可采用遮挡、动态、失焦或非常规构图。
- 人物采用自然小头、腰线合理偏高、腿部修长的定性时装比例，允许低机位透视；禁止人体或裤型纵向拉伸、脚部夸张和异常躯干压缩。
- 实景锁定同一物理光场；纯白无影墙例外采用画面坐标锁定来光侧与投影方向，并禁止虚构角落、转角、墙缝或布景。
- 取消重型产品JSON和逐镜头完整核心逐字重复；每次重传完整母版与参考图，用轻量批次锁、可见覆盖表和镜头相关的中等长度自包含提示词维持一致性。
- 创建中文内容母版、英文语义等价版、首次／续接指令、操作指南、参考接口、复测协议与校验记录。

兼容性：独立首版，`parent_version=null`。状态为draft，初始证据为untested；规则设计不等于已证明Nano Banana 2或GPT Image 2.5的视觉效果。

English: Initial independent bilingual draft for a gender-adaptive trouser brand campaign. Uses a primary Image-4 panel as the approved-sample blueprint, expands to seven independent posters after one human approval, applies set-level product coverage, keeps physical or screen-space lighting according to scene type, and avoids heavyweight archival repetition. Untested and not released or recommended.
