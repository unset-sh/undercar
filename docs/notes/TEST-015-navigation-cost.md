---
id: TEST-015
kind: test-scenario
title: Does resolving permitted dependencies reduce navigation work?
status: proposed
scope: unset-sh/undercar
tags: [navigation, evaluation]
related: [DSG-020]
sources:
  - id: S1
    revision: "8ddc5d04cae819e20d69ea103a15aa1667664d0c"
    url: "https://github.com/unset-sh/undercar/tree/8ddc5d04cae819e20d69ea103a15aa1667664d0c"
  - id: S2
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
    url: "https://github.com/unset-sh/undercar/blob/55c94e27d72300284ac708f77f64c910f7f69903/src/main.rs#L259-L266"
---

# Does resolving permitted dependencies reduce navigation work?

Use the [six development tasks](../evaluations/EVAL-032-questions.csv) once per arm. Freeze inputs before scoring. Supply only route, start and question. Resolve IDs to their unique Markdown paths under docs/notes or docs/evaluations [S1]. Approve REF-001/002, GRAPH-002, DSG-011 and EVAL-019/021/022/023/024/030. For N4 start with the three code notes and separately approve only src/main.rs [S2].

Compare manual path discovery with [automatic preparation](DSG-020-permitted-dependencies.md) from identical starts and empty caches. In the baseline, follow headers manually and supply the needed paths to the existing CLI. Trace the candidate on paper using the same roots, ranking and direct links. Record unsupported behavior. The current CLI can rank extra input paths. Never score that as isolated automatic resolution.

Use document-only task search, direct ID lookup or range lookup as listed. Keep one request, one output hop, 8,192 source bytes and existing route limits. No retries or tuning. See [scoring and controls](../evaluations/EVAL-032-navigation.md).
