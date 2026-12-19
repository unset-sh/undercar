---
id: TEST-003
kind: test-scenario
title: Do local MCP reads match the CLI?
status: proposed
scope: unset-sh/undercar
tags: [retrieval, mcp]
related: [DSG-005]
relations:
  DSG-005: checks
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/1ec0ce4861c6dbd825f2558d4824324f1c5d29be"
    revision: "1ec0ce4861c6dbd825f2558d4824324f1c5d29be"
---

# Do local MCP reads match the CLI?

Check [local MCP](DSG-005-local-mcp.md) offline with a disposable client and no model. Pin CLI and MCP inputs to S1. Use GRAPH-002, REF-001 and REF-002 from `docs/notes/`. For search only, add `--path README.md --code src/main.rs` to the CLI and approve the same files at MCP launch.

Negotiate and list only `search` and `read`. In one session, give each request three hits, 8,192 source bytes and one hop.

1. Search for `Where does read_blob reject a missing path?` (`--task`). Expect `src/main.rs:40-66`, REF-002 and `README.md:34-50` in order, 3,589 bytes and incomplete.
2. Read GRAPH-002 (`--note`). Expect the map, REF-001 and REF-002 in order, 3,021 bytes and complete.

Relaunch without REF-002. Reading the map must return zero hits, zero bytes and incomplete. No hidden IDs or raw diagnostics. Reject path, revision and status overrides.

Compare decoded CLI and MCP payloads including repository, pin, question or ID, text, ranges, order, bytes and omission flag. Verify citations manually against Git. Close stdin and check clean exit, protocol-only stdout and standalone CLI behavior. Stop on mismatch. Client discovery remains untested.
