# 1.6.0 retest protocol

Reference: MP-ECOM-MENSHOOT-001@1.6.0#en-US. These are planned model/workflow acceptance cases, not passed tests.

Save the master, operation, input/output packets, actual image order, real node model, copied prompt and results in separate directories. Validate reasoning transitions before visual generation. No actual images means no visual pass.

| Case | Expected |
| --- | --- |
| Four-image start | Two identical-prompt single-candidate tasks, four inputs, no forced details. |
| Independent continuation | Master+packet+operation+real images restore state without hidden context. |
| Approve and continue | Bindable current result; record approval and produce next-stage tasks in the same call. |
| Approve only | Record the decision, image_tasks=[], no automatic continuation. |
| Vague/empty input | Praise, upload-only or packet-only input does not approve or create tasks. |
| Validation to batch | Valid A01/V01/backend; N+1 generation inputs, fill only03–08 when01/02 count. |
| Missing attachments | Names in the packet cannot prove receipt of A01/V01; block dependent tasks. |
| Ambiguous mapping | Ask the specific file/candidate correspondence, never guess. |
| Old revision | Do not reuse old approval or count old-revision accepted images. |
| Changed originals | Increment once, archive invalidated approvals and return to PLAN with new candidates. |
| Exact retry | Same prompt/inputs/parameters, new IDs and repeat_of_task_id, unchanged revision. |
| Missing retry template | Request original prompt/parameters rather than calling a summary rewrite identical. |
| Duplicate approval | Reuse pending IDs without duplicate records; no global deduplication claim for old packets. |
| Changed A01/backend | Invalidate validation, return to VERIFY and retain other expansions pending reinspection. |
| Acceptance/failures | Separate not_generated, generation_failed and rejected_output; count valid human acceptance. |
| Legacy forms | Complete1.5.0 input retains original paths/approval and gains a packet; no empty-value resets. |
| Mixed-input conflict | Report conflicting fields rather than silently overwriting. |
| Unknown geometry | Retain evidence/unknown/uncertain; unreadable detail does not force extra images. |
| Complete packet | Schema-valid, consistent with top-level output, nonrecursive, resolvable mappings. |
| Reference regression | Zero/one/many details keep order, A01 atN+1, V01 analysis-only, no count/dimension fields. |

resume-packet.schema.json checks shape only, not receipt, human authorization, transitions or visual fidelity. Record static and model tests separately. Unexecuted cases are not passes; no stability rate without enough equivalent repeats.
