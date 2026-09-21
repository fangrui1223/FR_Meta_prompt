# 5.0.0 operator guide

This version turns expansion from free summarization into controlled compilation: the product core cannot be abbreviated, scenes use identity core plus shot variation, and styling/negative constraints stay concise.

## Input
Upload Image1 identity, Image2 product front/back, Image3 styling, Image4 scene/shot/narrative master and then actual product details. Details may use Inspection focus and Asserted product fact labels; unlabelled ordinary wording defaults to inspection focus. The reasoning model may not guess authority.

## Primary stage
The reasoning model returns a narrative summary, one schema_version 3 batch archive JSON and shot 01. Shot 01 uses the batch physique while Image4 controls camera, action, overall subject occupancy, crop, occlusion and setting relationships. The 15%–20% headroom rule applies only to expansion full-body shots.

Save the full archive, copy shot 01's text block to the image node, attach all originals and run once for one image. Explicitly select a satisfactory result as A01.

## Expansion stage
Provide the complete master, all originals, A01 last, continuation instruction and archive. Every expansion prompt carries canonical_product_core verbatim and canonical_scene_identity_core completely, followed by shot-specific content. Image3 styling is concise; negative constraints contain only high-risk guards.

Image4 remains the source of scene facts; A01 contributes accepted executed image character, performance and wearing. Different angles, adjacent zones and slight light/time progression are allowed; unsupported location, architectural-material system, day/night or weather jumps are not.

## Midstream additions
Update the archive when new focuses/facts arrive. Continue when the A01 area is hidden, unreadable or agrees; pause affected shots when clearly visible and conflicting. Internal evidence status never enters image prompts.

## Output and checking
Default to shots 02–08 in one response; paginate only at a complete-shot boundary. The final coverage table checks product-core carry-through, critical facts, scene identity and variation bounds. It neither guarantees image compliance nor requires copying/approval.

Old 2.0.0–4.0.0 product JSON can migrate automatically without incrementing product_revision merely for migration. This version remains draft/untested; real product stability, scene continuity and pagination behavior require a Run.