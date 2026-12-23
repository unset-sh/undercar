---
id: 01a28dac-d178-744e-b59a-273a70014ba8
ata: UN-01-03-01-040-003
title: How can MCP expose commit-pinned code references?
status: superseded
scope: unset-sh/undercar
tags: [mcp, code-search]
related: [UN-01-03-01-040-002, UN-04-01-01-040-001]
code_refs:
  - id: S1
    repository: unset-sh/undercar
    revision: "06307bf911e9a48ca7d575d858c54a19f7117f8d"
    path: src/main.rs
    lines: [315, 323]
---

# How can MCP expose commit-pinned code references?

Replaced by [five calls without path lists](../04-interfaces/UN-04-01-01-040-002-agents-ask-undercar.md).

## Approach

Reuse the optional [stdio server](../04-interfaces/UN-04-01-01-040-001-local-mcp.md) and [Rust lookup](UN-01-03-01-040-002-local-code-lookup.md). Pass typed requests to the same lookup function and return the CLI JSON as structured content.

- `refs_from(id)` returns the cited code spans for one visible current note.
- `refs_at(start, end)` returns each overlapping note body once with all distinct matching ranges. Use inclusive one-based integers. The caller selects relevant evidence.

## Launch scope

Keep one local repository and approved note paths at `--commit`. Opt in with one `--refs-code FILE` plus a full `--code-commit SHA`. Reject incomplete pairs. Use structured note paths for this pilot. Search reads its own `--code` paths at the note commit [S1]. Neither approval grants the other.

Without opt-in, list and accept only `search` and `read`. Reject extra request fields and scope overrides. Check both permissions and exact pins. Treat stale or denied matches as absent. Sanitize errors. Never retarget annotations.

Keep separate Git citations, one hop and 8,192 source bytes per lookup. Flag whole-hit omissions. Only the new tools omit the three-hit cap. Verify claims manually against Git. Defer writes, automatic ranking and client configuration.
