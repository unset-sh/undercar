---
id: GRAPH-002
kind: concept-map
title: How does a question lead to a Git file read?
status: current
scope: unset-sh/undercar
tags: [code-search]
related: [REF-001, REF-002]
---

# How does a question lead to a Git file read?

A question controls **when** files are opened. The approved paths and Git snapshot determine **what** can be read.

- Location or test cue → first code load → [REF-002](REF-002-code-loading.md)
- Each approved path → extension and regular-file checks → [REF-001](REF-001-code-eligibility.md)

A successful document question alone tells you nothing about whether an approved code path will pass validation.
