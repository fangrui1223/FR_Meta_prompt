# 1.3.0 retest protocol

Reference: MP-ECOM-MENSHOOT-001@1.3.0#en-US. Status: not executed. This records draft reliability under the existing PLAN → primary approval → VERIFY → validation approval → BATCH / REVIEW workflow; no additional human approval gate is introduced.

## Test GPT observation and carry-through first

1. Start with this master, a PLAN form with empty approvals and actual references. GPT derives product, person and scene observations itself. Do not provide the diagnostic report or prefilled image-analysis answers.
2. Repeat identical inputs in 2–3 independent contexts, saving each complete JSON and actual reasoning attachment order. Compare coverage of important overall/local information and accuracy of sourced facts. Record omissions, misdescriptions and unsupported inferences; prose need not be identical.
3. Check fixed paths, consecutive actual-upload indices, per-shot feature lists, source_image_recheck and feature_checks. Inspect original images rather than accepting complete fields as proof. prompt_excerpt must be an exact prompt excerpt, and selecting generation references must not silently erase established needed facts.
4. Default primary output has two separate candidate tasks, each with candidate_count=1. repeat tasks must share prompt, input_images and parameters exactly; planned_variation must explain permitted changes without changing product facts. next_action must support unambiguous wiring.

Record clear GPT observation failures before asking it to repair them under the same master. Do not hide a master failure by inserting product answers into the batch form. These repetitions test this draft; they do not add mandatory repeated reasoning to every production batch.

## Then test repeated image generation

Select an output whose facts and mappings were checked against originals. Connect its actual input_images and save the complete prompt used. Execute its two repeat candidates with the same actual backend, node configuration and reference order. Record exposed settings without inventing seeds or configuration.

Inspect each image against originals for intended visible product structure, identity, proposed fit, styling, wearing state and scene/light. Legitimately out-of-frame regions are not failures; required unreadable regions are uncertain. Retain failures. Two candidates cover one shot_id, not 2/8 shots.

Only proceed to expansion after primary approval, using existing gates. Two successful repetitions describe that input sample, not a population success rate or stability across products.

## Generality and attribution

Later test a structurally different product and a simple product, each in a fresh batch with its own images, using the same master. Check for inherited product vocabulary, invented special structure and old scene/styling contamination. Do not put their answers into the master.

Separate meta-prompt rules, GPT observation/output, image-model results and actual attachment wiring. When multiple inputs change, do not attribute the outcome to one alone. The prepared retest package has not called a model, and no cross-product or full-set stability conclusion exists.
