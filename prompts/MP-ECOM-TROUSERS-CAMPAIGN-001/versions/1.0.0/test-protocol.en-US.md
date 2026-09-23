# Retest Protocol

Target reference: `MP-ECOM-TROUSERS-CAMPAIGN-001@1.0.0#en-US`

This draft is currently untested. The checks below validate behavior without pre-claiming visual improvement.

## A. Text and workflow

1. Four default references and a single-panel Image 4: the first call outputs only the analysis, compact lock, and sample-01 prompt, not shots 02–08.
2. Numbered Image-4 board: panel 1 is the fixed sample blueprint; later panels contribute only compatible expansion options.
3. Unnumbered board: read left to right and top to bottom; ask when layout is ambiguous instead of choosing a favorite panel.
4. Image 2 lacks the back: block and request it; do not invent rear construction.
5. The primary panel is waist-up: block and request another panel; do not outpaint downward.
6. Optional details have no notes: detect the region automatically. When notes exist, inspect the named region without treating the note as fact.
7. Expansion lacks A01 or explicit approval: report the missing input and do not output shots 02–08.
8. Complete originals plus final A01: output the 01–08 coverage table and seven independent prompts without a second approval gate.
9. Confirm that shot prompts contain no product JSON, model/platform names, unresolved placeholders, or a long canonical core repeated verbatim seven times.

## B. Setting and light field

1. Location case: use at least two substantially different viewpoints and verify one physically fixed light field; screen side may change with camera geometry.
2. Pure-white cyc case: verify that no corner, seam, door, window, or added set appears and that screen-space source side and cast-shadow travel remain consistent.
3. Later Image-4 panel conflicts with panel 1: panel 1 wins and the conflicting light direction does not enter expansion prompts.

## C. Product and framing

1. Use trousers with front/back views and at least two asymmetric details. Confirm that the key-feature list does not mirror, duplicate, or swap sides.
2. The coverage table marks at least four clear-within-campaign frames and jointly covers front/front-side, back/rear-side, both sides, and all key features.
3. Remaining frames may use occlusion, movement, or defocus, while every legible structure remains correct.
4. Every frame is full-body or shoulder/chest-down through complete shoes; no waist-up dominant composition is produced.
5. The person reads as naturally small-headed, reasonably high-waisted, and long-legged without enlarged feet, crushed torso, low crotch, or stretched trousers.

## D. Suggested first visual retest

- Reasoning: GPT-5.5.
- Generation: Nano Banana 2 by default; test the same prompt set on GPT Image 2.5 for compatibility.
- Minimum sample: A01, one clear front/front-side, one clear back/rear-side, one view of each side, and one atmosphere-first frame.
- Retain originals, reasoning output, actual shot prompts, generated images, and the human conclusion. Do not infer model superiority from an incomplete comparison.
