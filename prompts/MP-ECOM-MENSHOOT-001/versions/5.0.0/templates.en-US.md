# 5.0.0 copy cards
Applies to MP-ECOM-MENSHOOT-001@5.0.0#en-US. Save one batch archive JSON only; the user enters no model, platform, stage, internal ID or JSON field.

## First call to the reasoning model
Upload all actual originals in order, then paste the complete English master and quick-start.en-US.txt. Image1 is model identity, Image2 product front/back composite, Image3 styling, Image4 scene/shot/narrative master; declare only actual details from Image5 onward.

Optional input:
```text
Image5: collar detail
Inspection focus: Inspect the front fold edge, inner/outer layering and connection point.
Asserted product fact: The collar folds outward and has an asymmetric front overlap.
```
Ordinary “Image5 collar” is inspection focus only. Do not invent asserted facts.

## After the first output: image-generation node
- Check that the narrative summary truly comes from this batch's Image4.
- Save the complete Batch archive JSON. It should be schema_version 3 and contain the canonical product core, scene-continuity grammar and narrative camera language.
- Copy shot 01's single text block. Shot 01 uses the shared physique while Image4 still controls camera, action, overall subject occupancy, crop, occlusion and setting relationships; expansion full-body 15%–20% headroom does not apply.
- Shot 01 must carry the canonical product core completely and contain no archive field names, evidence status or provenance wording.
- Attach every original and run once for one image. Explicitly select a satisfactory result as A01.

## After approving A01: reasoning model again
Bring the complete master, all originals, A01 last, next-turn.en-US.txt and the saved full archive. A 2.0.0–4.0.0 product JSON is migrated automatically to schema_version 3.

New inspection focuses or asserted facts may be added. They do not automatically require a new A01; pause only when the relevant area is clearly visible and conflicts.

## After expansion output: image-generation node
- Copy each shot 02–08 text block separately and attach all originals plus A01 last.
- Every block carries the canonical product core verbatim and complete scene identity core, followed by shot-specific product detail, action/camera, scene variation and concise necessary styling.
- Scene angle, adjacent zone and slight light/time progression may vary while Image4 architecture, materials, vegetation, scale and light/color logic remain coherent.
- Keep only evidence-backed high-risk exclusions, never a long generic blacklist.
- The coverage table is review-only, not copied to the image node or approved separately.
- Default to all seven shots in one response; paginate at a complete-shot boundary near the output limit rather than abbreviating.

## Redo one shot
Bring the complete master, originals, A01 and archive, for example:
```text
Reuse the last approved A01 and redo only shot 04 with less arm occlusion over the top. Do not redo other shots.
```
For a literal rerun, reuse the saved text block. The archive does not store the full historical shot set.