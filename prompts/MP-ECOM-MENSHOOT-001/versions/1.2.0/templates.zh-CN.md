# 批次填写与阶段切换

适用于 MP-ECOM-MENSHOOT-001@1.2.0#zh-CN；英文母版采用相同字段。

这些 JSON 是给 GPT-5.5 的任务表，不是 RunningHub API 请求。空字符串、null、unknown 都需要按实际情况填写；不要把文件名当成已经上传的图片。每次同时提供元提示词、任务表、需要的实际图片和前阶段输出。

## 首次计划

复制 batch-template.json。BATCH_ID 使用能区分商品和拍摄任务的名字，例如 SHOOT-20260918-001；REVISION 从 1 开始。只填写实际生图节点的模型名称。参考图数量上限、画幅、像素尺寸和分辨率均不填写；画幅和清晰度档位由你在平台节点自行设置，不作为 GPT 继续流程的前提。主参考按人物、产品、搭配和场景提供，细节图按当前镜头需要选择，不必全部附上。MODEL 身份图不等于产品模特的全部体态依据。

ASSETS 一行一个逻辑角色。正背同一合图时 PF、PB 的 filename 相同；拆成两张时分别填写。添加细节时使用 D01、D02 等，role 可统一写 product_detail，由 GPT 根据实际图片识别部位；若部位已明确，也可写 product_collar / product_placket / product_cuff / product_hem / product_fabric，不需要用户预填结构描述。无需所有批次都有微距图，但商品结构复杂或准备特写时应补拍高清细节。不要把同一款不同颜色的图混用。搭配图可以是一张清楚的组合图。

OUTPUT_LANGUAGE 控制 GPT 的描述和生图提示词语言，默认中文；固定 JSON 键名保持英文。中英文母版是等价替代品，每次选其一，不必一起粘贴。此处的默认中文输出不代表中文效果优于英文。

PREVIOUS_STAGE_OUTPUT 首次为 null；后续填前阶段完整 JSON 对象，或提供实际文件并注明文件名。没有会话记忆时必须重新传原始图片，不能只传旧文字总结。

## 主样片确认后，验证扩展

复制 continuation-template.json，保留 MODE=VERIFY。继承批次和全部原始 ASSETS，新增 A01 并填写它的实际 filename；同时传入实际图片。

人工确认后才将 APPROVALS.anchor.decision 改为 approved，填写准确的 candidate_id、batch_id、revision、候选实际使用的 backend 和 human_note。批准前保持 pending。deliverable=true 表示该图也计入最终成片。accepted_shot_ids 此时可为 ["01"]，但只在其已经人工验收且计入成片时填写。不要将候选数量写成成片数量。

GPT 应先从本批图片建立 product_signature，并在 shot_plan.must_preserve_feature_ids 和相应 prompt 中保留关键结构。检查提示词是否只写了泛泛的品类名称；若遗漏结构，按同一母版让 GPT 修正该输出，不在批次表中代写商品结论。

主样片验收至少确认：看得见的商品结构符合原图、身份正确、上身廓形满意、下装鞋配饰正确、场景与光影满意。若只是“氛围喜欢但领子不对”，不应批准为扩图基础。

## 验证图确认后，生成剩余镜头

继续使用 continuation-template.json，改 MODE=BATCH。保留 A01 及其批准，新增 V01。将 validation-approval-template.json 的对象填入 APPROVALS.validation；人工批准后 decision 才改为 approved。validated_anchor_candidate_id 必须指向当前 A01 的候选 ID，backend 必须填写验证图实际后端并与本次生图后端一致。

两张均作为成片时 accepted_shot_ids=["01","02"]，GPT 只为剩余 6 个镜头输出任务。某张样片仅作为技术验证而不交付时设 deliverable=false，不放入 accepted_shot_ids，要求该 shot_id 生成替补。

换产品、模特、搭配、场景或基准版型/光影风格时提高 REVISION，并清空旧批准。仅做已计划的卷袖/塞衣角/开合变化，不必自动新建批次。

## 候选验收和修正

复制 review-template.json，填回原始素材、已确认图片、当前计划和批准。把待检查候选添加到 ASSETS（使用独立逻辑 ID），并在 CANDIDATES 中记录实际文件与候选 ID。实际生成成功的 generation_status 写 generated；未生成写 not_generated；调用失败写 generation_failed。人工拒绝可写 human_decision=rejected，并在投递记录中记 rejected_output，不伪装成生成失败。

未作人工决定时 human_decision=pending。AI 检查不能覆盖你的结论。确认结果后按实际更新 accepted_shot_ids；重试或局部修正使用新的 candidate_id，不覆盖旧图。

## 实际发往生图节点

只使用 readiness=ready 的任务。把该任务 input_images 按 index 顺序上传给图片节点，只复制对应 prompt 到提示词框，parameters 按实际节点控件填写。每个 candidate_id 单独执行一次，输出单图；candidate_count=2 表示同镜头的两次候选调用。把候选 ID 与返回图片关联保存。不可把整个计划 JSON 塞进生图 prompt，也不可把只传给 GPT 的附件当作图片节点已收到。
