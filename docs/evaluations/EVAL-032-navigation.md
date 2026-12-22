---
id: EVAL-032
kind: evaluation
title: What does navigation cost from first clue to verified evidence?
status: current
scope: unset-sh/undercar
tags: [navigation, evaluation]
related: [EVAL-031]
sources:
  - id: S1
    revision: "8ddc5d04cae819e20d69ea103a15aa1667664d0c"
    url: "https://github.com/unset-sh/undercar/tree/8ddc5d04cae819e20d69ea103a15aa1667664d0c"
  - id: S2
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
    url: "https://github.com/unset-sh/undercar/blob/55c94e27d72300284ac708f77f64c910f7f69903/src/main.rs#L259-L266"
---

# What does navigation cost from first clue to verified evidence?

## Paper walkthrough

The [six tasks](EVAL-032-questions.csv) in [TEST-015](../notes/TEST-015-navigation-cost.md) required **10 extra manual path selections** beyond supplied starts. The [trace](EVAL-032-paper-trace.csv) counts 20 distinct headers summed per task, with 10 unique across tasks. Zero extra manual selections is a projection assuming successful automatic resolution. Header reads, setup cost, speed, answer grades and bytes remain unmeasured.

N4 already had the three relevant notes. REF-002 overlaps the approved loading loop [S2]. N5 and N6 each add one counterpart before revisiting the start. N8 needs one direct target and three deeper headers for visibility.

**N3 and N7 cannot yet be compared fairly.** Header checks require GRAPH-002 and EVAL-022/021/019 respectively. The current CLI indexes every visible input [S1, src/notes.rs lines 105–123 and src/main.rs lines 214–219]. Adding these files changes BM25 candidates. Manual Git checks confirmed all six evidence ranges. No executable pairs ran.

## Acceptance for future paired runs

1. Start at the supplied clue. Count each extra path chosen manually once per task. Count header reads, repeats and index setup in both arms. Record dependency-only work separately. Freeze responses before opening the scoring columns.
2. Grade complete, partial or missing against [required facts](EVAL-032-questions.csv). Verify every cited range manually with Git at the specified pin, including code overlap. Record verification work separately. Count unrelated hits and source bytes.
3. Paper traces assess feasibility only. Leave unobserved grades, bytes and timing unknown. Later, run matched executable pairs and measure discovery and retrieval time and Git calls separately. Save observed rows in EVAL-032-results.csv.

Repeat N7 separately with EVAL-019 denied, then absent. Both roots must stay hidden with indistinguishable public results. With GRAPH-002 denied in N3, REF-001 must stay hidden and REF-002 remain eligible. Check cycles terminate in N5 and N6.

Reject leaks, invalid citations or any worse task grade. Require all six executable pairs before adoption. Total manual selections must fall without more unrelated hits. Report added reads and bytes. Development data only, no services or inference.
