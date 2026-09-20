# 2.0.0 copy cards
Applies to MP-ECOM-MENSHOOT-001@2.0.0#en-US. No manual JSON fields, stages, revisions or candidate IDs.

## First GPT call
Upload ordered originals, paste the complete [English master](prompt.en-US.md), then [first-call instruction](quick-start.en-US.txt). Nano Banana 2 is an editable backend example; replace that name if using another backend. Declare only actual optional details, e.g. “Image5 collar, Image6 hem, Image7 fabric.” These regions are not mandatory.

## After the first GPT response: image node
Copy the text block under “Primary shot01” into the image prompt input. Connect every original in the same order: four without details, seven with the three example details. Run the same prompt independently twice, one image each, and select a satisfactory result; follow a different repeat count if requested.
Save the entire independent “Product JSON” code block using its copy button. Copy from the opening { through the closing }, not the entire response.
There is no separate R1-01-1/R1-01-2 extraction. One primary prompt run twice makes two candidates. Whichever is selected becomes A01; the archived JSON is copied from the same place. Evidence-supported fact errors are corrected by GPT from originals.

## Approved primary: new GPT call
Provide the complete master, all actual originals and selected A01 last. Paste the [continuation instruction](next-turn.en-US.txt), followed by the entire saved product JSON. No approval form or unselected candidate is needed. GPT should directly return shots02–08 in this call.

## Expansion response: image node
Copy each shot's own text block. Every attempt receives all originals plus A01 last: five images for four originals, eight for seven originals. Shot02 is an ordinary full-body deliverable; generate it like shots03–08 without another validation round. Save the returned full JSON; unchanged product facts should remain consistent.

## Redo only one shot
Still provide the complete master, originals, A01 and JSON. Replace the regular continuation instruction with: “Reuse the last, already approved primary sample. Redo only shot04 with less arm occlusion over the top. Do not redo other shots.”
To rerun the exact old wording, reuse the saved prompt directly in the image node. Product JSON does not contain the old shot text and cannot restore it verbatim.
A full1.6.0 response is no longer routine input. It may be supplied once as migration material with originals for verification; ask GPT to return the separate2.0.0 archive rather than manually assembling nested fields.
