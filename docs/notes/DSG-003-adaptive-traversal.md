---
id: DSG-003
kind: design
title: When should task search follow another link?
status: proposed
scope: unset-sh/undercar
tags: [retrieval]
related: [DSG-004]
---

# When should task search follow another link?

Start at depth zero with the existing selector. Inspect direct links first. If a subject term remains uncovered, follow a relevant branch to hop two. Hop three requires an explicit request. Stop when supported. Allow a one-hop ceiling and reject requests beyond the selected limit. Exact reads and ordinary search stay at one hop.

Follow only reviewed outgoing `related` links at the same repository and commit. A map needs an explicit link. Never infer links from tags, shared sources, batches, supersession or reverse edges. Note proximity cannot establish code dependencies.

Explore breadth first, counting at most 20 distinct notes including the root. Keep the shortest path per ID. Apply [visibility and output rules](DSG-004-evidence-budget.md) at every step. A denied note cannot act as a bridge.

Keep the root if it fits. Prefer missing subject terms, then shorter paths and declared order. A navigation map need not take a hit. Distinguish indirect support from direct links. Share three hits and 8,192 source bytes across all evidence. Verify citations manually against Git.
