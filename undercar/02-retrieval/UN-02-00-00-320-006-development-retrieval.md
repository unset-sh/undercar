---
id: 01a28d47-39a8-7edb-a517-82bd84626d76
ata: UN-02-00-00-320-006
title: Can unified local retrieval support development tasks?
status: current
scope: unset-sh/undercar
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/2637712f3f14702cee3eef8cb8a09c552bec8bb8"
    revision: "2637712f3f14702cee3eef8cb8a09c552bec8bb8"
---

# Unified local retrieval

## Method

At `4dba147`, run `python3 scripts/evaluate-development.py EVAL-016` after caching the locked Rust dependencies. The [runner](../../scripts/evaluate-development.py) sends ten [development questions](UN-02-00-00-320-006-questions.csv) to one local BM25 index at S1. The approved paths are the README, installer guide, testing, integration and documentation references, and the UN-02-00-00-320-005 note. The questions, expected ranges, code and tests stay outside the index.

Limit each response to three hits, 8,192 UTF-8 source bytes and one hop. Check [returned ranges](UN-02-00-00-320-006-results.csv) with `git show <source_commit>:<path> | cat -n`. Review whether the hits support all required facts. A related passage alone does not identify a requested implementation or test. Expected code ranges are manual review targets only.

## Results and limits

**Five of ten tasks had all required evidence.** All 30 returned ranges matched Git byte for byte. Four responses combined a note and document passages. Every response reached three hits and reported omitted matches. The largest used 5,687 bytes. Increasing the byte limit alone would not recover the missing hits.

| Evidence | Tasks | Manual review |
| --- | --- | --- |
| Complete | DEV-004, DEV-006, DEV-009 | Repeat-install refusal, visibility beyond one hop and bundle layout with permissions were documented. |
| Complete | DEV-012, DEV-013 | The documentation reference covered placement and format. UN-02-00-00-320-005 distinguished retrieval from task completion. |
| Partial | DEV-007, DEV-011 | The hits gave the current budget but missed the previous comparison, and covered final review but missed regression reproduction. Both missing sources were in the index. |
| Missing implementation evidence | DEV-005, DEV-008, DEV-010 | The hits could not locate CSV normalization, the cycle check in `visible`, or the two byte-limit tests. These require code inspection. |

The CLI returned evidence only. No agent performed the tasks. This batch used one unlinked structured note. Separate regression tests cover one-hop expansion and hidden links. No held-out cases, model calls or services were used. See the [development plan](../../docs/plan.md#development-task-batches).
