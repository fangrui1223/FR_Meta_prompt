# Operator Guide

Stable reference: `MP-ECOM-TROUSERS-CAMPAIGN-001@4.0.0#en-US`

## First sample

1. Attach the complete master prompt.
2. Attach Image 1 person, Image 2 front-and-back trouser composite, Image 3 styling direction, Image 4 setting/light/photographic-language board, and mandatory Image 5 on-body fit reference in that order.
3. Append any number of optional trouser product details as Images 6 onward. Notes such as “Image 6 checks the waistband” are optional inspection focuses.
4. Send the contents of `quick-start.en-US.txt`.
5. Send the returned sample-01 prompt and the complete originals including Image 5 to the image generator and create one image by default.
6. Before generation, verify that the Image-5 summary states fit class, body contact, garment separation, leg-contour visibility, negative space, width progression, and fold loading. A relaxed target identifies limited emphasis; a close-fitting target explicitly disables it.

The sample-01 prompt cites the actually relevant Images 1–5 at the person, product, styling, shot/setting, and fit prose they govern. A slimmer reading in relaxed trousers comes from body-to-garment space, never from narrowing the person’s hips or thighs or changing the fit class.

When Image 4 is a board, its first embedded panel must already be suitable for trouser framing and always serves as the shot-01 blueprint. Numbering panels is recommended. Without numbering, the model reads left to right and top to bottom.

## After sample approval

1. Reattach the complete master and exactly the same ordered originals, including Image 5.
2. Append the sole approved A01 after every original.
3. Send the contents of `next-turn.en-US.txt`.
4. Check the coverage table, then use the shot 02–08 blocks independently. Each generation still receives the complete originals including Image 5 plus final A01.
5. Check that every block cites Image 2, Image 5, and the first Image-4 panel at the product, fit, and setting prose they govern. Cite Image 1, Image 3, or “the final approved sample A01” only when person identity, styling, or anchor contribution is relevant; do not fill an image-number checklist mechanically.

No product JSON must be saved or returned. The compact batch lock is visible for human checking; actual reattached images remain authoritative in the next call.

## Lighting exception

- Location or structured set: the source stays fixed in physical space, so its screen side may change with the camera.
- Pure-white seamless cyc: source side and cast-shadow travel stay fixed in screen space, and no corner, seam, or added set element is introduced.

## Stop conditions

Correct the input first when Images 1–5 are missing, Image 2 lacks either view, the first Image-4 panel is unsuitable or ambiguous, Image 5 does not clearly show the waist through hems and shoe-to-floor relationship, or expansion lacks a clearly approved final A01. An unclear detail image affects only the corresponding fact and does not require restarting the whole batch.
