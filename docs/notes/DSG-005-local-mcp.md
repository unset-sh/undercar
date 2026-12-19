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

Start with one client-launched stdio process. Evaluate [rmcp](RES-001-rust-mcp.md) for protocol handling. Share the existing Rust retrieval logic with the CLI. Keep the CLI usable alone.

At launch, fix the checkout, repository label, full reviewed commit and approved inputs. Separate structured notes, ordinary Markdown and optional code. Allow current notes only. Reject extra arguments and scope overrides.

- `search(question)` uses task selection across those inputs.
- `read(id)` uses exact lookup on the structured subset. The CLI parses every note input as a record [S1]. Keep ordinary documents and code out of this call.

Preserve CLI visibility checks and JSON, including citations and omissions. Limit each tool request independently to three hits, 8,192 source bytes and one hop. The [agent guidance](../../guidance/references/retrieval.md) owns the task budget and one-lookup rule. Reserve stdout for protocol traffic. Exit with the client.

Exclude arbitrary path reads, writes, network listeners, persistent indexes, model calls and deeper traversal.
