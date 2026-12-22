---
id: 01a28dac-d178-77de-a846-380d6a49a5e2
ata: UN-01-03-01-310-002
title: Do MCP code references match the pinned CLI results?
status: historical
scope: unset-sh/undercar
tags: [mcp, code-search]
related: [UN-01-03-01-040-003]
relations:
  UN-01-03-01-040-003: checks
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/978eaabc54196d975757da15f97b1c5de2a2c0ed"
    revision: "978eaabc54196d975757da15f97b1c5de2a2c0ed"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
---

# Do MCP code references match the pinned CLI results?

This tested an earlier server. [`tests/calls.rs`](../../tests/calls.rs) tests the present one.

## Scenario

After implementation, reuse the [disposable client](https://github.com/unset-sh/undercar/blob/72785fbd8d17e11b6d726dcaea4e205e1c8009b1/scripts/check-mcp.py). In [UN-04-01-01-310-001](../04-interfaces/UN-04-01-01-310-001-local-mcp.md), search-only `--code` approval must list only `search` and `read`. Direct calls to both reference tools must fail.

Launch separately with only `--refs-code` or only `--code-commit`. Each must exit unsuccessfully before negotiation with empty stdout.

For [opt-in](UN-01-03-01-040-003-mcp-code-refs.md), approve UN-02-03-01-020-001, UN-02-03-01-030-001 and UN-02-03-01-030-002 at [S1] plus only `src/main.rs` at [S2] for references. Expect four read-only tools. With no search `--code` approval, ask “Where does read_blob reject a missing path?” and expect no code hits.

## Expected result

Compare entire decoded responses with the equivalent [CLI](UN-01-03-01-040-002-local-code-lookup.md) calls, including both pins, order, text, ranges, bytes and omissions.

1. `refs_from("UN-02-03-01-030-001")` returns lines 40–64 [S2], 962 source bytes.
2. `refs_at(52, 266)` returns UN-02-03-01-030-001 and UN-02-03-01-030-002 once each [S1], 1,303 bytes. Retain 40–64 for UN-02-03-01-030-001 and both 52–55 and 259–266 for UN-02-03-01-030-002 [S2].

Reject path, revision and status overrides. Relaunch with only the code pin changed to [S1]. The reverse lookup must be empty. Verify citations manually against Git. Keep one hop and 8,192 source bytes per request. Close stdin and check clean exit. No models, persistent services or held-out cases.
