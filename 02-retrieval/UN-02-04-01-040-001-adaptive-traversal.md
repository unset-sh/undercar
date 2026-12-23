---
id: 01a28d6c-3280-7d63-8082-5a96d9793d84
code: UN-02-04-01-040-001
title: "How should standard adaptive traversal follow note links?"
status: archived
archived: {from: proposed, reason: "It belongs to the first search, which `undercar search` replaced"}
by: agent
based_on: [UN-02-00-00-040-002]
---

# How should standard adaptive traversal follow note links?

[UN-02-00-00-040-002](UN-02-00-00-040-002-evidence-budget.md) defines all depth, exploration and output limits, including the separate extended trial.

Start at the selected root. Inspect direct links first. Follow a relevant branch automatically only while a subject term remains uncovered and the automatic limit allows it. Beyond that, require an explicit depth request within the selected mode’s ceiling. Stop when supported. Allow a direct-links-only baseline. Exact reads and ordinary searches follow only direct links.

Follow only reviewed outgoing `related` links at the same repository and commit. A map needs an explicit link. Never infer links from tags, shared sources, batches, supersession or reverse edges. Note proximity cannot establish code dependencies.

Explore breadth first, counting each distinct note once across all branches, including the root. Keep the shortest path per ID. Check visibility at every step. A denied note cannot act as a bridge.

Keep the root if it fits. Prefer missing subject terms, then shorter paths and declared order. A navigation map need not take a hit. Distinguish indirect support from direct links. Share the standard output budget across all evidence. Verify citations manually against Git.
