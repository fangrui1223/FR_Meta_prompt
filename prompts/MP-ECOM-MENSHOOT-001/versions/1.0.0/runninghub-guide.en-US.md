# RunningHub operating guide

References: MP-ECOM-MENSHOOT-001@1.0.0#en-US and MP-ECOM-MENSHOOT-001@1.0.0#zh-CN. Lifecycle: draft; this prompt has not been tested through actual image generation.

## Start

1. Use either complete master as the GPT-5.5 meta-prompt. STAGE selects three logical phases within one consistent policy.
2. Fill batch-template.json using templates.en-US.md and provide actual model, product, styling and scene images. Prefer clear, complete front/back product photographs; add sharp collar, placket, cuff, hem and material details as needed. Avoid heavily beautified or smoothed images as fabric evidence.
3. Execute shot 01 with two or three candidates and record human approval of the selected sample.
4. Use VERIFY in continuation-template.json to generate shot 02, checking product, person, fit and mood under a distinctly different framing, then obtain human approval.
5. Use BATCH to generate the remaining photographs independently. REVIEW supports inspection and necessary correction; a person chooses deliverables.

The sequence is original assets → whole-set planning → primary candidates → human approval → expansion validation → human approval → remaining independent shots → inspection/correction. Retain unsuccessful candidates. If a failure originates in the primary sample, correct and reapprove that sample instead of forcing progress.

## Implementation boundary

Start with two manually connected execution sections: primary-sample creation, then expansion supplied with the approved sample. The latter first validates one shot and opens the remaining shots only after approval. Planning and review use the same master with different stage inputs. Initially copy each individual prompt and corresponding reference list manually; later parse image_tasks and loop through candidate_ids, one output per call.

Each expansion branch must receive its required originals and fixed A01, rather than only the previous output. Images supplied to the reasoning node have not necessarily reached the image node. Connect or upload them to both. A filename in previous-stage JSON is not a remote image URL.

This package provides prompts, forms and connection requirements. It has not connected to your RunningHub account or inspected your installed node versions. It therefore does not claim to supply an importable, verified workflow graph. Equivalent actual nodes can implement these contracts and approval gates.

## Reference budgets and backend choice

Public documentation checked on 2026-09-18; verify the exact node before use. Limits below count physical attachments, not a fixed requirement for every shot.

| Candidate | Public evidence | Practical constraint |
| --- | --- | --- |
| Nano Banana 2 | Google identifies gemini-3.1-flash-image and documents up to 14 reference images | A RunningHub wrapper may impose a different limit; enter the actual value |
| RH GPT Image 2.5 Sunburst stable-token edit | Official registry: rhart-image-g-2.5-official-token/sunburst/edit, up to 16 imageUrls | Distinct from economy |
| RH GPT Image 2.5 Sunburst economy image-to-image | Official registry: rhart-image-g-2.5/sunburst/image-to-image, up to 10 | Do not copy the stable-token limit |

Sources: [Google image generation](https://ai.google.dev/gemini-api/docs/image-generation), [RunningHub official registry](https://github.com/HM-RunningHub/ComfyUI_RH_OpenAPI/blob/main/models_registry.json). [OpenAI's Sunburst documentation](https://developers.openai.com/api/docs/models/gpt-image-2.5-sunburst) emphasizes editing precision, making it a reasonable test candidate, not a proven winner over Banana 2 for this product.

Compare the same garment with identical source material, size tier, acceptance criteria and a preset equal candidate budget. Test a primary sample and one expansion view with each backend; record product defects, accepted candidates, call counts and actual fees. Do not compare one model's selected best result against another's arbitrary result. Small samples guide this batch, not universal win rates. Initially retain one backend and key settings within a batch; after a backend change repeat expansion validation, and reapprove the primary sample if it also changes.

## Eight images and call counts

Eight means eight independently accepted photographs, not eight requests. If 01 and 02 are deliverables, six remain. Two candidates per shot starts at about 16 single-image calls, or 17 with three primary candidates; retries and corrections are additional. No unsupported monetary estimate is included.

Default coverage: two full-body, three half/two-thirds-body, one closer, one environmental interaction and one adaptive shot. Adjust to garment and setting. Closer framing does not require fabric macro, and no mandatory back/running/sitting quota applies. Plan wearing changes explicitly while retaining this batch's styling combination.

## Acceptance and records

Reject product errors first, then evaluate identity, baseline fit, styling, wearing state and continuity, and finally composition and mood. Inspect visible collars, plackets, cuffs, hems, marks and material at adequate resolution. Distinguish natural lighting from a genuine product-color change without using lighting to excuse the wrong color.

Edit isolated defects and inspect the whole corrected image. Regenerate for overall garment, identity or widespread errors. Keep candidates and give corrections new IDs. Strict fidelity is an acceptance standard; prompts cannot guarantee every candidate meets it.

Save originals, the completed form, full reasoning output, exact node name, available settings, candidate images and human decisions. Save crops/boards separately. Create Cases/Runs after actual tests; the nine aesthetic reference groups are not evidence that this prompt was tested.

This ordinary draft has no action-card or fit-card bindings. Its shot structure follows confirmed observations. Future resource bindings require explicit stable resource IDs and the repository's resource compilation flow, not simply appending resource names to the current text.
