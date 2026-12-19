---
id: EVAL-019
kind: evaluation
title: Can the local CLI retrieve the first code notes?
status: current
scope: unset-sh/undercar
tags: [code-search]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/8346799ef7223af1bc964f49b3533d03fef53917/docs/notes"
    revision: "8346799ef7223af1bc964f49b3533d03fef53917"
---

# Can the local CLI retrieve the first code notes?

The unchanged CLI retrieved evidence for one maintenance question with a single note. We searched the eight Markdown files in `docs/notes/` at S1 using `--task`, default statuses and no code paths.

> If I rename a Python module, when will task search notice an outdated approved path?

Only REF-002 came back (1,179 source bytes). It explains the loading trigger and missing-path error. With default status filtering, just three of eight notes were eligible. This checks one example, not general ranking quality.

Exact lookup with proposed status enabled resolved all eight IDs. With the three current files alone, GRAPH-002 returned itself and both references in 3,021 bytes. Omitting REF-002 from the approved paths withheld the map entirely. Starting at REF-001 returned the map but stopped before REF-002 as expected.

All returned bodies matched Git at S1. We manually checked the underlying file restrictions and loading logic at the separate revision in the REF headers. The proposed designs and tests remain unimplemented.
