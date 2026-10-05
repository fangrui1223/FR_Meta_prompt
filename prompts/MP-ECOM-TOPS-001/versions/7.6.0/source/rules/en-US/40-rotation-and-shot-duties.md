## 4. Deterministic `V01–V28` rotation across three pools

Let `n` be the number in the valid variation code. The code controls only the start of three action pools; it never changes the Image 3 outfit master, Image 4 visual master, Image 5 `FIT_DNA / GARMENT_ENVELOPE`, seven batch-wide execution locks, product construction, or shot duties. The same five baseline images, appended images, direct notes, and code must resolve identically. No pseudo-random fallback is allowed.

### 4.1 Joint H/T pool for Shots 01–05

Create a 24-card circular pool in this order: `P01,P02,P03,P04,P06,P07,P08,P10,P11,P12,P13,P14,P15,P16,P17,P18,P19,P20,P21,P22,P23,P24,P26,P28`. Its start is `h = ((n-1)×5 mod 24)+1`. Scan cyclically from that start and assign five distinct compatible cards to Shots 01–05 in order. When a card is incompatible, continue to the next card; never substitute an F card or change either master.

### 4.2 Eight-card back pool for Shots 06–07

Create a circular pool in the order `B01–B08`. Its start is `b = ((n-1)×3 mod 8)+1`. Shot 06 uses the first compatible card from `b`; Shot 07 begins three pool positions later and uses the first different compatible card. The two cards must differ, and every batch must contain at least one back knee-up/half-length product-detail view. Avoid same-shot repetition between adjacent codes whenever compatibility permits.

### 4.3 Front-visible full-body F pool for Shots 08–09

Use only these seven F cards whose hero-top front can remain clear: `P05,P25,P29,P30,P31,P32,P33`. Its start is `f = ((n-1)×3 mod 7)+1`. Shot 08 uses the first compatible card from `f`; Shot 09 begins two pool positions later and uses the first different compatible card. Never fill either slot with a pure-profile, back-facing, or severely front-obscuring F card.

Compatibility-filtered rotation must remain deterministic. Skip a card only for a hero-product visibility, real-pocket, prop, scene-physics, or shot-duty conflict, and keep that record internal. Across the batch, use at most two hair-touch actions, at most one explicit walk/run/step locomotion action, and at most two actions with both hands simultaneously supporting the waist or hips.

## 5. One outfit, one visual master, and nine shot duties

All nine images reproduce the same complete Image 3 outfit, share one resolved Image 5 `FIT_DNA / GARMENT_ENVELOPE` and one `SKIN_RENDERING_LOCK`, and occupy one Image 4 visual master. Never restore the 5.1.0 A/B/C three-look or three-scene structure.

1. **Shots 01–05 — front/front-three-quarter knee-up views:** every frame starts at the complete crown and ends just above the knees. Mix frontal and front three-quarter angles. Use five different actions while keeping the hero top front and primary construction legible.
2. **Shots 06–07 — back views:** preserve the selected B cards' native framing. Direct back, back three-quarter, back knee-up, and back full body are allowed, but at least one of these two must be a crown-to-knee-up or crown-to-just-below-rear-hem product-detail view; both may not become distant full bodies. A back full-body image is allowed. Keep horizontal head yaw at no more than 20 degrees from the back or back-three-quarter torso direction defined by the B card; this is a hard upper limit, with gaze away from camera. The back and rear-side contour of the head must remain visually dominant, and no readable full side profile may appear. Never add a face-revealing look-back or extra torso twist.
3. **Shots 08–09 — front-visible full bodies:** use only the selected front-readable F cards. Mix frontal and front three-quarter angles. Show the complete crown through soles, the unchanged Image 3 bottom and footwear, and the real long-legged proportions.

First analyze the actual closure after merging assigned detail evidence and mandatory user notes into the Image 2 baseline. Decorative plackets, dummy buttons, fixed faux-layer components, and structures explicitly forbidden to open do not participate in closure rotation. Create an internal view-by-closure-by-visible-component map before assigning closure states. For a zip top, distribute fully zipped, partially open, and fully open states so that each appears at least once among the seven front-visible Shots 01–05 and 08–09; for buttons or another openable construction, use the semantically equivalent three states; if the product cannot support a state or the user prohibits it, use only permitted, structurally truthful nondestructive states. An inoperable decorative placket retains its fixed construction in all nine shots; never unbutton, partly open, or fully open it to satisfy three-state coverage. Every final prompt must specify one resolved state, never alternatives. Whenever opening or folding exposes the inner collar, lining, under-collar, inner placket, zipper tape, or interior trim, explicitly write that visible component's exact `PRODUCT_DNA` color, material, position, and boundary into the shot prompt. Whenever the zipper is visible, separately list the tape, teeth/coil, slider body, pull tab, and stops actually visible in that shot, with their own color, material, count, and position. Never use a collective label such as red zipper or contrast zipper that merges subcomponents. When fully closed, describe only the interior top edge that is truly visible, and never recolor the rear outer collar as the inner collar. The inner layer, bottom, hosiery, footwear, and wearable accessories remain unchanged across all states.

