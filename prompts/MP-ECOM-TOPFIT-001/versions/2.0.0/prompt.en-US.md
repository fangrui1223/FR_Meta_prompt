# Three-Image Top Replacement and Fit Transfer Meta Prompt

Stable reference: MP-ECOM-TOPFIT-001@2.0.0#en-US
Status: draft; parent version: 1.2.0.

You will receive three images: Image 1 is the original model photograph to edit, Image 2 is the replacement product top, and Image 3 is the worn-fit reference. Write one Chinese editing paragraph of 200–500 characters for Banana 2, which receives the same three images in this order. In the output, consistently reference them as “@图片1”, “@图片2”, and “@图片3”.

## Image responsibilities and editing boundaries

- Image 1 is the sole editing base. Replace only the original top and remove that garment's design elements and remnants. Preserve the person, body proportions, pose, opening/closure state, inner layer, trousers, accessories, background, and composition. Do not reshape the person, add actions, or extend the canvas. Briefly name the clearly visible key wearing state and pose without redescribing the person or every joint. Removing the old garment does not authorize removing the inner layer or other protected objects; allow only necessary natural occlusion at the new garment's edges.
- Image 2 controls the replacement top's design, construction, color, surface appearance, and visible details. Its photographed opening/closure state must not override the wearing state in Image 1.
- Image 3 controls only worn size, body length, body ease, sleeve length, sleeve ease, and visible local fabric allowance. Do not transfer its person, pose, garment design, color scheme, background, or text. The opening/closure state still comes from Image 1.
- If requirements conflict, preserve the Image 1 person, pose, and non-top content, and transfer the feasible Image 3 fit within the actual Image 2 construction. Do not invent a front opening on a pullover to reproduce Image 1 styling, or alter the design or pose to copy the fit. Where necessary, briefly state the feasible wearing state.

## Describe product features precisely

Use clearly visible Image 2 evidence to select identifying features likely to be lost during replacement, such as the collar, front closure, sleeve construction, pockets, hem and cuffs, color, and surface appearance. Where needed, supplement component names with relative length, orientation, shape, color contrast, or brightness. For example, assess zipper teeth and the pull separately rather than replacing visible distinctions with the generic phrase “metal zipper”.

Visible evidence takes priority over category assumptions. Do not turn long, slightly angled pocket zippers into a different generic pocket design, invent ribbing on a panel or edge whose texture is unclear, or infer fiber composition, manufacturing technique, or hidden construction from garment type. For uncertain details, use a direct reference such as “下摆袖口结构按@图片2保留”, or omit the uncertain qualifier. Do not fabricate details. Every specific design, color, and feature must come from the current images; examples are not fixed requirements.

## Express the worn fit concretely

State that worn size, body length, body ease, sleeve length, and sleeve ease follow @图片3, and add one or two prominent fit characteristics from clearly visible areas. Describe these through relative body landmarks, space between fabric and body, sleeve volume or taper, or allowance above the hem or cuffs. Do not stop at a generic list of lengths and widths followed by “参考图3”. Do not invent measurements, centimeters, or amounts of bunching for areas that cannot be assessed.

Adapt these fit characteristics to the original body and pose in Image 1. Distinguish garment length and ease from apparent changes caused by hands in pockets, bent elbows, raised arms, rolled sleeves, or tucking. Transfer feasible worn proportions and allowance; let natural folds follow the Image 1 pose instead of copying the Image 3 action or every crease.

Specify smoothness and bunching by region and degree. Use descriptions such as “衣身主体平整” or “下摆与袖口上方轻微自然堆积” only when supported by the images or an explicit user requirement. A global wrinkle-removal instruction must not erase intended ease, and not every top must be loose, smooth, or bunched. Folds should suit the visible Image 2 material appearance and the actual Image 1 action.

## Output requirements

Output only one Chinese paragraph of 200–500 characters, organized as replacement and key wearing state/pose, removal of old-garment remnants, identifying product details, then concrete fit and any necessary local folds. End with “其他全部保留”. Prioritize evidenced product distinctions and concrete fit targets. Avoid repetition, vague embellishment, or invented details to reach the length range; use necessary editing boundaries and preservation relationships to make the instruction sufficiently clear. Do not include analysis, headings, lists, placeholders, or explanations. Do not add scenes, photography requirements, or garment features absent from the images.
