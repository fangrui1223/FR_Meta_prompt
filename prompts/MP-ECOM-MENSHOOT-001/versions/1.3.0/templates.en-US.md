# Batch forms and stage transitions

Applies to MP-ECOM-MENSHOOT-001@1.3.0#en-US; both masters use the same fields. These JSON forms instruct GPT-5.5; they are not RunningHub API requests. Supply one master, the relevant form, actual images and any required previous-stage output. Filenames do not substitute for images.

## Initial planning

Copy batch-template.json. Fill BATCH_ID, REVISION, the actual image-node IMAGE_BACKEND, and ASSETS. OUTPUT_LANGUAGE defaults to zh-CN; keys stay English. Do not fill a reference-count cap, aspect ratio, pixel dimensions or resolution. Set output format in the image node.

Provide available overall/detail product evidence plus identity, styling and scene images to the analysis node. Analysis assets and generation references are different sets: GPT examines all relevant evidence supplied, then chooses per-shot generation inputs. Do not remove analysis evidence merely to reduce generation attachments or require one fixed detail set across products.

ASSETS lists logical roles. PF and PB may share the same filename for a composite uploaded once. Detail IDs can use role=product_detail; GPT identifies the region from the image, not the number. The user need not supply product observations. USER_REQUIREMENTS contains actual task requirements, not prefilled image-analysis answers. Rebuild facts from current images for a changed product, styling or setting.

PREVIOUS_STAGE_OUTPUT is null initially; later supply the complete prior JSON object or its actual file with a filename note. Reattach original images when image context is unavailable; old text alone is insufficient. Only supply genuinely needed missing information; inapplicable null values may remain null.

## Reading PLAN output

product_observations, product_signature and product_fact_changes are direct batch_lock fields. Observations should cover actual product images and carry important basic construction and supported design differences into each relevant prompt. Simple products warrant simple descriptions, not invented construction to populate fields.

source_image_recheck and feature_checks record GPT's work within the existing stage; they are not additional human approvals. If GPT overlooks available evidence, uses wrong paths or generic labels, ask it to correct its output under the same master rather than supplying product conclusions in the batch form. Schema compliance does not prove visual correctness.

## Executing an image task

Execute only readiness=ready tasks with non-null prompts. One image_task contains one candidate ID and candidate_count=1; two candidates require two tasks. Connect images in that task's input_images.index order, copy only its prompt, and generate one image per call. Do not paste the entire JSON into the image prompt.

The default candidate_mode=repeat uses identical prompt, input_images and parameters in the second task. Keep actual node settings unchanged between repeat calls and save both results. Two results are not two distinct shots. planned_variation requires a planned difference in variation_note and cannot change product facts.

next_action must explain candidate count, repetition or variation, actual attachment count/order and analysis images omitted. Rewire changed orders according to the current task. Images received by GPT are not automatically received by the image node. Save the full reasoning output, actual prompt, image order, candidate IDs and actual node settings.

## Validate expansion after primary approval

Use continuation-template.json with MODE=VERIFY. Carry over the batch and original ASSETS, add the actual A01 and supply prior output. Only after human approval set APPROVALS.anchor.decision=approved, with actual batch_id, revision, candidate_id, backend and human_note.

Check visible product structure, identity, fit, styling and scene/light. Attractive atmosphere does not justify approving a structurally wrong product. deliverable=true means the sample also counts toward delivery; add it to accepted_shot_ids only when accepted and deliverable. GPT checks A01 against originals before returning shot02 candidates, still one candidate per task.

## Finish the set after validation

Use continuation-template.json with MODE=BATCH, retain A01 and its approval, and add V01. Populate APPROVALS.validation from validation-approval-template.json; only a human sets approved. validated_anchor_candidate_id identifies the current A01, and the actual validation backend must match IMAGE_BACKEND.

If both samples count, accepted_shot_ids=["01","02"] leaves six shots. A technical sample that will not be delivered uses deliverable=false, is excluded from accepted_shot_ids, and needs a replacement under its shot_id. Expand each shot independently from originals and fixed A01.

Changing product, identity, styling, setting, baseline fit or lighting style requires a higher REVISION and cleared approvals. Planned plausible wearing changes need not restart the batch. A changed image backend requires expansion revalidation. Corrected samples receive new IDs and cannot inherit the old candidate's approval.

## Review and correction

Use review-template.json with original evidence, current plan, required approved images and actual candidates. Add candidate images to ASSETS and map shot_id, candidate_id and filename in CANDIDATES.

Use generated for successful calls, not_generated for ungenerated shots and generation_failed for failed calls. Human rejection is human_decision=rejected and rejected_output in intake records, not a generation failure. Keep pending until decided; AI recommendations cannot overwrite human decisions.

Edits and regeneration receive new IDs, preserve old results and require whole-image rechecks. REVIEW cannot bypass expansion approvals. Count candidates separately from distinct-shot coverage; a few repeats describe only the observed sample, not full-set stability.
