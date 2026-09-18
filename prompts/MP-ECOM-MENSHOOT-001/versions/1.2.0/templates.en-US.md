# Batch forms and stage transitions

Applies to MP-ECOM-MENSHOOT-001@1.2.0#en-US and its Chinese equivalent.

The JSON templates are task forms for GPT-5.5, not RunningHub API payloads. Fill empty strings, nulls and unknown values from actual inputs. A filename does not mean an image was uploaded. Provide the meta-prompt, form, required actual images and preceding output at each stage.

## Plan

Copy batch-template.json. Use a unique BATCH_ID such as SHOOT-20260918-001 and REVISION=1. Enter only the exact image model/node name. Do not fill a reference-image maximum, aspect ratio, pixel dimensions or resolution. Set output format and resolution tiers directly in the platform node; these are not prerequisites for GPT to continue. Provide identity, product, styling and setting as the main roles; attach detail images only as needed for the current shot. Identity headshots do not establish every physical attribute of the person.

ASSETS has one entry per logical role. PF and PB share a filename for a combined front/back image; otherwise use separate filenames. Add D01, D02, etc. using product_detail so GPT identifies each region from the actual image. If already known, roles such as product_collar, product_placket, product_cuff, product_hem and product_fabric are also supported; users need not prewrite structural descriptions. High-resolution detail images are recommended for complex products or close-ups, but not every shoot requires macro images. Do not mix different product colorways. Styling may be one clear composite image.

OUTPUT_LANGUAGE controls narrative values and image prompts; its default is Chinese even with the English master. Set it to en-US if English output is wanted. JSON keys remain English. Choose one master, not both; neither language is claimed to produce superior images.

PREVIOUS_STAGE_OUTPUT is null initially. Later provide the complete preceding JSON object, or attach its actual file and identify it. Reattach original images when context is unavailable; an old text summary does not replace visual evidence.

## Approve the primary sample and verify expansion

Copy continuation-template.json with MODE=VERIFY. Carry over batch fields and all original ASSETS, add A01 with its actual filename, and attach that image.

Only after human approval set APPROVALS.anchor.decision=approved. Fill the exact candidate_id, batch_id, revision, backend actually used, and human_note; keep pending before approval. deliverable=true means the sample counts toward delivery. accepted_shot_ids may be ["01"] only after acceptance as a deliverable. Candidate counts are not accepted-image counts.

GPT should derive product_signature from the current images and carry critical structures through shot_plan.must_preserve_feature_ids into relevant prompts. If only generic category labels survive, have GPT correct its output under the same master rather than prewriting product conclusions in the batch form.

Check visible product construction, identity, satisfactory worn fit, correct bottoms/footwear/accessories, and setting/light. Liking the atmosphere while finding an incorrect collar is not sufficient to approve an expansion anchor.

## Approve validation and complete the set

Use the continuation form with MODE=BATCH. Retain A01 and its approval; add V01. Fill APPROVALS.validation with the object from validation-approval-template.json. Set decision=approved only after human approval. validated_anchor_candidate_id must identify the current A01 candidate. Record the backend actually used for validation; it must match the current image backend.

When both count as deliverables, accepted_shot_ids=["01","02"] and only six remaining shots are requested. If a sample is technical validation only, use deliverable=false, omit it from accepted_shot_ids, and request a replacement for its shot_id.

Increase REVISION and clear approvals after changing product, person, styling, setting, baseline fit or lighting style. Planned sleeve rolling, tucking and closure changes do not automatically create a new batch.

## Review and correction

Copy review-template.json. Restore original assets, approved images, current plan and approvals. Add candidates to ASSETS under unique logical IDs and list their actual files and candidate IDs in CANDIDATES. Use generation_status=generated for successful calls, not_generated for unattempted shots, and generation_failed for failed calls. A human rejection can use human_decision=rejected and is logged as rejected_output at intake; it is not a failed generation.

Keep human_decision=pending until a person decides. AI checks cannot overwrite human conclusions. Update accepted_shot_ids only from actual acceptance. Retries and edits receive new candidate IDs and do not overwrite old images.

## Send to the image node

Use only readiness=ready tasks. Upload that task's input_images in index order, copy only its prompt, and set parameters in the actual node controls. Execute once per candidate_id, one output per call; candidate_count=2 means two independent candidates for the same shot. Save returned images against candidate IDs. Do not paste the whole planning JSON into an image prompt, or assume attachments sent only to GPT have reached the image backend.
