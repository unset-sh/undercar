---
id: 01a28d58-be08-7af5-a00b-235cf2c96c62
ata: UN-02-03-01-320-001
title: Does task-oriented selection recover evidence missing from UN-02-00-00-320-006?
status: current
scope: unset-sh/undercar
related: [UN-02-00-00-320-006]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/2637712f3f14702cee3eef8cb8a09c552bec8bb8"
    revision: "2637712f3f14702cee3eef8cb8a09c552bec8bb8"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/f3af1ec8d2880cb086f29b5191c5a33f43fa971b/docs/evaluations"
    revision: "f3af1ec8d2880cb086f29b5191c5a33f43fa971b"
---

# Task-oriented development retrieval

## Method

Run `python3 scripts/evaluate-development.py EVAL-017` from the repository root at `4dba147` with both commits and locked dependencies available locally. The [runner](../../scripts/evaluate-development.py) reuses the ten [questions](UN-02-00-00-320-006-questions.csv) and [baseline rows](UN-02-00-00-320-006-results.csv) frozen at S2. It writes separate [results](UN-02-03-01-320-001-results.csv). Only question text goes to the selector. IDs, labels, expected ranges and previous scores have no role in routing.

All conditions use the same S1 snapshot, six approved Markdown files, three hits, 8,192 UTF-8 source bytes excluding line endings and one hop for notes. The baseline used unified BM25. Both new runs use [task selection](../../README.md#assemble-development-context). The code condition also permits the same seven pinned files under src, tests and scripts for every question. The CLI consults them only for location or test cues.

## Results and limits

| Condition | Complete evidence | Partial | Missing implementation evidence | Total source bytes |
| --- | ---: | ---: | ---: | ---: |
| Frozen UN-02-00-00-320-006 | 5/10 | 2 | 3 | 43,242 |
| Task selection, documents | 7/10 | 0 | 3 | 42,824 |
| Task selection, documents and code | 10/10 | 0 | 0 | 42,412 |

All 90 ranges matched Git byte for byte, counting repeated hits. Manual review checked whether the ranges supported each required fact. All responses reached three hits and reported omissions. The largest contained 5,875 source bytes. A complete score means enough evidence for the decision, even if other matches were omitted.

- DEV-004, 006, 009, 012 and 013 retained their original support.
- DEV-007 recovered the earlier budget comparison in `undercar/02-retrieval/UN-02-00-00-320-005-development-retrieval.md:23-29` alongside the limit at `README.md:43`.
- DEV-011 was partial in the baseline. The summary in `undercar/02-retrieval/UN-02-00-00-320-005-development-retrieval.md:27` already said to reproduce the failure and recheck the final candidate. It omitted how to demonstrate the regression. Both task runs added `guidance/references/testing.md:5-7`, which calls for a meaningful failing assertion where practical and rules out setup failures as proof. Both retained final review guidance at `guidance/references/integration.md:5`.
- DEV-005 found normalization before comparison at `scripts/evaluate-development.py:29-32,40-44`. DEV-008 found the cycle guard in `src/notes.rs:98-116`. DEV-010 found both boundary tests at `src/notes.rs:199-229` and `tests/retrieval.rs:286-298`. These claims required code access.

**Development tuning.** The first pass reordered both trailing document slots. It recovered DEV-011 but lost DEV-009's installer permissions and missed DEV-007. We preserved the first two BM25 candidates, prioritized rationale in the third slot and limited non-test code matches to one. The table reports the revised selector on the same questions. This is exploratory evidence, with no estimate of generalization or task completion. Code ranges use lexical matches and approximate declaration boundaries. Review names, conditions and surrounding logic manually at S1. No held-out cases, services or model calls were used.
