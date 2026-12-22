---
id: DSG-021
kind: design
title: How should ingestion connect notes and files?
status: proposed
scope: unset-sh/undercar
tags: [navigation, ingestion]
related: [DSG-020, EVAL-031]
---

# How should ingestion connect notes and files?

Declare a connection once. At ingestion, resolve approved targets at the Git snapshot and index each directed link for lookup from either end. Deduplicate repeated links while preserving each origin, label and citation. Rebuild both directions together when sources change. Leave missing or ambiguous targets unresolved. Never edit neighboring notes.

- Keep every supported `related` target and optional label. [GRAPH-002](GRAPH-002-code-search.md) links two Markdown notes. Each can belong to multiple maps. Discover incoming maps without connecting all members to one another.
- Index Markdown links as references. [EVAL-031](../evaluations/EVAL-031-navigation.md) links its questions and results CSVs. Use ID plus role for associated files, including DOT diagrams and XML reports. Other notes may cite the same file. A filename alone cannot prove ownership.
- Preserve [supersedes](../design.md#explicit-record-links) and show “superseded by” for a reviewed replacement. Keep proposals distinct and reject cycles. Leave sibling findings alone.
- Index [shared passages](../note-templates/README.md#automatic-shared-source-discovery) as suggestions only.

Recheck access, status and freshness for both endpoints and evidence before revealing even a backlink count. Backlinks never grant access, expand raw-header dependencies or add output hops.
