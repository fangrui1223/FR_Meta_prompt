# 固定七图任务表

适用：MP-ECOM-MENSHOOT-001@1.4.0#zh-CN。JSON是GPT任务表，不是RunningHub API请求。中英文母版选一份，与任务表和实际图片一起提供。

## 固定接口

| 图号 | 文件名 | 用途 |
| --- | --- | --- |
| 1 | 01_M01_模特.jpg | 模特身份 |
| 2 | 02_PF-PB_产品正背.jpg | 产品正背合图 |
| 3 | 03_O01_搭配.png | 搭配 |
| 4 | 04_S01_场景.jpg | 场景光影 |
| 5 | 05_D01_领口.jpg | 领口细节 |
| 6 | 06_D02_下摆.jpg | 下摆细节 |
| 7 | 07_D03_面料.jpg | 面料细节 |

上述七张同时用于GPT分析和生图，编号、文件名、角色完全一致，GPT不能选择、删减或重排。图2只上传一次。D02固定为下摆，D03固定为面料；不含独立袖口附件。槽位固定不等于商品形状固定，具体结构由GPT读当前图片判断。

fixed-reference-interface.json保存相同接口，母版已经包含完整规则，无需另给GPT一份接口文件。缺图、错放、重复或顺序不符时，恢复这套固定顺序；GPT不能自行补齐或用其他图顶替。

## PLAN

复制batch-template.json。ASSETS已预填固定七图的逻辑角色；PF/PB共用图2，逻辑条目数不是物理图数。填写BATCH_ID、REVISION和实际IMAGE_BACKEND，原始七图全部连接。USER_REQUIREMENTS只填任务要求，不代写识图答案。

只执行ready且prompt非空的任务。一个image_task就是一次单图调用，candidate_count=1。默认两个候选为同词重复，两个任务的prompt、input_images、parameters相同。主样片input_images必须恰好7项，顺序必须与本表一致；不再跟随GPT临时改变接线。

保存完整GPT输出、实际使用prompt、节点配置、候选ID和生成图。画幅、像素尺寸与分辨率在图片节点自行设置；不填写参考上限，也不要求平台先确认容量。

## 批准主样片后 VERIFY

使用continuation-template.json，MODE=VERIFY。保留七图，新增真实A01，在ASSETS中记录其实际filename和role=approved_anchor；GPT与生图的主样片槽位固定为图8。

人工确认后才将APPROVALS.anchor.decision设为approved，填实际批次、修订、candidate_id、backend等。提供前阶段完整JSON和实际A01。没有批准不能扩展。所有扩展input_images恰好8项，前七项保持不变。

## 批准验证图后 BATCH

继续用continuation-template.json，MODE=BATCH。保留七图、图8 A01与批准，给GPT追加实际V01及validation-approval-template.json中的真实批准记录。V01用于GPT检查，不连入生图参考。生图仍为固定七图加A01，不能出现第9张。

validated_anchor_candidate_id指向当前A01，验证backend须与本次IMAGE_BACKEND相同。01、02均交付时accepted_shot_ids=["01","02"]，剩余6个镜头独立扩展。技术样片不交付时deliverable=false，为该shot_id安排替补。

## REVIEW和修正

使用review-template.json，补当前计划、批准和实际候选。待审候选加入GPT分析资料与CANDIDATES，不插入原始七图，不传入生图固定槽位。

本版可返回local_edit的诊断建议，但不生成需要额外底图的可执行edit任务。通过本接口修正采用重生：主样片7图，扩展7图加批准A01；均使用新候选ID，保留旧结果。REVIEW不绕过已有批准。

未生成not_generated、调用失败generation_failed、人工拒绝rejected_output分开记录。人工未决定保持pending，AI不能替代批准。商品、人物、搭配、场景源或基准版型/光影改变时提高REVISION，旧批准失效。换后端重新验证扩展。

PREVIOUS_STAGE_OUTPUT首次为null，后续使用实际前阶段输出；它不能代替原图。仍须观察并核对实际图片，固定映射不保证GPT识图正确。
