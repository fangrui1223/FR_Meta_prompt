# Fixed seven-image task forms

Applies to MP-ECOM-MENSHOOT-001@1.4.0#en-US. JSON forms instruct GPT; they are not RunningHub API requests. Choose one language master and supply the form and actual images.

## Fixed interface

| Image | Filename | Role |
| --- | --- | --- |
| 1 | 01_M01_模特.jpg | Model identity |
| 2 | 02_PF-PB_产品正背.jpg | Product front/back composite |
| 3 | 03_O01_搭配.png | Styling |
| 4 | 04_S01_场景.jpg | Scene and light |
| 5 | 05_D01_领口.jpg | Collar detail |
| 6 | 06_D02_下摆.jpg | Hem detail |
| 7 | 07_D03_面料.jpg | Fabric detail |

These seven images have identical indices, filenames and roles in reasoning and generation. GPT cannot select, remove or reorder them. Upload Image2 only once. D02 is hem, D03 is fabric; no separate cuff detail belongs to this interface. Fixed slots do not predetermine garment geometry, which GPT must observe from current images.

fixed-reference-interface.json records the same contract, already fully included in the master. No extra interface input is required. Restore this fixed order for missing, misplaced, duplicate or misordered inputs; GPT cannot invent or substitute images.

## PLAN

Copy batch-template.json. ASSETS contains the fixed roles; PF/PB share Image2, so logical entries are not the physical image count. Fill BATCH_ID, REVISION and the actual IMAGE_BACKEND, and connect all seven originals. USER_REQUIREMENTS contains task requirements, not prefilled observation answers.

Execute only ready tasks with non-null prompts. One image_task is one single-image call with candidate_count=1. The default two candidates repeat identical prompt, input_images and parameters. Primary input_images must contain exactly seven entries in this fixed order; never rewire to a GPT-selected alternative.

Save full GPT output, actual prompt, node configuration, candidate IDs and images. Set output format in the image node, without entering image-count maxima or obtaining capacity confirmation first.

## VERIFY after primary approval

Use continuation-template.json with MODE=VERIFY. Retain the seven images and add actual A01 with its real filename and role=approved_anchor. The approved sample is always Image8 for reasoning and generation.

Only a human sets APPROVALS.anchor.decision=approved with the actual batch, revision, candidate_id and backend. Provide complete previous output and actual A01. No expansion before approval. Expansion input_images has exactly eight entries with the first seven unchanged.

## BATCH after validation approval

Use continuation-template.json with MODE=BATCH, retaining the originals, Image8 A01 and approval. Add actual V01 and the completed validation-approval-template.json approval record for GPT inspection. V01 is analysis-only; generation still receives the seven originals plus A01, never a ninth image.

validated_anchor_candidate_id names the current A01 and the actual validation backend matches IMAGE_BACKEND. If shots01 and02 are deliverables, accepted_shot_ids=["01","02"] leaves six independently expanded shots. A technical sample not delivered uses deliverable=false and needs a replacement under its shot_id.

## REVIEW and correction

Use review-template.json with current plans, approvals and actual candidates. Add candidates to GPT analysis material and CANDIDATES, without inserting them into original slots or generation inputs.

local_edit may remain an advisory finding, but this version emits no executable edit task requiring an extra target image. Correction through this interface uses regeneration: seven originals for a primary, or seven plus approved A01 for expansion. Assign new candidate IDs and retain old results. REVIEW cannot bypass approvals.

Distinguish not_generated, generation_failed and human rejected_output. Keep pending until the human decides. Replacing product, identity, styling, scene, baseline fit or lighting requires a higher REVISION and invalidated approvals. A backend change requires expansion revalidation.

PREVIOUS_STAGE_OUTPUT is null initially and uses actual prior output later; it never replaces original images. Fixed mappings do not establish correct visual observations.
