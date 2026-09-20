# RunningHub: primary sample to seven direct expansion shots
Applies to MP-ECOM-MENSHOOT-001@2.0.1#en-US (draft; no model/platform test). Save the master once and include it in each independent call; if already configured in the node, do not paste it twice.

| Action | GPT text | Actual GPT images | Output to copy |
| --- | --- | --- | --- |
| Primary | Complete master + first-call instruction + optional detail mapping | Originals1–N | Product JSON + shot01 prompt |
| Select primary | Run shot01 in image node, select a satisfactory result | Same originals1–N for generation | One approved A01 |
| Direct expansion | Complete master + continuation instruction + product JSON | Originals1–N + A01 at N+1 | Product JSON + individual prompts02–08 |
| Generate and select | Copy each shot's text block to image node | All originals + A01 every time | Candidates for seven remaining shots |

There is one primary-sample approval. Final image selection is not an additional validation stage.

For the first GPT text input, paste [prompt.en-US.md](prompt.en-US.md) and [quick-start.en-US.txt](quick-start.en-US.txt). Replace the example Nano Banana 2 name if the actual backend differs. Optional details must actually be connected/uploaded and mapped; being visible elsewhere on a canvas is not an upload. Preserve identical original order for reasoning and generation.

“Copy the product JSON” means the entire independent code block under that title, from { to }. Use the block's copy button; do not search a full response for nested fields or include shot prompts. Keep the archive associated with the successful primary. If original evidence supports a correction, save the entire updated block and retain the previous file.

To the next GPT call: complete master, current request and product JSON. To the image node: the shot01 or individual shotXX text block. Start with one image per shot, accept it if satisfactory and retry as needed;2–3 candidates are optional on explicit request, with no R1-01-1/R1-01-2 lookup. Upload the actual chosen A01; filenames and JSON are not images.

See [copy cards](templates.en-US.md). Reusing JSON is intended to preserve recognized product constraints. Image prompts must still carry relevant features and receive actual originals. Any improvement in product consistency requires repeated real generation tests.
