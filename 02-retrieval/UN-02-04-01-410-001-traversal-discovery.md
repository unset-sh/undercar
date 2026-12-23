---
id: 01a28d6c-3280-7633-98bb-2c9f9599cd51
code: UN-02-04-01-410-001
title: "Adaptive traversal was missing from a multi-topic review lookup"
status: proposed
by: agent
files: [src/main.rs]
verified: 2026-12-19 at f84f7de
---

# Adaptive traversal was missing from a multi-topic review lookup

At commit `f84f7de`, `--task --include-status proposed` searched all eight files in `docs/notes/` and the Markdown reports UN-02-00-00-320-006, UN-02-03-01-320-001, UN-02-03-01-320-002 and UN-02-03-01-320-003 with no code inputs.

> ok let's review PR #94 before merging. use our new notes and make sure the results, linked records and adaptive traversal plan fit together. keep manual Git verification and held-out cases untouched, no model calls or services yet

Only UN-02-00-00-320-006 returned (2,497 source bytes, `incomplete: false`). The CLI expands only the first ranked note ([src/main.rs:774-787](https://github.com/unset-sh/undercar/blob/c7b68d26d14f06bea18112e22d2bf4f35af76d6f/src/main.rs#L774-L787)). The old UN-02-04-01-040-001 title lacked the topic name. Neither observation establishes why UN-02-00-00-320-006 ranked first.

The draft now names adaptive traversal in the [design title](UN-02-04-01-040-001-adaptive-traversal.md) and tags. Check discovery on fresh work before attributing improvement or changing ranking.
