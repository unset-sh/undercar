---
id: 01a28d6c-3280-77e7-a491-d3d73c916be0
ata: UN-02-03-01-320-003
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

Only UN-02-03-01-030-002 came back (1,179 source bytes). It explains the loading trigger and missing-path error. With default status filtering, just three of eight notes were eligible. This checks one example, not general ranking quality.

Exact lookup with proposed status enabled resolved all eight IDs. With the three current files alone, UN-02-03-01-020-001 returned itself and both references in 3,021 bytes. Omitting UN-02-03-01-030-002 from the approved paths withheld the map entirely. Starting at UN-02-03-01-030-001 returned the map but stopped before UN-02-03-01-030-002 as expected.

All returned bodies matched Git at S1. We manually checked the underlying file restrictions and loading logic at the separate revision in the REF headers. The proposed designs and tests remain unimplemented.
