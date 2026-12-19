---
id: RES-001
kind: research
title: Which Rust MCP SDK fits two local read tools?
status: current
scope: unset-sh/undercar
tags: [mcp]
sources:
  - id: S1
    url: "https://docs.rs/rmcp/latest/rmcp/"
    revision: "3.16.0"
    accessed_at: "2026-12-19"
  - id: S2
    url: "https://docs.rs/crate/rust-mcp-sdk/latest/features"
    revision: "2.1.0"
    accessed_at: "2026-12-19"
  - id: S3
    url: "https://docs.rs/pmcp/latest/pmcp/"
    revision: "2.26.0"
    accessed_at: "2026-12-19"
---

# Which Rust MCP SDK fits two local read tools?

Try **rmcp** first. All three document stdio. The official SDK gives us a documented server configuration without HTTP or client features [S1].

| Candidate | Fit for the pilot |
| --- | --- |
| rmcp [S1] | Start from its defaults-off example with base64, macros, server and transport-io. Reuse tool registration. |
| rust-mcp-sdk [S2] | Separate server and stdio flags. Disable defaults to avoid client, auth, SSE and HTTP features. |
| pmcp [S3] | Server builder and run_stdio support a direct integration. Optional tool macros offer another way to define schemas. |

Versions identify the pages inspected. [EVAL-020](../evaluations/EVAL-020-rmcp-compatibility.md) checked the rmcp build only. Verify maintenance, licensing and negotiation before adoption. No runtime or performance comparison yet.
