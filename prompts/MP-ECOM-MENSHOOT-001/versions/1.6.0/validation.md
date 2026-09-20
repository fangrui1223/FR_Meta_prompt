# 1.6.0 Validation

Stable references: MP-ECOM-MENSHOOT-001@1.6.0#zh-CN and MP-ECOM-MENSHOOT-001@1.6.0#en-US.
Date: 2026-09-20. Lifecycle: draft. Parent: 1.5.0.

## Executed local checks
- scripts/Test-PromptRepository.ps1: 4127 checks, 0 warnings, 0 errors.
- PowerShell 7.6.5 Test-Json with resume-packet.schema.json: 8 synthetic shape cases passed. A complete synthetic packet was accepted; unknown protocol, missing batch_lock, a recursive root packet key, outputs_per_call=2, an invented human-decision enum, an incomplete approval and a 1.5.0 packet reference were rejected.
- All JSON files under the new version parse; all Manifest supporting paths exist; bilingual stable references, draft status and recorded SHA-256 hashes match.
- All four legacy input templates are byte-identical to 1.5.0.
- All 44 inherited evidence files are byte-identical to the parent. They remain historical evidence. A version-local .gitattributes rule prevents automatic newline conversion under evidence/; all 18 non-image staged blobs retain exact bytes, and all 26 image files are staged as Git LFS pointers with matching SHA-256 content hashes.
- Parent 1.5.0 has no changes against HEAD.
- Section2 photography constraints are unchanged in both languages.
- Bilingual review covers explicit approval versus praise, same-call continuation, approval-only behavior, real attachments, automatic revision/invalidation, candidate mappings, acceptance bookkeeping, exact retries and legacy compatibility.

## Limits
Schema cases check data shape only. They do not execute a model, prove attachment receipt, verify human authorization, validate runtime state transitions or measure visual quality. No actual RunningHub call, reasoning-model run or image generation was performed for 1.6.0. The 20 cases in test-protocol.zh-CN.md / test-protocol.en-US.md remain planned model/workflow acceptance tests. No new Case, Run, scores, time-saving percentage or stability rate was created.

This is an ordinary non-resource family: no action/fit card binding or resource compilation is required. No resource freshness claim is made. The version remains untested, unreleased and unrecommended.
