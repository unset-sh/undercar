---
id: 01a28d6c-3280-794b-9c45-118cff125125
code: UN-02-03-01-020-001
title: "How does a question lead to a Git file read?"
status: archived
archived: {from: current, reason: "Only repeated what the code shows. The type was retired on 23 December 2026"}
by: agent
---

# How does a question lead to a Git file read?

A question controls **when** files are opened. The approved paths and Git snapshot determine **what** can be read.

- Location or test cue → first code load → [UN-02-03-01-030-002](UN-02-03-01-030-002-code-loading.md)
- Each approved path → extension and regular-file checks → [UN-02-03-01-030-001](UN-02-03-01-030-001-code-eligibility.md)

A successful document question alone tells you nothing about whether an approved code path will pass validation.
