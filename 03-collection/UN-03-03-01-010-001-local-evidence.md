---
id: 01a29f0c-82d8-7b86-bb81-5507ffc1b9a5
code: UN-03-03-01-010-001
was: [UN-03-03-01-040-001]
title: "How does one diagnostic become context?"
status: archived
archived: {from: current, reason: "The evidence store was removed, because nothing used it"}
by: agent
---

# How does one diagnostic become context?

The [local CLI](../../README.md#inspect-one-clippy-warning) checks one primary warning against pinned Git after a successful Cargo stream. Keep raw diagnostics and source text out of SQLite.

The [v1 envelope](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/proto/undercar/knowledge/v1/record.proto) stores a scoped Diagnostic. Its Git evidence lists the source and declared test, in order. Navigation UUIDs identify the source, declared component and declared test in that order. Parse the pinned Rust file on import and read. A direct `#[test]` function at the declared line confirms syntax only. Verify relevance manually.

Use a fresh store marked `undercar.knowledge.v1`. Reject incompatible stores. Within this single-rule pilot, project, repository, commit and location identify a match. Replays reuse it. Supply the expected revision with `--supersede` for corrections. Preserve the UUID and prior revisions.

Code 410 records a finding. Allocate from 001 per product, system, subsystem, component and purpose. Continue past 999. Reserve each address for its UUID, even after reclassification. Use the highest reservation as a floor if a counter disappears or falls behind. Reclassification takes the next destination number, even on return. Other corrections retain the address. New pins require fresh evidence.

See [UN-03-03-01-320-001](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/03-collection/UN-03-03-01-320-001-local-evidence.md) for limits.
