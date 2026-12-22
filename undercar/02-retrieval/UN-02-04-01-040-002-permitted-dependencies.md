---
id: 01a29f17-2198-7939-b02d-c33aad4478b4
ata: UN-02-04-01-040-002
title: Which linked notes may navigation resolve?
status: proposed
scope: unset-sh/undercar
tags: [navigation, access]
sources:
  - id: S1
    revision: "8ddc5d04cae819e20d69ea103a15aa1667664d0c"
    url: "https://github.com/unset-sh/undercar/blob/8ddc5d04cae819e20d69ea103a15aa1667664d0c/src/notes.rs#L105-L123"
---

# Which linked notes may navigation resolve?

Today a note can disappear if a linked header is absent from the inputs [S1]. Test automatic input preparation within a caller-approved list of paths, separate from the smaller starting selection.

Resolve each `related` ID using only approved headers at the same repository and commit. Require a unique current match. Check every branch transitively before returning raw headers. Visit each approved path once per traversal to bound work and stop cycles. Count building the lookup even if it scans the whole list.

On missing, ambiguous, denied or stale dependencies, withhold the affected root and its chain. Keep independent eligible roots. Reveal no hidden names, paths, counts or denial reasons. Never open an unapproved file or infer permission from a link. Code requires separate exact approval.

Follow only declared outgoing associations for header checks. Exclude [derived links](../03-collection/UN-03-02-01-040-001-relationship-discovery.md) and validation-only notes from ranking and output. Preserve existing direct links, ordering and budgets. Compare with [manual preparation](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-04-01-310-005-navigation-cost.md) before changing the CLI.
