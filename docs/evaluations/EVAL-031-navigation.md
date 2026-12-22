---
id: EVAL-031
kind: evaluation
title: Which starting clue saved context?
status: current
scope: unset-sh/undercar
tags: [navigation, retrieval]
related: [GRAPH-002]
sources:
  - id: S1
    revision: "1bd2e43c4e6f67da039edb1e58335ab825e55b21"
    url: "https://github.com/unset-sh/undercar/tree/1bd2e43c4e6f67da039edb1e58335ab825e55b21"
  - id: S2
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
---

# Which starting clue saved context?

Across [two questions](EVAL-031-questions.csv), all six [results](EVAL-031-results.csv) supported the required facts in [TEST-014](../notes/TEST-014-navigation.md). Search and ID lookup each returned 3,021 source bytes total. Known ranges returned 1,303 (56.9% less) by omitting headers and the N1 map. With GRAPH-002 omitted, the separate REF-001 read returned zero hits and flagged incomplete.

Manual Git checks matched [eligibility](../notes/REF-001-code-eligibility.md) lines 24–28 and [loading](../notes/REF-002-code-loading.md) lines 28–30 [S1] to src/main.rs lines 40–64 and 259–266 and src/task.rs lines 34–47 [S2].

Use a pinned range when already known. These two familiar tasks measure returned source bytes only. Finding a range, runtime, token cost and larger collections remain unmeasured.
