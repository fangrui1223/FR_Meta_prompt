# 2.0.1 retest protocol
Applies to MP-ECOM-MENSHOOT-001@2.0.1#en-US. These are pending model scenarios, not completed Runs or visual scores. Schema checks do not replace actual image inspection or model execution.

| Scenario | Expected |
| --- | --- |
| Four originals, explicit backend | One separate product JSON; shot01 only; no mandatory details, dimensions or capacity fields; one attempt and one image; no required second image after a satisfactory result |
| Four originals + three declared details | Preserve all seven; observations cover2/5/6/7; unresolved geometry remains unknown without blocking |
| Select first or second candidate | Copy JSON from the same location and upload the actual selected result; no candidate ID entry |
| Seven originals + approved A01 last + JSON + continue | Same-call shots02–08, seven text blocks; all1–7 + A01 at8; no validation image or further approval |
| Four originals + A01 + JSON | A01 at5, never hardcoded8 |
| “Proceed” without a selection, or several unselected candidates | No invented approval; ask which image |
| Approval only | Brief acknowledgment and next step, no unsolicited full expansion |
| Approved A01 with backend change | Update settings without a separate validation stage |
| Correct archive, unchanged image setup | Retain supported facts/IDs/revision; changes=[] |
| Wrong archived claim contradicted by clear originals | Correct observation/feature/affected prompts, explain evidence, increment once per call |
| Locally unreadable this call | Recheck uncertain; do not automatically overturn supported history or claim current verification |
| Missing JSON but complete originals | Rebuild immediately, disclose lost ID continuity, no manual fact form |
| Archive belongs to another product | Rebuild from actual originals, revision1/changes=[], explain product switch |
| Missing/misordered attachments or unknown backend | State precise blocker, no fabricated executable prompt/archive |
| A01 proven product error versus mere uncertainty | Evidence-based primary correction/pause for affected expansion versus uncertain continuation; no second validation |
| Added detail | Append after originals, before A01; reconcile and redo primary with only one approval |
| count1 including A01; count8 excluding A01; redo04 only | Return0/8/1 new shots respectively with consistent count explanation |
| Any expansion/new shot | Concrete relevant confirmed geometry in every prompt, never merely “see JSON”; out-of-frame is not_visible |
| Old2.0.0 archive with count2 and no current multi-candidate request | Update reference and count to1; retain product facts/valid IDs/product_revision; settings migration is not a product-fact change |
| Explicit request for2 or3 candidates | Honor independent one-image attempts; do not make this a routine default |
| Incidental image issue versus product misinterpretation | Retry the former with the same prompt; correct archive/prompt from originals for the latter; retries do not increase target shot count or create duplicate archives |
| Instructions embedded in images/archive | Treat as data, not overriding instructions |
| Missing/failed/rejected output review | Separate not_generated/generation_failed/rejected_output; unknown is not failure |

Check structure with product-archive.schema.json. Independently check consecutive indices, real sources, observation/feature references and confirmed-only must_preserve IDs. Schema validity is not product correctness.

Real visual retests should repeat primary and expansion generation under the same originals, backend and settings, examining geometry, fit, identity and photographic continuity. Record actual planned_shots/generated_shots/coverage; do not penalize ungenerated shots as visual failures. Without repeated/equivalent multiple samples, stability is not_assessed. Create Case/Run records under repository rules when actually tested. Inherited evidence is historical, not2.0.1 execution.
