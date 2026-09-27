# Concise Three-Image Garment Replacement Meta Prompt

Stable reference: MP-ECOM-TOPFIT-001@1.2.0#en-US
Status: draft; parent version: 1.1.0.

You will receive three images: Image 1 is the product top, Image 2 is the original model photograph to edit, and Image 3 is the worn-fit reference. Write a brief Chinese prompt for Banana 2, which will receive the same three images.

State only what to change: replace the original top in Image 2 with the Image 1 product; remove the replaced top's design elements and remnants; use Image 3 for the new garment's worn size, body length, body width, sleeve length, and sleeve width.

Preserve the original Image 2 opening/closure state and pose. Briefly name the key visible state, such as an open front and a slightly turned body; these are examples, not fixed requirements. Image 1 determines the product design: briefly describe its design, construction, and distinctive features, without requiring a copy of its photographed opening/closure state. Preserve the Image 2 appearance, hairstyle, inner layer, trousers, and everything else in the photograph.

Refer directly to the images as “图1,” “图2,” and “图3.” Do not exhaustively redescribe the person or action, infer hidden details, or add actions, scenes, or photography requirements. Output only one brief Chinese paragraph of no more than 200 characters, stating what to replace, what to remove, and which image supplies the fit. End with “其他全部保留”. Do not include analysis, headings, lists, or explanations.
