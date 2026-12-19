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
---

# Do local MCP reads match the CLI?

Future offline check for [DSG-005](DSG-005-local-mcp.md). Use one disposable protocol client without a model. Pin the same reviewed revision and approved files for CLI and MCP. Include the three current code-search notes, README and one approved Rust file.

1. Negotiate a session and list only `search` and `read`. Compare one implementation question to CLI task mode. Compare a separate GRAPH-002 lookup to CLI note mode with only the structured paths. Expect the map and both direct members.
2. In a separate launch omit REF-002. Require the same empty, incomplete lookup as the CLI. No hidden identifiers or raw diagnostics. Reject caller-supplied path, revision or status overrides.
3. Compare decoded payloads including order, repository, pin, question or ID, hit text, ranges, byte count and omission flag. Manually verify Git citations. Enforce three hits, 8,192 source bytes and one hop per task.
4. Close stdin. Confirm clean exit, protocol-only stdout and unchanged standalone CLI behavior.

Stop on any discrepancy. Keep the CLI fallback until parity passes. A protocol fixture cannot establish discovery in actual coding clients.
