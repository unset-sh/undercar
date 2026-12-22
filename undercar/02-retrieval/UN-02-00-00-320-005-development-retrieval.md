---
id: 01a28d3f-2b28-7aab-986f-85c9d8da5699
ata: UN-02-00-00-320-005
title: Does a larger retrieval budget help with development questions?
status: current
scope: unset-sh/undercar
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/f811a3df07644cc9a3d4a31f2bb82c80d61dfc6b"
    revision: "f811a3df07644cc9a3d4a31f2bb82c80d61dfc6b"
---

# Development retrieval

## Method

Compare ordinary BM25 at 4,096 and 8,192 source bytes with up to three passages per question and unchanged 4,096-byte grouping. The [runner](../../scripts/evaluate-development.py) searches four approved Markdown files at S1. Only the [questions](UN-02-00-00-320-005-questions.csv) go to search. Expected ranges guide manual review.

From the repository root at `4dba147`, run `python3 scripts/evaluate-development.py` with the locked Rust dependencies cached locally. This refreshes the [current results](UN-02-00-00-320-005-results.csv) at 8,192 bytes. Compare each returned range with `git show <source_commit>:<path> | cat -n`. Check that the evidence supports the required action and its conditions.

## Results and limits

All nine returned passages matched Git. Both limits supplied the evidence needed for all three questions.

- DEV-001 — Confirm no installer is active before removing only the interrupted attempt’s leftovers.
- DEV-002 — Withhold the referring note because its header could reveal a restricted ID.
- DEV-003 — Reproduce the failure where practical, verify the fix and recheck the final candidate.

Only DEV-002 changed its third passage, raising the total from 3,555 to 4,712 bytes without adding necessary evidence. This batch measures retrieval. It does not establish whether an agent completed the tasks. See the [pilot plan](../../docs/plan.md#development-task-batches).
