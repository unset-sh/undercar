---
id: DSG-020
kind: design
title: Which linked notes may navigation resolve?
status: proposed
scope: unset-sh/undercar
tags: [navigation, access]
related: [TEST-015, DSG-021]
sources:
  - id: S1
    revision: "8ddc5d04cae819e20d69ea103a15aa1667664d0c"
    url: "https://github.com/unset-sh/undercar/blob/8ddc5d04cae819e20d69ea103a15aa1667664d0c/src/notes.rs#L105-L123"
---

# Which linked notes may navigation resolve?

Today a note can disappear if a linked header is absent from the inputs [S1]. Test automatic input preparation within a caller-approved list of paths, separate from the smaller starting selection.

Resolve each `related` ID using only approved headers at the same repository and commit. Require a unique current match. Check every branch transitively before returning raw headers. Visit each approved path once per traversal to bound work and stop cycles. Count building the lookup even if it scans the whole list.

On missing, ambiguous, denied or stale dependencies, withhold the affected root and its chain. Keep independent eligible roots. Reveal no hidden names, paths, counts or denial reasons. Never open an unapproved file or infer permission from a link. Code requires separate exact approval.

Follow only declared outgoing associations for header checks. Exclude [derived links](DSG-021-relationship-discovery.md) and validation-only notes from ranking and output. Preserve existing direct links, ordering and budgets. Compare with [manual preparation](TEST-015-navigation-cost.md) before changing the CLI.
