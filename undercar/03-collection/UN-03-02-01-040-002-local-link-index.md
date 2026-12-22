---
id: 01a29f19-bd90-7dd1-8e6b-10cca41ca224
ata: UN-03-02-01-040-002
title: What should the first local ingestion pass collect?
status: proposed
scope: unset-sh/undercar
tags: [ingestion, navigation]
related: [UN-03-02-01-040-001, UN-02-04-01-320-003]
---

# What should the first local ingestion pass collect?

Start with an in-memory index for one approved repository and commit. Git owns the files. Reuse the current note parser, Markdown parser and Git reads. Keep the same input contract for future analyzers.

1. Read each permitted file at most once per build. Register note IDs and pinned artifact paths before resolving links, so input order cannot affect resolution.
2. Resolve declared IDs and local Markdown references, including map membership and CSV links. Store direction, kind, source span and target identity. Derive incoming links from the same entries. Preserve distinct citations when grouping duplicates.
3. Keep three sets separate. Approved paths bound discovery. Transitive headers validate visibility. Only eligible starting notes enter BM25. Preserve direct output links and exact code approvals.
4. Recheck visibility before exposing links or counts. Discard the index on pin or permission changes. A failed rebuild must never serve stale links.

[UN-02-04-01-040-002](../02-retrieval/UN-02-04-01-040-002-permitted-dependencies.md) governs missing targets. Keep backlinks out of ranking. Defer persistence, semantic suggestions, supersession processing and parsing attachment contents. Test with [UN-03-02-01-310-001](UN-03-02-01-310-001-link-index.md).
