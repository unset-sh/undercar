---
id: TEST-014
kind: test-scenario
title: Which starting clues reduce navigation work?
status: proposed
scope: unset-sh/undercar
tags: [retrieval, navigation]
related: [GRAPH-002, EVAL-031]
---

# Which starting clues reduce navigation work?

Freeze the [two questions](../evaluations/EVAL-031-questions.csv) and required facts before retrieval. Use unset-sh/undercar CLI and notes at `1bd2e43c4e6f67da039edb1e58335ab825e55b21`. Approve GRAPH-002 and REF-001/002. For annotations only, approve src/main.rs at `55c94e27d72300284ac708f77f64c910f7f69903`.

Run once per starting point. Question alone gets document-only `--task`. A known ID gets `--note`. A known range gets `--refs-at`. Score returned explanations against the same facts. Record hits and source bytes. Compare cost only for complete answers. These are different starting advantages. Never feed an answer key into search.

Use one request, one hop and 8,192 source bytes. Verify citations manually in Git. Separately omit GRAPH-002 and check that reading REF-001 cannot expose a hidden link. No held-out data, models or services.
