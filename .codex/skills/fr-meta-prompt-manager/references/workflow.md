# FR Meta Prompt Manager Workflow

## Quick intake

Trigger examples: `收件 inbox/test-007`, `帮我导入 inbox/test-007`.

Run from the repository root:

```powershell
& .\.codex\skills\fr-meta-prompt-manager\scripts\Invoke-QuickIntake.ps1 `
  -InboxPath '.\inbox\test-007'
```

Pass `-PromptReference`, `-CaseReference`, `-ReasoningModel`, `-ImagePlatform`, or `-ImageModel` only when the user explicitly overrides them. The wrapper applies user arguments before `info.txt`, active state, and tracked defaults.

Accepted package:

```text
inbox/<name>/
├─ 01.png ... 60.png       one or any subset within this Run's declared output total
├─ prompts.md              optional
├─ info.txt                optional; may declare `收件输出总数`
└─ references/             optional; any count when roles are explicit
   ├─ roles.json           preferred for custom or nonstandard roles
   └─ <role-aware image files>
```

The legacy `references/identity`, `product`, `styling`, and `style` role directories remain supported. Do not mix a role directory with flat prefixed files for the same role. A Prompt Manifest's reference and output counts are intake defaults and compatibility advice, not universal hard requirements. Explicit per-Run output totals and explicit reference roles win. When no references are supplied, intake creates an unlinked Run and does not create or reuse a Case. Ambiguous reference roles still block intake.

Quick intake creates or reuses a Case when references are supplied, creates a Run and contact sheet, records prompt-artifact completeness, updates the registry and local active context, and runs repository validation. It does not analyze image quality, fill AI scores, stage files, or commit. Missing `prompts.md` and missing model metadata are allowed and recorded for later completion.

Return only the new Run reference, resolved Prompt and Case, coverage, prompt-artifact status, and `pending commit` state.

## Evaluate a Run

Trigger example: `评估 RUN-YYYYMMDD-NNN，重点看02—05`.

1. Read `registry.json`, the Run's `run.json`, the linked Case, the referenced Prompt manifest and requested language, actual standalone prompts, contact sheet, and generated images needed for the review.
2. Separate failures into meta-prompt, reasoning-output, and image-generation layers. Treat user qualitative observations as final authority and AI scoring as advisory.
3. Write `evaluation/ai-score.json` and `evaluation/review.md`. Leave numerical human scoring empty unless the user supplies it; record confirmed qualitative observations in the review.
4. Update the Run evaluation summary and blueprint. Run `scripts/Test-PromptRepository.ps1`.
5. Mark the Run evaluated and remove it from pending intake state:

```powershell
& .\.codex\skills\fr-meta-prompt-manager\scripts\Update-WorkflowState.ps1 `
  -LastEvaluatedRunId 'RUN-YYYYMMDD-NNN' `
  -RemovePendingRunId 'RUN-YYYYMMDD-NNN'
```

6. Stage only the evaluated Run and directly related registry/blueprint files, verify Git LFS, and commit automatically. Do not include unrelated worktree changes.

## Iterate a Prompt version

Trigger example: `按这次评估创建下一版`.

1. Resolve the parent from the explicit user reference, otherwise from `last_evaluated_run_id`, then from `active_prompt_reference`. Always report the full parent reference. Resource maintenance uses the independent card specification; a new Prompt version does not automatically revise that specification.
2. Run `scripts/New-MetaPromptVersion.ps1 -WhatIf` followed by the real run. The script detects resource-bound parents and routes them through the desktop's shared compiler. It resolves the selected stable card/set IDs to current content, checks readiness and compatibility, renders both languages, and rechecks dependencies before registration. Never clone the old generated resource paragraphs or resource lock manually. If the executable is elsewhere, pass `-YuancipuExecutable '<absolute desktop exe path>'`.
3. If the parent has no explicit resource binding, stop and ask the user to resolve the selection in “组合与融合”; do not infer cards from a long prompt. If any selected current card/set is missing, deleted, pending information, pending image review, or incompatible, stop with the exact ID and reason. Never fall back to an old revision or silently remove or replace a selected resource. Changes to an action set use its current members and order.
4. For a newly created resource draft, edit only `source/rules/zh-CN/` and the semantically synchronized `source/rules/en-US/`. These are the new version's non-resource rule sources; `source/modules/`, full Prompt files, resource paragraphs, and dependency locks are generated outputs. Finish the changes with `scripts/Complete-MetaPromptVersion.ps1 -PromptId '<ID>' -Version '<new-version>'`. This rebuilds with the current resources, including cards changed after the initial draft creation, and rejects a concurrent dependency change. For an ordinary non-resource parent, keep the existing Chinese-first bilingual edit workflow.
5. Update manifest, hashes, family README, CHANGELOG, registry, and blueprint as applicable. Synthesize `manifest.json.iteration_record` from the user's explicit requests, confirmed evaluation evidence, and the final actual diff: a concrete `reason`, factual `solved_issues`, and known `remaining_issues`. Do not copy the parent summary or claim an unverified visual fix. The Manifest is the original record; later UI text overrides stay in `management.json`.
6. Run `scripts/Test-PromptRepository.ps1`. For the new resource version, also run `scripts/Test-MetaPromptResourceFreshness.ps1 -PromptId '<ID>' -Version '<new-version>'` immediately before the completion report, active-context update, and commit. A failed freshness check blocks completion; rebuild and check again. This is a single-target completion gate: do not apply current-resource freshness requirements retrospectively to all historical products.
7. Retain the active language when setting the new version active:

```powershell
& .\.codex\skills\fr-meta-prompt-manager\scripts\Update-WorkflowState.ps1 `
  -PromptReference 'MP-...@<new-version>#<active-language>'
```

8. Commit automatically after all applicable checks pass, staging only this iteration's files. Creating a draft does not release or recommend it. Report the actual resource revisions adopted and both stable Prompt references for a resource version.

## Commit pending intakes

Trigger example: `提交待处理记录`.

Read `.fr-meta-prompt/state.json`, verify every `pending_run_id`, run repository validation, stage only those Runs plus their newly created Cases and registry/blueprint records, verify Git LFS, then commit. Do not create analysis or scores merely to make templates non-empty. Remove committed Run IDs from local pending state.

## Active context and conflicts

- Tracked defaults: `config/fr-meta-prompt-workflow.json`.
- Local ignored state: `.fr-meta-prompt/state.json`.
- A package containing `references/` creates or reuses a Case by content signature and makes it active unless the user explicitly supplies a different Case reference. A package without references may create an unlinked Run.
- A newly created Prompt version becomes active while retaining the last active language.
- Explicit user facts override conflicting `info.txt` values. Preserve the original `info.txt` and write an audit warning rather than rewriting source evidence.
- Never remove or rename source inbox files.
