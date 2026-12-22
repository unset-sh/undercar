---
id: 01a29f17-2198-75bc-a0b0-0626dc9db31b
ata: UN-03-02-01-040-001
title: How should ingestion connect notes and files?
status: proposed
scope: unset-sh/undercar
tags: [navigation, ingestion]
related: [UN-02-04-01-040-002, UN-02-04-01-320-002]
---

# How should ingestion connect notes and files?

Declare a connection once. At ingestion, resolve approved targets at the Git snapshot and index each directed link for lookup from either end. Deduplicate repeated links while preserving each origin, label and citation. Rebuild both directions together when sources change. Leave missing or ambiguous targets unresolved. Never edit neighboring notes.

- Keep every supported `related` target and optional label. [UN-02-03-01-020-001](../02-retrieval/UN-02-03-01-020-001-code-search.md) links two Markdown notes. Each can belong to multiple maps. Discover incoming maps without connecting all members to one another.
- Index Markdown links as references. [UN-02-04-01-320-002](../02-retrieval/UN-02-04-01-320-002-navigation.md) links its questions and results CSVs. Use ID plus role for associated files, including DOT diagrams and XML reports. Other notes may cite the same file. A filename alone cannot prove ownership.
- Preserve [supersedes](../../docs/design.md#explicit-record-links) and show “superseded by” for a reviewed replacement. Keep proposals distinct and reject cycles. Leave sibling findings alone.
- Index [shared passages](../../src/templates/README.md#automatic-shared-source-discovery) as suggestions only.

Recheck access, status and freshness for both endpoints and evidence before revealing even a backlink count. Backlinks never grant access, expand raw-header dependencies or add output hops.
