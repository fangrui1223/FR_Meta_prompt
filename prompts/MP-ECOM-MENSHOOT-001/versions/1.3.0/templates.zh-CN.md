# 批次填写与阶段切换

适用于 MP-ECOM-MENSHOOT-001@1.3.0#zh-CN；英文母版使用相同字段。这些 JSON 是给 GPT-5.5 的任务表，不是 RunningHub API 请求。每次提供一份母版、相应任务表、实际附件和所需前阶段输出；文件名不能代替图片。

## 首次计划

复制 batch-template.json。填写 BATCH_ID、REVISION、实际生图节点的 IMAGE_BACKEND 和 ASSETS。OUTPUT_LANGUAGE 默认 zh-CN，固定键名保持英文。数量上限、画幅、像素尺寸和分辨率不填写，后几项在图片节点自行设置。

给分析节点提供本批已有的相关商品整体图和细节图，以及人物、搭配、场景。分析池与生图参考包分开：GPT 先看全部已提供的相关证据，再按镜头选择生图附件，不为精简生图附件而删掉分析资料；也不要求每批补齐固定套数的细节图。

ASSETS 一行一个逻辑角色。正背合图的 PF、PB 使用相同 filename，实际只上传一次。细节用 D01、D02 等，role 可统一为 product_detail；GPT 根据图片识别部位，不按编号猜。用户无需填写商品结构答案；USER_REQUIREMENTS 只填真实任务要求，不预设本批识图结论。新商品、新搭配或新场景必须从新图重建事实。

PREVIOUS_STAGE_OUTPUT 首次为 null；后续提供前阶段完整 JSON 对象，或实际文件并注明文件名。没有图像上下文时重传原图，不能只传旧文字总结。缺失项仅在确有需要时补充；不适用的 null 不用强行填满。

## 读取 PLAN 输出

batch_lock 下直接有 product_observations、product_signature、product_fact_changes。观察应覆盖实际商品图，并把重要基础结构及有依据的设计差异传入对应 prompt。简单商品可以得到简单描述，不应为了结构字段虚构设计。

source_image_recheck 和 feature_checks 是 GPT 在现有阶段内的工作记录，不是新增人工审批。若 GPT 漏看已有资料、改错路径或只写泛泛品类，要求其按同一母版修正输出，不在批次表里代写商品结论。字段合规并不证明观察正确。

## 执行单张生图

只执行 readiness=ready 且 prompt 非空的任务。每个 image_task 只含一个 candidate_id，candidate_count=1；默认两个候选就是两个任务。按本任务 input_images.index 连接图片，只把该任务 prompt 复制到生图框，每次输出单图。不要把整个 JSON 当生图提示词。

默认 candidate_mode=repeat：第二个任务与首个任务的 prompt、input_images、parameters 完全相同。重复生成时平台节点配置也保持不变，并分别保存结果；不要把两次输出误记成两个不同镜头。planned_variation 必须有计划依据和 variation_note，不能改变商品事实。

next_action 应明确候选数、重复或变化、实际图片数、顺序和省略的分析附件。若顺序变了，按新任务重新接线；GPT 收到图片不代表生图节点也收到。保存完整 GPT 输出、实际使用提示词、图片顺序、候选 ID 和实际节点配置。

## 主样片确认后验证扩展

复制 continuation-template.json，MODE=VERIFY。继承批次、原始 ASSETS，新增实际 A01，并提供前阶段输出。只有人工确认后才把 APPROVALS.anchor.decision 改为 approved，填实际 batch_id、revision、candidate_id、backend 和 human_note。

确认可见商品结构、人物、上身廓形、搭配和场景光影。氛围满意但商品结构错误时，不批准为扩展基础。deliverable=true 表示也交付该图；只有验收且计入交付时才加入 accepted_shot_ids。GPT 验证 A01 与原图后给出镜头02候选；其任务仍是一候选一调用。

## 验证后生成剩余镜头

继续使用 continuation-template.json，MODE=BATCH，保留 A01 与批准，新增 V01。把 validation-approval-template.json 填入 APPROVALS.validation；人工确认才 approved。validated_anchor_candidate_id 指向当前 A01，backend 记录验证图实际后端并与本次 IMAGE_BACKEND 一致。

两张都交付时 accepted_shot_ids=["01","02"]，剩余6个镜头。样片仅作验证时设 deliverable=false，不加入交付清单，为该 shot_id 安排替补。各镜头从原始资料和固定 A01 独立扩展，不接力继承上一张成片的误差。

更换商品、人物、搭配、场景或基准版型/光影风格，提升 REVISION 并清空旧批准。计划内合理穿法变化不必自动重开批次；换生图后端需重新验证扩展。改过的样片使用新候选 ID，不能继承旧候选批准。

## 验收和修正

使用 review-template.json。提供原始证据、当前计划、所需已批准图和候选实图。候选加入 ASSETS，并在 CANDIDATES 写对应 shot_id、candidate_id、filename。

实际生成成功记 generated；未生成记 not_generated；调用失败记 generation_failed。人工拒绝记 human_decision=rejected，投递记录为 rejected_output，不能伪装成生成失败。尚未决定保持 pending。AI 结论不覆盖人工决定。

修正或重生使用新 ID，保留原结果，复查整图。REVIEW 不绕过扩展批准。候选数与镜头覆盖率分开记录；少量重复只能说明本轮观察，不能推算整组稳定率。
