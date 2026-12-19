---
id: EVAL-023
kind: evaluation
title: Did raising the task hit limit recover missing evidence?
status: current
scope: unset-sh/undercar
tags: [retrieval]
related: [EVAL-022]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/81520d49db3ab050fd3b8fbc732ddf54987f05b4"
    revision: "81520d49db3ab050fd3b8fbc732ddf54987f05b4"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
---

# Did raising the task hit limit recover missing evidence?

## Method

[TEST-005](../notes/TEST-005-task-hit-limit.md) replayed [EVAL-018](EVAL-018-development-tasks.md) condition 3 once per arm using [DEV-014–019](EVAL-018-questions.csv) from [S1] against documents and code at [S2]. Disposable builds [S1] varied only the two output checks in `src/notes.rs`. Ranking, code quotas, access, one hop and 8,192 source bytes stayed fixed. We froze all 12 responses before scoring.

## Results and limits

| Cap | Hits | Bytes | Complete | Partial | Missing |
| --- | ---: | ---: | ---: | ---: | ---: |
| 3 | 18 | 28,438 | 4 | 2 | 0 |
| 6 | 30 | 47,022 | 4 | 2 | 0 |

All six prefixes matched. Every response flagged omissions. The 12 extra hits cost 65.3% more source bytes. Rollback guidance corroborated DEV-017, but no grade changed. DEV-014 still lacked the documented language list (`README.md:53`). DEV-015 still lacked the loading trigger (`src/main.rs:259–266`) [S2].

We manually checked support and matched all 48 ranges against Git [S2]. Temporary outputs were discarded. This batch measured evidence coverage only. It gives no reason to target six or assume three is optimal.
