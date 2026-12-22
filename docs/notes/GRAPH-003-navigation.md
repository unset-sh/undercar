---
id: GRAPH-003
kind: concept-map
title: Which link should an agent follow for navigation work?
status: proposed
scope: unset-sh/undercar
tags: [navigation, retrieval]
related: [DSG-020, TEST-015]
---

# Which link should an agent follow for navigation work?

Start with the question. The map returns the two core notes in one hop. The other links below are optional reading within approved scope.

- Missing note → check permitted dependencies → [DSG-020](DSG-020-permitted-dependencies.md).
- Comparing routes → [TEST-015](TEST-015-navigation-cost.md) checks DSG-020 → [EVAL-032](../evaluations/EVAL-032-navigation.md) records the paper trace.
- Incoming links → [DSG-021](DSG-021-relationship-discovery.md) proposes indexing references back to DSG-020. A backlink does not require the target to name its callers.
- Building the index → [DSG-022](DSG-022-local-link-index.md) scopes the first pass → [TEST-016](TEST-016-link-index.md) checks it.
- Known code range → [EVAL-031](../evaluations/EVAL-031-navigation.md) measures context → [GRAPH-002](GRAPH-002-code-search.md) separates file eligibility from loading.

## Visibility checks in TEST-015

- N3 follows REF-001 → GRAPH-002 → REF-001 and REF-002. Stop at repeats. REF-002 also stands alone.
- N7 follows EVAL-024 → EVAL-023 → EVAL-022 → EVAL-021 → EVAL-019. Both starting notes depend on the last header for visibility. Keep deeper checks out of ranking.

Use `--note GRAPH-003 --include-status proposed` with the map and its two approved targets at the same Git pin. Keep the map outside the frozen evaluation.
