# RunningHub: 1.6.0 simplified operation
Reference: MP-ECOM-MENSHOOT-001@1.6.0#en-US. Draft, not model-tested.

Keep the complete prompt.en-US.md in the reasoning node. Every independent call includes the master and actual images; continuations add the latest resume_packet and current OPERATION. Text state cannot replace images.

1. Initially connect Image1 identity, Image2 the front/back composite once, Image3 styling, Image4 setting. Use quick-start.en-US.txt and enter the actual node model. Defaults remain eight images, zh-CN output, no details; request OUTPUT_LANGUAGE=en-US if desired.
2. Append optional details after Image4 and declare actual positions/regions/focus. Omitted continuation notes inherit previous declarations; keep connecting those originals.
3. Read operator_summary, copy the referenced complete image_tasks[i].prompt and connect all N input_images. Identical candidates use the same prompt twice, one image per call. Save the result-to-display_id/candidate_id mapping. Planned tasks are not proof of execution.
4. Use next-turn.en-US.txt with the latest entire resume_packet object and "Approve primary candidate 2 as A01 and continue to validation." Supply N originals followed by the selected actual A01. If downloaded filenames differ, explicitly map the result to its candidate. This call records approval and produces VERIFY tasks.
5. With the next latest packet, say "Approve validation candidate 1 and complete the set." The reasoning node receives originals+A01+actual V01. Generation receives originals+A01 only, never V01. This call records validation and produces BATCH tasks.
6. For review, provide the latest packet and real candidates with file-to-candidate mappings. Request review or explicitly "Accept 03-2 and 04-1; regenerate 05." AI recommendations never become human acceptance.
7. Identical retry: "Generate two more for shot04 under identical conditions." Added evidence: "Add Image5: neckline detail, and regenerate the primary" (use the actual next index if details already exist). The workflow increments revision, invalidates old approvals and returns to PLAN automatically, preserving old results. Explicitly identify replacements/removals.

Without workflow wiring, copying packets, connecting images, executing nodes and saving results remain manual. Use only the latest packet; archive earlier ones. Never put the whole response inside it or manually edit revision/approvals/accepted shots. Approval without continuation does not advance execution; praise is not approval. A packet without an operation creates no tasks.

Duplicate approval returns existing pending tasks with reuse_existing; do not rerun completed tasks. An explicit retry creates new candidates. Old packets cannot reveal external progress. Report actual model changes and repeat expansion validation; a different A01 needs its own approval and validation.

Unreadable detail does not force extra images; unknown/uncertain is not a pass. Resolve only actual missing attachments, candidate mappings or approvals. Reference-count limits and output dimensions remain unnecessary input; set dimensions in the image node.
