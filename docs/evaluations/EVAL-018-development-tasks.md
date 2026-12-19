---
id: EVAL-018
kind: evaluation
title: Does task selection support fresh development decisions?
status: proposed
scope: unset-sh/undercar
related: [EVAL-017]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
---

# Fresh development tasks

Planned offline batch. Freeze the [six questions](EVAL-018-questions.csv), scope and scoring before retrieval. Use the unchanged CLI and sources at S1. These are development cases. Keep held-out material excluded.

## Comparison

Run each question once per condition. Pass only the question text to the selector.

1. Unified BM25 over README.md, docs/local-installation.md, guidance/references/retrieval.md, guidance/references/testing.md and the Markdown reports for [EVAL-016](EVAL-016-development-retrieval.md) and [EVAL-017](EVAL-017-task-context.md).
2. Task mode over exactly those documents.
3. Task mode with the same documents plus src/main.rs, src/task.rs, src/notes.rs, src/passages.rs, tests/retrieval.rs, scripts/install-bundle.ts, scripts/install-bundle.test.ts and scripts/evaluate-development.py for every question.

Keep the same three hits, 8,192 UTF-8 source bytes excluding line endings and one note hop per response. Save all 18 outputs before scoring. Use the EVAL-017 results CSV format. No retries, tuning, model calls or services.

## Manual scoring

| Task | Evidence needed to act |
| --- | --- |
| DEV-014 | Locate the extension check, identify the documented language list and preserve repository-relative regular files at the pin. |
| DEV-015 | Explain lazy loading on a location cue and the missing-path error during Git lookup. |
| DEV-016 | Locate the splitter and explain that 64-line chunks can divide a declaration. |
| DEV-017 | Identify the rollback test, preserved old bytes and verification of the original hash on return. |
| DEV-018 | Reject the premise using the explicit no-cleanup policy. An empty response cannot establish this. A preservation test supports the correction. |
| DEV-019 | Distinguish 10/10 evidence coverage with code from task completion and disclose tuning on the same batch. |

Score complete, partial or missing from the hits alone. Accept equivalent evidence at S1. Record unrelated code slots and misleading matches separately, especially on DEV-018. Then manually check each citation and qualification with `git show <S1>:<path> | cat -n`. Verification cannot supply missing facts.

Compare document selection against unified search and code access against documents alone. Report per-task gains, regressions and bytes. Investigate recurring gaps or material errors before adjusting the selector. This batch measures evidence sufficiency only.
