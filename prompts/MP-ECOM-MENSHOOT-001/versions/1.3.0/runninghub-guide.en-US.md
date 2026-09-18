# RunningHub guide

Workflow: MP-ECOM-MENSHOOT-001@1.3.0#zh-CN / MP-ECOM-MENSHOOT-001@1.3.0#en-US. Status: draft; this version's model output is untested.

## Free-canvas operation

1. Give the GPT-5.5 text node one complete language master and batch-template.json. Connect this batch's identity, overall product and available detail images, styling and scene.
2. GPT observes current images and plans the set, returning generation tasks only for shot 01. next_action explains whether the default two candidates repeat a prompt or implement planned variations. One image_task means one candidate image.
3. Select the actual backend named in the batch form at the image node. For the first ready task, connect images in input_images order, copy its prompt and use single-image output. Set aspect ratio and quality in the node without reporting limits to GPT.
4. Execute the second task. Default repeat tasks use the same prompt and references; retain node settings, run independently and save a separate result. Do not concatenate the prompts.
5. Save candidate IDs and images. After human acceptance of product, person, fit and light, record primary approval and use continuation-template.json with VERIFY to test shot 02 expansion.
6. After human validation approval, MODE=BATCH schedules remaining shots. Use REVIEW for assisted inspection and justified corrections.

Correct or regenerate a product-defective candidate before advancing; atmosphere alone cannot bypass approval. Retain old results and assign new candidate IDs.

## Analysis images and generation images

Analysis first receives relevant product evidence available for this batch. Generation receives only the current task's necessary references, with the fixed approved sample added for expansion. A front/back composite is one physical image. GPT must state the actual count, numbered purposes and analysis images omitted.

Original images remain authoritative. Omitting a detail attachment from generation cannot erase supported product facts needed by the shot. Retain direct detail evidence when necessary. Missing images are listed as missing without invented upload slots.

An image received by GPT is not automatically received by the image node. Do not reuse a previous task's attachment order or treat a local filename as a remote image URL. Automation may execute image_tasks individually, producing one image each; no directly importable platform workflow is supplied.

## Checking output

GPT must observe each image, cross-check views, establish facts, draft the prompt and return to the original images. Describe simple products simply. Supported category labels are allowed but cannot replace important visible geometry or justify invented special design.

batch_lock.product_observations, batch_lock.product_signature and batch_lock.product_fact_changes have fixed paths. Each task includes source_image_recheck and feature_checks; quoted prompt excerpts must actually exist in that task. These records can be mistaken and do not replace visual comparison of originals and results.

Reference-count limits, aspect ratio, pixel dimensions and resolution are neither required inputs nor readiness gates. Handle actual attachment-count errors when they occur. IMAGE_BACKEND remains the actual model name, and backend changes retain expansion revalidation requirements.

## Counts, records and scope

Eight means accepted independent shots, not calls. If shots 01 and 02 count, six remain. Two candidates per shot imply approximately 16 single-image calls before retries. Save full GPT output, actual prompt, attachment order, node settings and candidate files. Do not mistake two repetitions of one prompt for a comparison of two different prompts.

Inspect product accuracy first, then identity, fit, wearing state and scene continuity, then composition and mood. Recheck the entire result after a local edit; regenerate widespread defects. Prompt rules do not guarantee correct results.

This version's evidence contains parent-version retests and earlier historical material, not 1.3.0 results. See test-protocol.en-US.md for retesting; it adds no production approval gate. This is an ordinary non-resource family without action or fit-card bindings.
