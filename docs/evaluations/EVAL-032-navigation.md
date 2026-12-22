---
id: EVAL-032
kind: evaluation
title: What does navigation cost from first clue to verified evidence?
status: proposed
scope: unset-sh/undercar
tags: [navigation, evaluation]
related: [TEST-015]
---

# What does navigation cost from first clue to verified evidence?

[TEST-015](../notes/TEST-015-navigation-cost.md) extends [EVAL-031](EVAL-031-navigation.md) to include preparation. No results yet.

1. Start at the supplied clue. Count manual path selections, headers inspected, repeated reads and lookups. Record dependency-only work separately. Freeze responses before opening the scoring columns.
2. Grade complete, partial or missing against [required facts](EVAL-032-questions.csv). Verify every cited range manually with Git at the specified pin, including code overlap. Record verification work separately. Count unrelated hits and source bytes.
3. For executable arms only, measure discovery and retrieval time and Git calls separately. Mark unavailable measurements unknown. Keep observed rows in EVAL-032-results.csv and label simulations separately. Do not infer speed from a paper trace.

Repeat N7 separately with EVAL-019 denied, then absent. Both roots must stay hidden with indistinguishable public results. With GRAPH-002 denied in N3, REF-001 must stay hidden and REF-002 remain eligible. Check cycles terminate in N5 and N6.

Reject leaks, invalid citations or any worse task grade. Advance only if manual selections fall without increasing unrelated output. Report added reads and bytes. Development data only, no services or inference.
