---
id: TEST-008
kind: test-scenario
title: Do MCP code references match the pinned CLI results?
status: proposed
scope: unset-sh/undercar
tags: [mcp, code-search]
related: [DSG-009]
relations:
  DSG-009: checks
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/978eaabc54196d975757da15f97b1c5de2a2c0ed"
    revision: "978eaabc54196d975757da15f97b1c5de2a2c0ed"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
---

# Do MCP code references match the pinned CLI results?

## Scenario

After implementation, reuse the [disposable client](../../scripts/check-mcp.py). In [TEST-003](TEST-003-local-mcp.md), search-only `--code` approval must list only `search` and `read`. Direct calls to both reference tools must fail.

Launch separately with only `--refs-code` or only `--code-commit`. Each must exit unsuccessfully before negotiation with empty stdout.

For [opt-in](DSG-009-mcp-code-refs.md), approve GRAPH-002, REF-001 and REF-002 at [S1] plus only `src/main.rs` at [S2] for references. Expect four read-only tools. With no search `--code` approval, ask “Where does read_blob reject a missing path?” and expect no code hits.

## Expected result

Compare entire decoded responses with the equivalent [CLI](DSG-008-local-code-lookup.md) calls, including both pins, order, text, ranges, bytes and omissions.

1. `refs_from("REF-001")` returns lines 40–64 [S2], 962 source bytes.
2. `refs_at(52, 266)` returns REF-001 and REF-002 once each [S1], 1,303 bytes. Retain 40–64 for REF-001 and both 52–55 and 259–266 for REF-002 [S2].

Reject path, revision and status overrides. Relaunch with only the code pin changed to [S1]. The reverse lookup must be empty. Verify citations manually against Git. Keep one hop and 8,192 source bytes per request. Close stdin and check clean exit. No models, persistent services or held-out cases.
