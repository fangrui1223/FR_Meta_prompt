# MP-ECOM-TROUSERS-001@10.0.0 Production and Acceptance Specification

This companion document governs post-generation background normalization and human-realism acceptance. It is not a fifth image-generation reference and must never be emitted inside the nine image-generation prompts.

## 1. Two scene assets from one source setup

- `Image 4A / 04-scene-light-master`: supplied to the reasoning model and image model. Use a faceless matte-neutral-gray mannequin with no hair or clothing detail, while clearly showing background illumination, foot contact shadow, and the floor cast shadow.
- `Image 4B / 04-clean-background-plate`: never supplied to an AI model. It is used only for Photoshop compositing and quantitative acceptance and contains no person.
- Export both assets consecutively from the same Set.a.light scene with the identical 3:4 canvas, camera position, focal length, lighting rig, emitter size, exposure, white balance, background material, and color treatment. Only turn off the mannequin for Image 4B; never relight, recolor, or move the camera between exports.
- Export both as full-color PNG files with an embedded sRGB profile and no text, grid, color chart, lighting icon, interface, or watermark. Do not apply a monochrome treatment to Image 4A.

## 2. Generation and post-production responsibilities

- AI is responsible for the Image 1 identity, Image 2 trousers, Image 3 complete styling, the nine poses, and scene-integrated natural shadows that follow Image 4A.
- Image 4A controls generation-stage scene appearance, exposure, white balance, background gradient, physical lighting, and shadow behavior; it cannot by itself guarantee measurable background consistency.
- In Photoshop, use Image 4B as the shared background plate for all nine final images. Return all unobstructed, unshadowed background areas to that one plate while preserving or reintegrating the generated foot contact shadow and floor cast shadow so the subject never appears to float or look pasted on.
- Compositing must not change the overall cast-shadow direction. Keep the foot contact shadow tight and relatively dense without a cutout edge; with increasing distance from contact, the cast shadow must become progressively softer and lighter according to Image 4A. Do not alternate randomly between crisp hard-light shadows and broad softbox-like shadows.
- A generated image is not a final deliverable until background-plate normalization and measurement are complete.

## 3. Default quantitative background acceptance

Before measurement, place Image 4B and the final image at the identical pixel dimensions and alignment in sRGB. Create an eligible-background mask that excludes the person, clothing, hair, shoes, floor cast shadow, foot contact shadow, and the feathered transition band around subject and shadow edges.

Within the eligible-background mask, compare the final image with Image 4B pixel by pixel or through equal-area samples:

- Median background color difference: `CIEDE2000 ΔE00 ≤ 2.0`
- Median relative luminance difference: `|Y_final − Y_plate| / Y_plate × 100% ≤ 2.0%`

Both gates must pass. Do not replace measurement with visual judgment, and do not include person or shadow pixels in the background statistics to manipulate the result. Every formal test must retain the Image 4B plate, measurement mask, numerical result, and pass/fail conclusion. AI may preflight anomalies; the user's human conclusion remains final authority.

## 4. Human state and skin acceptance

- Identity, apparent age, body profile, and real recognizable skin marks from Image 1 remain consistent throughout the set.
- Poses show a real weight-bearing leg, weight transfer, relaxed joints, and mild natural asymmetry; fingers, palms, shoulders, and hips must not look rigid or mechanically mirrored.
- Visible skin retains restrained pores, fine vellus hair, mild tonal unevenness, and natural under-eye texture; preserve only freckles, faint moles, or slight redness that exist in Image 1 or do not alter identity.
- Skin has a natural matte-to-soft-satin finish. Facial highlights follow the Image 4A rig and remain controlled. Reject oily film, glass skin, plastic or wax skin, excessive smoothing, beauty-filter skin, or textureless frequency-separation skin.
- Do not simulate realism with severe acne, prominent scars, dense spots, artificial pore noise, gritty texture, powdery cracking, or exaggerated aging.
