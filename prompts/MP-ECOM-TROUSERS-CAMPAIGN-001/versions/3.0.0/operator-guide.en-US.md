# Operator Guide

Stable reference: `MP-ECOM-TROUSERS-CAMPAIGN-001@3.0.0#en-US`

## First sample

1. Attach the complete master prompt.
2. In the reasoning stage, attach Image 1 person, Image 2 front-and-back trouser composite, Image 3 styling direction, Image 4 setting/light/photographic-language board, and mandatory Image 5 on-body fit reference in that order.
3. Append any number of optional trouser product details as reasoning Images 6 onward. Notes such as “Image 6 checks the waistband” are optional inspection focuses.
4. Send the contents of `quick-start.en-US.txt`.
5. For the generator, manually exclude reasoning Image 5 and shift details from Image 6 onward forward. Send the returned sample-01 prompt and create one image by default.

When Image 4 is a board, its first embedded panel must already be suitable for trouser framing and always serves as the shot-01 blueprint. Numbering panels is recommended. Without numbering, the model reads left to right and top to bottom.

## After sample approval

1. Reattach the complete master and exactly the same ordered reasoning originals, including Image 5.
2. For generation, exclude reasoning Image 5, shift details forward, and append the sole approved A01 last.
3. Send the contents of `next-turn.en-US.txt`.
4. Check the coverage table, then use the shot 02–08 blocks independently. Each generation uses the mapped attachments without Image 5, with shifted details and final A01.

No product JSON must be saved or returned. The compact batch lock is visible for human checking; actual reattached images remain authoritative in the next call.

## Lighting exception

- Location or structured set: the source stays fixed in physical space, so its screen side may change with the camera.
- Pure-white seamless cyc: source side and cast-shadow travel stay fixed in screen space, and no corner, seam, or added set element is introduced.

## Stop conditions

Correct the input first when reasoning Images 1–5 are missing, Image 2 lacks either view, the first Image-4 panel is unsuitable or ambiguous, Image 5 does not clearly show the waist through hems and shoe-to-floor relationship, generation mapping does not exclude Image 5 and shift details correctly, or expansion lacks a clearly approved final A01. An unclear detail image affects only the corresponding fact and does not require restarting the whole batch.
