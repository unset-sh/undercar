---
id: 01a29f17-2198-7939-b02d-c33aad4478b4
code: UN-02-04-01-040-002
title: "Which linked notes may navigation resolve?"
status: archived
archived: {from: proposed, reason: "It belongs to the first search, which `undercar search` replaced"}
by: agent
tags: [security]
---

# Which linked notes may navigation resolve?

Today a note can disappear if a linked header is absent from the inputs ([notes.rs](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/src/notes.rs)). Test automatic input preparation within a caller-approved list of paths, separate from the smaller starting selection.

Resolve each `related` ID using only approved headers at the same repository and commit. Require a unique current match. Check every branch transitively before returning raw headers. Visit each approved path once per traversal to bound work and stop cycles. Count building the lookup even if it scans the whole list.

On missing, ambiguous, denied or stale dependencies, withhold the affected root and its chain. Keep independent eligible roots. Reveal no hidden names, paths, counts or denial reasons. Never open an unapproved file or infer permission from a link. Code requires separate exact approval.

Follow only declared outgoing associations for header checks. Exclude [derived links](../03-collection/UN-03-02-01-010-001-connect-notes-and-files.md) and validation-only notes from ranking and output. Preserve existing direct links, ordering and budgets. Compare with [manual preparation](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-04-01-310-005-navigation-cost.md) before changing the CLI.
