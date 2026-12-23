---
id: 01a28d6c-3280-7633-98bb-2c9f9599cd51
ata: UN-02-04-01-410-001
title: Adaptive traversal was missing from a multi-topic review lookup
status: proposed
scope: unset-sh/undercar
tags: [retrieval, adaptive-traversal]
related: [UN-02-04-01-040-001]
batch: pr-94-review
decision: proposed
implementation: drafted
verification: pending
code_revision: f84f7dedf675ee0058b8d4e3f4bde42418a335b7
code_refs:
  - id: S1
    repository: unset-sh/undercar
    revision: 4f25f34b47784a8179ab94a1a1e8f67161fcfe85
    path: src/main.rs
    lines: [762, 775]
---

# Adaptive traversal was missing from a multi-topic review lookup

At the pin above, `--task --include-status proposed` searched all eight files in `docs/notes/` and the Markdown reports UN-02-00-00-320-006, UN-02-03-01-320-001, UN-02-03-01-320-002 and UN-02-03-01-320-003 with no code inputs.

> ok let's review PR #94 before merging. use our new notes and make sure the results, linked records and adaptive traversal plan fit together. keep manual Git verification and held-out cases untouched, no model calls or services yet

Only UN-02-00-00-320-006 returned (2,497 source bytes, `incomplete: false`). The CLI expands only the first ranked note [S1]. The old UN-02-04-01-040-001 title lacked the topic name. Neither observation establishes why UN-02-00-00-320-006 ranked first.

The draft now names adaptive traversal in the [design title](UN-02-04-01-040-001-adaptive-traversal.md) and tags. Check discovery on fresh work before attributing improvement or changing ranking.
