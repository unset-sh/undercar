---
id: EVAL-032
kind: evaluation
title: What does navigation cost from first clue to verified evidence?
status: proposed
scope: unset-sh/undercar
tags: [navigation, evaluation]
related: [TEST-015, EVAL-031]
---

# What does navigation cost from first clue to verified evidence?

[TEST-015](../notes/TEST-015-navigation-cost.md) extends [EVAL-031](EVAL-031-navigation.md) to include preparation. No results yet.

1. Start at the supplied clue. Count each extra path chosen manually once per task. Count header reads, repeats and index setup in both arms. Record dependency-only work separately. Freeze responses before opening the scoring columns.
2. Grade complete, partial or missing against [required facts](EVAL-032-questions.csv). Verify every cited range manually with Git at the specified pin, including code overlap. Record verification work separately. Count unrelated hits and source bytes.
3. Paper traces assess feasibility only. Leave unobserved grades, bytes and timing unknown. Later, run matched executable pairs and measure discovery and retrieval time and Git calls separately. Save observed rows in EVAL-032-results.csv.

Repeat N7 separately with EVAL-019 denied, then absent. Both roots must stay hidden with indistinguishable public results. With GRAPH-002 denied in N3, REF-001 must stay hidden and REF-002 remain eligible. Check cycles terminate in N5 and N6.

Reject leaks, invalid citations or any worse task grade. Require all six executable pairs before adoption. Total manual selections must fall without more unrelated hits. Report added reads and bytes. Development data only, no services or inference.
