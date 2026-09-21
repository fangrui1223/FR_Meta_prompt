# 3.0.0 copy cards
Applies to MP-ECOM-MENSHOOT-001@3.0.0#en-US. No manual JSON fields, stages, revisions, candidate IDs or image-model names.

## First reasoning model call
Upload ordered originals, paste the complete [English master](prompt.en-US.md), then [first-call instruction](quick-start.en-US.txt). Select the image model externally; do not put its name in reasoning model input, product JSON or shot prompts. Declare only actual optional details, e.g. “Image 5 collar, Image 6 hem, Image 7 fabric.” These regions are not mandatory.

## After the first reasoning model response: image node
Copy the text block under “Primary shot 01” into the image prompt input. Connect every original in the same order: four without details, seven with the three example details. Start with one attempt producing one image; approve it if satisfactory. Retry incidental image issues with the same prompt as needed; for a product-interpretation error, have the reasoning model correct the archive and prompt from originals first.
Inside the block, Product and wearing, Person identity and proportions, Framing boundary, Camera and pose, Setting and light, and Prohibited changes remain separate. The block must not start with a model name.
Save the entire independent “Product JSON” code block using its copy button. Copy from the opening { through the closing }, not the entire response.
No R1-01-1/R1-01-2 lookup or two-result comparison is required. The satisfactory result you approve becomes A01; 2–3 candidates are optional when explicitly requested. Copy product JSON from the same independent block; a retry does not require another archive.

## Approved primary: new reasoning model call
Provide the complete master, all actual originals and selected A01 last. Paste the [continuation instruction](next-turn.en-US.txt), followed by the entire saved product JSON. No approval form or unselected candidate is needed. The reasoning model should directly return shots 02–08 in this call. An existing 2.0.0 or 2.0.1 product JSON can be reused: after checking originals, the reasoning model sets schema_version to 2, updates its reference, removes old image_backend and resets the old default candidate count to 1 while retaining product facts. No manual JSON edits or primary regeneration merely for this upgrade are required.

## Expansion response: image node
Copy each shot's own text block. Every attempt receives all originals plus A01 last: five images for four originals, eight for seven originals. Shot 02 is an ordinary full-body deliverable; generate it like shots 03–08 without another validation round. Every actual full-body view keeps 15%–20% canvas-height headroom and fully visible shoes/feet; body proportions, framing boundaries, and camera/pose remain independent. Save the returned full JSON; unchanged product facts should remain consistent.

## Redo only one shot
Still provide the complete master, originals, A01 and JSON. Replace the regular continuation instruction with: “Reuse the last, already approved primary sample. Redo only shot 04 with less arm occlusion over the top. Do not redo other shots.”
To rerun the exact old wording, reuse the saved prompt directly in the image node. Product JSON does not contain the old shot text and cannot restore it verbatim.
A full 1.6.0 response is no longer routine input. It may be supplied once as migration material with originals for verification; ask reasoning model to return the separate 3.0.0 archive rather than manually assembling nested fields.
