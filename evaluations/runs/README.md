# Evaluation Runs

每个 Run 是一次事实记录，不做原地版本升级。

```text
RUN-YYYYMMDD-NNN/
├─ run.json
├─ reasoning-output/
│  ├─ complete-output.md
│  └─ individual-prompts/
├─ generated-images/
├─ contact-sheet.jpg
└─ evaluation/
   ├─ ai-score.json
   ├─ human-score.json
   └─ review.md
```

Run 可以是 `partial` 或 `full`。只有生成过的机位才需要图片，缺少机位必须在 `run.json` 中说明状态。
