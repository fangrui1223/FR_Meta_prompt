# 1.6.0 task templates
Reference: MP-ECOM-MENSHOOT-001@1.6.0#en-US.

Prefer the two text templates:
- quick-start.en-US.txt: enter the actual image model; requirements/details are optional.
- next-turn.en-US.txt: paste the latest complete resume_packet and enter OPERATION; do not maintain packet internals.

Equivalent quick-start-template.json and resume-turn-template.json are provided. unknown, empty strings and null are placeholders, not real models, operations or valid packets. Replace bracketed text instructions. Detail notes may be omitted/blank initially; omission during continuation inherits the current declaration.

Example operations:
- Approve primary candidate 2 as A01 and continue to validation.
- Approve validation candidate 1 and complete the set.
- Approve primary candidate 2 only; do not continue yet.
- Inspect these results and retain previous accepted shots.
- Accept 03-2 and 04-1; produce two identical-condition retries for 05.
- Add Image5: neckline detail, and regenerate the primary. (Use the actual position.)
Short candidate names must resolve uniquely. When filenames change, add "file xxx corresponds to R1-01-2." These examples are not actual user approval.

Four original JSON files remain for legacy integrations:
- batch-template.json: legacy PLAN form.
- continuation-template.json: legacy EXPAND/VERIFY with real approval and prior output.
- validation-approval-template.json: legacy validation fragment.
- review-template.json: legacy review form; retain existing approval/acceptance records correctly.
Simple entry eliminates manual assembly of these fragments. Do not combine a valid new packet with a conflicting empty legacy form.

resume-packet.schema.json describes generated packet structure; users never fill it. Keep unknown regions explicit; inventories do not prove receipt. New-protocol packets use this version. Complete 1.5.0 prior output may migrate via the legacy contract, asking only for genuinely missing dependencies.
