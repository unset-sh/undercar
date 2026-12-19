---
id: DSG-005
kind: design
title: How can a local client reuse the retrieval CLI?
status: proposed
scope: unset-sh/undercar
tags: [retrieval, mcp]
---

# How can a local client reuse the retrieval CLI?

Evaluate a maintained Rust MCP SDK before adding dependencies. Let one client launch a read-only stdio process. Fix the repository, reviewed commit and approved Markdown and code paths at launch. Reject scope overrides.

| Tool | Existing behavior to reuse |
| --- | --- |
| `search(question)` | Task selection over the approved snapshot |
| `read(id)` | Exact note lookup with direct links |

Keep the CLI’s visibility checks, citations and omission flags. One lookup per task shares three hits, 8,192 source bytes and one hop. Exclude arbitrary file reads, writes, network listeners and persistent indexes.

Before trying deeper traversal, compare search and map lookup against the CLI at the same pin with a disposable protocol client and no model. Check ranges, bytes and denied links. Verify citations manually against Git. Exit with the client and confirm the CLI still works alone.
