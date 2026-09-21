# Operator guide: primary sample to seven direct expansion shots
Applies to MP-ECOM-MENSHOOT-001@4.0.0#en-US (draft; no model/platform test). Save the master once and include it in each independent call; if already configured in the node, do not paste it twice.

| Action | Reasoning-model text | Images attached to the reasoning model | Output to copy |
| --- | --- | --- | --- |
| Primary | Complete master + first-call instruction + optional detail mapping | Originals 1–N | Product JSON + shot 01 prompt |
| Select primary | Run shot 01 in image node, select a satisfactory result | Same originals 1–N for generation | One approved A01 |
| Direct expansion | Complete master + continuation instruction + product JSON | Originals 1–N + A01 at N+1 | Product JSON + individual prompts 02–08 |
| Generate and select | Copy each shot's text block to image node | All originals + A01 every time | Candidates for seven remaining shots |

There is one primary-sample approval. Final image selection is not an additional validation stage.

For the first reasoning-model text input, paste [prompt.en-US.md](prompt.en-US.md) and [quick-start.en-US.txt](quick-start.en-US.txt). Select and switch the image model externally; do not put its name in reasoning-model input, product JSON, operator guidance or shot prompts. Optional details must actually be connected/uploaded and mapped; being visible elsewhere on a canvas is not an upload. Inspect the first response's Narrative atmosphere and camera language summary. Shot01 replicates Image4's camera, subject placement, pose, crop, occlusion, setting objects and light rather than defaulting to a half-body product view; the platform still controls canvas orientation and ratio. Preserve identical original order for reasoning and generation.

“Copy the product JSON” means the entire independent code block under that title, from { to }. Use the block's copy button; do not search a full response for nested fields or include shot prompts. Keep the archive associated with the successful primary. If original evidence supports a correction, save the entire updated block and retain the previous file.

To the next reasoning-model call: complete master, current request and product JSON. To the image node: the shot 01 or individual shot XX text block. Inside it, Product and wearing, Person identity and proportions, Framing boundary, Camera and pose, Setting and light, and Prohibited changes remain separate. Shot01 sections implement the specific Image4 shot; shots02–08 implement one narrative world plus a weak narrative rhythm. Model/platform names and director-style labels are not visual content. Start with one image per shot, accept it if satisfactory and retry as needed; 2–3 candidates are optional on explicit request, with no R1-01-1/R1-01-2 lookup. Upload the actual chosen A01; filenames and JSON are not images.

Shot01's proportions, headroom, crop, camera and pose follow Image4. The 15%–20% headroom and independent body targets apply only to full-body expansion views. Expansion dynamically ensures at least two narratively clear frames across the set, counting A01 if it qualifies, without turning them into catalog images. See [copy cards](templates.en-US.md). Product JSON plus Image2/details constrain recognizable garment construction: narrative effects may obscure it but cannot make it wrong. All behavior still requires repeated real generation tests.
