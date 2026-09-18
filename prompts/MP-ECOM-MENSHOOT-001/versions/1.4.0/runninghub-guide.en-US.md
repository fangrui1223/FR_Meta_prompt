# RunningHub fixed seven-image operation

References: MP-ECOM-MENSHOOT-001@1.4.0#zh-CN / MP-ECOM-MENSHOOT-001@1.4.0#en-US. Draft; visual effects remain untested.

## One original-reference order

| Image | Filename | Role |
| --- | --- | --- |
| 1 | 01_M01_模特.jpg | Model identity |
| 2 | 02_PF-PB_产品正背.jpg | Product front/back composite |
| 3 | 03_O01_搭配.png | Styling |
| 4 | 04_S01_场景.jpg | Scene and light |
| 5 | 05_D01_领口.jpg | Collar detail |
| 6 | 06_D02_下摆.jpg | Hem detail |
| 7 | 07_D03_面料.jpg | Fabric detail |

Reasoning and generation share this order. GPT must not select a new set or move details ahead of styling and scene. Primary generation uses exactly these seven. Expansion only appends human-approved A01 as Image8; the first seven stay wired. Validation and review candidates go only to GPT analysis, never generation inputs.

## Test directly

1. Supply one master language, the PLAN form and the seven actual images to GPT in this order.
2. GPT analyzes current images and plans the set. Primary image_tasks each require seven fixed references and candidate_count=1; two candidates repeat the same prompt by default.
3. Paste the task prompt into the image node, connect the seven fixed references and generate one image. Retain prompt, order and node settings for the second call, saving a separate candidate.
4. If GPT renumbers or reorders references, have it correct output under the same master. Do not rewire to accommodate a noncompliant output.
5. After human primary approval, use VERIFY and append A01 in Image8. Only after validation approval, use BATCH for remaining shots, always with seven originals plus A01.
6. Use REVIEW for assisted inspection. Actual correction in this version uses regeneration through the same interface; local_edit is advisory without adding a base image or ninth generation reference.

Correct missing or misassigned source inputs first. A complete interface does not prove correct structure recognition. Do not approve a product-defective image as the expansion basis. Fixed ordering alone is not a claimed visual fix.

## Parameters and records

Record the actual IMAGE_BACKEND. Image-count limits, aspect ratio, pixel dimensions and resolution are not mandatory inputs or preconditions. Configure output format in the image node. Seven is the selected workflow interface, not platform capacity. Report a real capacity rejection and stop the affected call; GPT cannot remove fixed images.

Eight final accepted shots and seven original references are different counts. Default two candidates per shot; save actual prompts, mappings, settings and candidate IDs without treating candidate count as shot coverage.

The master, templates and retest package share fixed-reference-interface.json's mapping. Existing primary and validation approvals remain, with no new gate. Historical evidence is not this version's output. Universal rules do not prefill current product geometry.
