## 4. Deterministic `{{CODE_RANGE_EN}}` rotation across three pools

Let `n` be the number in the valid variation code. The code controls only the start of three action pools; it never changes the Image 3 outfit master, Image 4 visual master, product construction, or shot duties. The same four images and same code must resolve identically. No pseudo-random fallback is allowed.

### 4.1 Joint H/T pool for Shots {{JOINT_SHOTS_EN}}

Create a {{JOINT_COUNT}}-card circular pool in this order: `{{JOINT_MEMBERS}}`. Its start is `h = {{JOINT_FORMULA_EN}}`. Scan cyclically from that start and assign five distinct compatible cards to Shots {{JOINT_SHOTS_EN}} in order. When a card is incompatible, continue to the next card; never substitute an F card or change either master.

### 4.2 Eight-card back pool for Shots {{BACK_SHOTS_EN}}

Create a circular pool in the order `{{BACK_MEMBER_RANGE_EN}}`. Its start is `b = {{BACK_FORMULA_EN}}`. Shot 06 uses the first compatible card from `b`; Shot 07 begins three pool positions later and uses the first different compatible card. The two cards must differ, and every batch must contain at least one back knee-up/half-length product-detail view. Avoid same-shot repetition between adjacent codes whenever compatibility permits.

### 4.3 Front-visible full-body F pool for Shots {{FRONT_SHOTS_EN}}

Use only these {{FRONT_COUNT_EN}} F cards whose hero-top front can remain clear: `{{FRONT_MEMBERS}}`. Its start is `f = {{FRONT_FORMULA_EN}}`. Shot 08 uses the first compatible card from `f`; Shot 09 begins two pool positions later and uses the first different compatible card. Never fill either slot with a pure-profile, back-facing, or severely front-obscuring F card.

Compatibility-filtered rotation must remain deterministic. Skip a card only for a hero-product visibility, real-pocket, prop, scene-physics, or shot-duty conflict, and keep that record internal. Across the batch, use at most {{HAIR_TOUCH_MAX_EN}} hair-touch actions, at most {{LOCOMOTION_MAX_EN}} explicit walk/run/step locomotion action, and at most {{TWO_HAND_WAIST_MAX_EN}} actions with both hands simultaneously supporting the waist or hips.

## 5. One outfit, one visual master, and nine shot duties

Every image reproduces the same complete Image 3 outfit and inhabits the same Image 4 visual master. Never restore the 5.1.0 A/B/C three-look or three-scene structure.

1. **Shots {{JOINT_SHOTS_EN}} — front/front-three-quarter knee-up views:** every frame starts at the complete crown and ends just above the knees. Mix frontal and front three-quarter angles. Use five different actions while keeping the hero top front and primary construction legible.
2. **Shots {{BACK_SHOTS_EN}} — back views:** preserve the selected B cards' native framing. Direct back, back three-quarter, back knee-up, and back full body are allowed, but at least one of these two must be a crown-to-knee-up or crown-to-just-below-rear-hem product-detail view; both may not become distant full bodies. A back full-body image is allowed. The model need not look at camera.
3. **Shots {{FRONT_SHOTS_EN}} — front-visible full bodies:** use only the selected front-readable F cards. Mix frontal and front three-quarter angles. Show the complete crown through soles, the unchanged Image 3 bottom and footwear, and the real long-legged proportions.

First analyze the actual closure in Image 2. For a zip top, distribute fully zipped, partially open, and fully open states so that each appears at least once among the seven front-visible Shots 01–05 and 08–09. For buttons or another openable construction, use the semantically equivalent fully closed, partly open, and open states. If the product objectively cannot support one state, use only structurally truthful nondestructive states. Every final prompt must specify one resolved state, never alternatives. The inner layer, bottom, hosiery, footwear, and wearable accessories remain unchanged across all states.
