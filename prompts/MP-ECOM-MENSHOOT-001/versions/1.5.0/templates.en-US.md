# 1.5.0 Task Forms

Stable reference: MP-ECOM-MENSHOOT-001@1.5.0#en-US. Ordinary non-resource draft.
- batch-template.json starts PLAN with four main references and empty DETAIL_REFERENCE_NOTES. PF/PB shares one physical Image2.
- continuation-template.json runs EXPAND/VERIFY with the actual current batch/revision, complete prior output and human approval. Carry forward current detail declarations and attach actual A01; never reuse another revision's approval.
- validation-approval-template.json records actual human V01 approval and the A01 it validated; attach V01 to reasoning only.
- review-template.json needs actual candidate images. They remain analysis-only; corrections regenerate.

## Optional detail field
Use DETAIL_REFERENCE_NOTES either as a JSON string or a separately headed multiline section outside the batch JSON, with only one effective copy. No duplicate manual detail registration in ASSETS is required. Blank with no detail attachments permits immediate four-reference use.

Example declarations, not fixed slots or product answers:
Image5: collar detail; inspect visible edges and layering.
Image6: hem detail; inspect shape and connection to the body.
Image7: fabric detail; inspect visible texture.
Use just Image5 or any other actual regions as needed, matching upload positions. Connect all declared originals to both nodes; GPT cannot select or reorder them.

Inventory changes raise REVISION, reset both approvals and return to PLAN. Approve the new primary before expansion; A01 is always last at N+1. Unchanged-input retries need no revision change.
pending/null values are placeholders, never approval. Filenames do not upload images. GPT derives product facts from current images; never prefill old diagnostic conclusions.
