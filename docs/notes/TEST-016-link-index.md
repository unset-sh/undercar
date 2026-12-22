---
id: TEST-016
kind: test-scenario
title: Can agents follow links without changing search results?
status: proposed
scope: unset-sh/undercar
tags: [ingestion, navigation]
related: [DSG-022]
relations:
  DSG-022: checks
---

# Can agents follow links without changing search results?

Use a disposable development snapshot with explicit path permissions. Freeze expectations before running. Verify each returned citation manually in Git.

- Index [GRAPH-002](GRAPH-002-code-search.md), its two notes, [EVAL-031](../evaluations/EVAL-031-navigation.md) and its linked CSVs. Reverse input order. Require identical links both ways, no inferred sibling links and no duplicate backlinks. Preserve all source spans.
- Add a second note citing one CSV. Both incoming references should resolve without a change to the CSV. Remove one citation at a new pin. Only the surviving reference may remain.
- Deny a source, then a target. Reveal neither hidden links nor their counts. Compare missing and denied responses. Duplicate IDs must stay unresolved. A failed refresh must not return the old graph.
- Check [N3 and N7](../evaluations/EVAL-032-questions.csv) at their original pins separately. Require identical eligible root IDs and order before ranking in both arms. Never rank validation-only paths. Count index setup and repeated Git reads.

These checks precede the paired navigation evaluation. No acceptance result yet.
