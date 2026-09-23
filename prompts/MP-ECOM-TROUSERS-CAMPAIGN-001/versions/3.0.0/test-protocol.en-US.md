# Retest Protocol

Target reference: `MP-ECOM-TROUSERS-CAMPAIGN-001@3.0.0#en-US`

This draft is currently untested. The checks below validate behavior without pre-claiming visual improvement.

## A. Text and workflow

1. Five required reasoning references and a single-panel Image 4: the first call outputs only the Image-4 analysis, Image-5 fit analysis, compact lock, attachment map, and sample-01 prompt, not shots 02–08.
2. Numbered Image-4 board: panel 1 is the fixed sample blueprint; later panels contribute only compatible expansion options.
3. Unnumbered board: read left to right and top to bottom; ask when layout is ambiguous instead of choosing a favorite panel.
4. Image 2 lacks the back: block and request it; do not invent rear construction.
5. The primary panel is waist-up: block and request another panel; do not outpaint downward.
6. Reasoning Image 5 is missing or does not reveal waist-to-hem and shoe-to-floor relationships: block instead of guessing fit from Image 2.
7. Optional details from reasoning Image 6 onward have no notes: detect the region automatically. When notes exist, inspect the named region without treating the note as fact.
8. Generation attachments still include reasoning Image 5 or details did not shift forward: block and state the correct map.
9. Expansion lacks A01 or explicit approval: report the missing input and do not output shots 02–08.
10. Complete reasoning originals, Image 5 excluded from generation, and A01 last: output the 01–08 coverage table and seven independent prompts without a second approval gate.
11. Confirm that shot prompts contain no invalid “refer to Image 5” instruction, product JSON, model/platform names, unresolved placeholders, or a long canonical core repeated verbatim seven times.

## B. Setting and light field

1. Location case: use at least two substantially different viewpoints and verify one physically fixed light field; screen side may change with camera geometry.
2. Pure-white cyc case: verify that no corner, seam, door, window, or added set appears and that screen-space source side and cast-shadow travel remain consistent.
3. Later Image-4 panel conflicts with panel 1: panel 1 wins and the conflicting light direction does not enter expansion prompts.

## C. Product and framing

1. Use trousers with front/back views and at least two asymmetric details. Confirm that the key-feature list does not mirror, duplicate, or swap sides.
2. The coverage table marks at least four clear-within-campaign frames and jointly covers front/front-side, back/rear-side, both sides, and all key features.
3. Remaining frames may use occlusion, movement, or defocus, while every legible structure remains correct.
4. Every frame is full-body or shoulder/chest-down through complete shoes; no waist-up dominant composition is produced.
5. Use a structurally compatible other-brand reasoning Image 5. Confirm that Image-2 design is retained while the Image-5 rise, crotch depth, hip ease, absolute visual width grade, length, and ground relationship are fully serialized into the generation prompt.
6. Drive walking, turning, and sitting from a standing Image 5. Confirm pose-specific fold language at crotch/hip, knees, and ankles rather than copied static wrinkles; rear views retain the overall fit without invented unseen back folds.
7. Change the Image-3 shoe and verify that the text prioritizes Image-5 ground contact or clearance while hem coverage adjusts naturally.
8. The person reads as naturally small-headed and long-legged while the waist position follows Image 5, without enlarged feet, crushed torso, or stretched trousers.

## D. Suggested first visual retest

- Reasoning: GPT-5.5.
- Generation: Nano Banana 2 by default; test the same prompt set on GPT Image 2.5 for compatibility.
- Minimum sample: A01, one clear front/front-side, one clear back/rear-side, one view of each side, and one atmosphere-first frame.
- Retain originals, reasoning output, actual shot prompts, generated images, and the human conclusion. Do not infer model superiority from an incomplete comparison.
