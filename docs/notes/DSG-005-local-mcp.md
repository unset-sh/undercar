---
id: DSG-005
kind: design
title: How can a local MCP client reuse the retrieval CLI?
status: proposed
scope: unset-sh/undercar
tags: [retrieval, mcp]
related: [RES-001]
relations:
  RES-001: informed-by
code_refs:
  - id: S1
    repository: unset-sh/undercar
    revision: "1ec0ce4861c6dbd825f2558d4824324f1c5d29be"
    path: src/main.rs
    lines: [143, 167]
---

# How can a local MCP client reuse the retrieval CLI?

Propose one opt-in stdio mode in the existing Rust CLI. Use [rmcp 3.16.0](../evaluations/EVAL-020-rmcp-compatibility.md) for protocol handling. Keep ordinary CLI startup independent of MCP.

Fix checkout, repository, reviewed commit and approved paths at launch. Use current notes only. Reject extra fields and scope overrides.

- `search(question)` reuses task selection over notes, documents and optional approved code.
- `read(id)` reuses exact lookup on structured notes only [S1].

Share retrieval functions that return CLI JSON. Only the CLI prints that JSON. MCP returns it as structured tool output. Preserve visibility, citations and omission flags. Keep denied lookups empty and incomplete. Never forward raw errors.

Allow three hits, 8,192 source bytes and one hop per request. [Agent guidance](../../guidance/references/retrieval.md) owns task budgets. Reserve stdout for protocol traffic and exit on EOF.

No writes, arbitrary path reads, listeners, persistent index, models or deeper traversal.
