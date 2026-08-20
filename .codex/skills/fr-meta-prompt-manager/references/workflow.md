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
├─ 01.png ... 09.png       one or any subset, original shot numbers retained
├─ prompts.md              optional
├─ info.txt                optional
└─ references/             optional for a new or changed Case
   ├─ 01-identity-*.ext
   ├─ 02-product-*.ext
   ├─ 03-styling-*.ext
   └─ 04-style-*.ext
```

The legacy `references/identity`, `product`, `styling`, and `style` role directories remain supported. Do not mix a role directory with flat prefixed files for the same role.

Quick intake creates or reuses a Case, creates a Run and contact sheet, records prompt-artifact completeness, updates the registry and local active context, and runs repository validation. It does not analyze image quality, fill AI scores, stage files, or commit. Missing `prompts.md` is allowed and recorded as `missing`.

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

1. Resolve the parent from the explicit user reference, otherwise from `last_evaluated_run_id`, then from `active_prompt_reference`. Always report the full parent reference.
2. Create a new immutable bilingual draft with `scripts/New-MetaPromptVersion.ps1 -WhatIf` followed by the real run. Do not edit a released or historical version in place.
3. Modify `zh-CN` first and synchronize the optimized `en-US` version. Update manifest, hashes, family README, CHANGELOG, registry, and blueprint.
4. Retain the active language when setting the new version active:

```powershell
& .\.codex\skills\fr-meta-prompt-manager\scripts\Update-WorkflowState.ps1 `
  -PromptReference 'MP-...@<new-version>#<active-language>'
```

5. Validate and commit automatically. Creating a draft does not release or recommend it.

## Commit pending intakes

Trigger example: `提交待处理记录`.

Read `.fr-meta-prompt/state.json`, verify every `pending_run_id`, run repository validation, stage only those Runs plus their newly created Cases and registry/blueprint records, verify Git LFS, then commit. Do not create analysis or scores merely to make templates non-empty. Remove committed Run IDs from local pending state.

## Active context and conflicts

- Tracked defaults: `config/fr-meta-prompt-workflow.json`.
- Local ignored state: `.fr-meta-prompt/state.json`.
- A package containing `references/` creates or reuses a Case by content signature and makes it active unless the user explicitly supplies a different Case reference.
- A newly created Prompt version becomes active while retaining the last active language.
- Explicit user facts override conflicting `info.txt` values. Preserve the original `info.txt` and write an audit warning rather than rewriting source evidence.
- Never remove or rename source inbox files.
