---
id: DSG-011
kind: design
title: How does one diagnostic become context?
status: current
scope: unset-sh/undercar
tags: [evidence, retrieval]
related: [EVAL-030]
---

# How does one diagnostic become context?

The [local CLI](../../README.md#inspect-one-clippy-warning) checks one primary warning against pinned Git after a successful Cargo stream. Keep raw diagnostics and source text out of SQLite.

The [v1 envelope](../../proto/undercar/knowledge/v1/record.proto) stores a scoped Diagnostic. Its Git evidence lists the source and declared test, in order. Navigation UUIDs identify the source, declared component and declared test in that order. Parse the pinned Rust file on import and read. A direct `#[test]` function at the declared line confirms syntax only. Verify relevance manually.

Use a fresh store marked `undercar.knowledge.v1`. Reject incompatible stores. Within this single-rule pilot, project, repository, commit and location identify a match. Replays reuse it. Supply the expected revision with `--supersede` for corrections. Preserve the UUID and prior revisions.

Code 420 records a warning. Allocate from 001 per product, system, subsystem, component and purpose. Continue past 999. Reserve each address for its UUID, even after reclassification. Use the highest reservation as a floor if a counter disappears or falls behind. Reclassification takes the next destination number, even on return. Other corrections retain the address. New pins require fresh evidence.

See [EVAL-030](../evaluations/EVAL-030-local-evidence.md) for limits.
