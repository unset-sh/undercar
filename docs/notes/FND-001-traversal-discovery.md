---
id: FND-001
kind: finding
title: Adaptive traversal was missing from a multi-topic review lookup
status: proposed
scope: unset-sh/undercar
tags: [retrieval, adaptive-traversal]
related: [DSG-003]
batch: pr-94-review
decision: proposed
implementation: drafted
verification: pending
code_revision: f84f7dedf675ee0058b8d4e3f4bde42418a335b7
code_refs:
  - id: S1
    repository: unset-sh/undercar
    revision: f84f7dedf675ee0058b8d4e3f4bde42418a335b7
    path: src/main.rs
    lines: [269, 282]
---

# Adaptive traversal was missing from a multi-topic review lookup

At the pin above, `--task --include-status proposed` searched all eight files in `docs/notes/` and the EVAL-016 through EVAL-019 Markdown reports with no code inputs.

> ok let's review PR #94 before merging. use our new notes and make sure the results, linked records and adaptive traversal plan fit together. keep manual Git verification and held-out cases untouched, no model calls or services yet

Only EVAL-016 returned (2,497 source bytes, `incomplete: false`). The CLI expands only the first ranked note [S1]. The old DSG-003 title lacked the topic name. Neither observation establishes why EVAL-016 ranked first.

The draft now names adaptive traversal in the [design title](DSG-003-adaptive-traversal.md) and tags. Check discovery on fresh work before attributing improvement or changing ranking.
