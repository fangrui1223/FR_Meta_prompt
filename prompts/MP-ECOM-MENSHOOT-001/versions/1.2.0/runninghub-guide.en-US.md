# RunningHub operating guide

References: MP-ECOM-MENSHOOT-001@1.2.0#en-US and MP-ECOM-MENSHOOT-001@1.2.0#zh-CN. Lifecycle: draft; this prompt has not been tested through actual image generation.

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

## Select references for each shot

Prepare identity, product, styling and setting as four main reference roles; add the approved primary sample for expansion. A combined front/back image is one physical attachment. When front and back are separate, select according to the current view. GPT determines which additional detail images the shot actually needs; do not attach all details or the validation image by default.

The user no longer has to look up or enter a maximum reference count, and its absence cannot block PLAN. Adjust attachments for a count limit only in response to an actual platform error. Product evidence and sample approvals remain required.

Record the actual image model name in the batch form. Set aspect ratio, pixel dimensions and resolution directly in the image node; GPT does not request supported tiers or block on omitted values. A reference-count maximum remains unnecessary. The backend-change validation requirement is unchanged.

## Eight images and call counts

Eight means eight independently accepted photographs, not eight requests. If 01 and 02 are deliverables, six remain. Two candidates per shot starts at about 16 single-image calls, or 17 with three primary candidates; retries and corrections are additional. No unsupported monetary estimate is included.

Default coverage: two full-body, three half/two-thirds-body, one closer, one environmental interaction and one adaptive shot. Adjust to garment and setting. Closer framing does not require fabric macro, and no mandatory back/running/sitting quota applies. Plan wearing changes explicitly while retaining this batch's styling combination.

## Acceptance and records

Reject product errors first, then evaluate identity, baseline fit, styling, wearing state and continuity, and finally composition and mood. Check that each relevant prompt preserves the specific shape relationships in GPT's product_signature derived from the current images. Then inspect visible collars, plackets, cuffs, hems, marks and material at adequate resolution. Sharing a category label is not structural fidelity. Garment continuity and occlusion must agree with the wearing state. Distinguish natural lighting from a genuine product-color change without using lighting to excuse the wrong color.

Edit isolated defects and inspect the whole corrected image. Regenerate for overall garment, identity or widespread errors. Keep candidates and give corrections new IDs. Strict fidelity is an acceptance standard; prompts cannot guarantee every candidate meets it.

Save originals, the completed form, full reasoning output, exact node name, available settings, candidate images and human decisions. Save crops/boards separately. Register separate Cases/Runs when formal run scoring is needed. This version's evidence folder preserves the user's 1.0.0 primary-sample test and qualitative diagnosis, not a test of this version or an assessment of full-set stability. The nine aesthetic reference groups are not generation-test evidence.

This ordinary draft has no action-card or fit-card bindings. Its shot structure follows confirmed observations. Future resource bindings require explicit stable resource IDs and the repository's resource compilation flow, not simply appending resource names to the current text.
