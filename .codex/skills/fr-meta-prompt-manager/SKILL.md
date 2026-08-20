---
name: fr-meta-prompt-manager
description: Manage the streamlined FR Meta Prompt repository workflow when the user asks to 收件/import an inbox package, evaluate a Run, create the next bilingual prompt version from an evaluation, or commit pending records. Use only for the FR_Meta_prompt project; do not activate for generic prompt writing outside this repository.
---

# FR Meta Prompt Manager

Operate in the `FR_Meta_prompt` repository and obey its `AGENTS.md`. Announce the selected mode in commentary before it causes file changes.

Use the user's natural command to select exactly one mode:

- **收件 / intake**: read [references/workflow.md](references/workflow.md#quick-intake), then run `scripts/Invoke-QuickIntake.ps1`. Import and validate only. Do not inspect images for quality, score, analyze, stage, or commit.
- **评估 / evaluate**: read [references/workflow.md](references/workflow.md#evaluate-a-run). Perform evidence-backed visual review, preserve human authority, validate, update local state, then commit the evaluated Run.
- **按评估创建下一版 / iterate**: read [references/workflow.md](references/workflow.md#iterate-a-prompt-version). Create an immutable bilingual draft from the confirmed parent, update local active context, validate, then commit.
- **提交待处理记录 / submit**: read [references/workflow.md](references/workflow.md#commit-pending-intakes). Commit only the explicitly pending imported records; do not invent an evaluation.

Resolve metadata in this order:

1. Explicit facts in the user's current message.
2. `info.txt` inside the package.
3. `.fr-meta-prompt/state.json` active context.
4. `config/fr-meta-prompt-workflow.json` defaults or registered latest draft.

Record lower-priority conflicts as warnings without blocking intake when the selected reference is valid. Stop only for an invalid/unregistered Prompt reference, duplicate shot numbers, unusable images, ambiguous reference-role inputs, or an overwrite target.

Never delete inbox files. Never commit during quick intake. Keep final responses short and report the stable Prompt, Case, or Run references created or used.
