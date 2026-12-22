---
id: 01a28db8-cfc8-736a-89b2-89a4cbae911f
ata: UN-01-03-01-320-002
title: Did Codex follow annotations back to the code?
status: current
scope: unset-sh/undercar
tags: [mcp, code-search]
related: [UN-01-03-01-320-001, UN-04-01-01-320-003]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/978eaabc54196d975757da15f97b1c5de2a2c0ed"
    revision: "978eaabc54196d975757da15f97b1c5de2a2c0ed"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
  - id: S3
    url: "https://github.com/unset-sh/undercar/tree/2f4c58159783064e6a32c48eeec8716b967b61da"
    revision: "2f4c58159783064e6a32c48eeec8716b967b61da"
---

# Did Codex follow annotations back to the code?

One fresh Codex session had both [UN-01-03-01-310-002](../notes/UN-01-03-01-310-002-mcp-code-refs.md) approvals [S3] and three lookups to debug a rename at `src/main.rs:52–55` [S2]. No tool was named.

**Partial.** `refs_at` found UN-02-03-01-030-001 and UN-02-03-01-030-002. Two searches followed. All three results matched the CLI. Codex correctly diagnosed a stale `--code` path, proposed correcting it and testing guide and location queries.

Search showed the missing-path check at lines 54–57 [S1]. Codex relied on a note for the loading loop. A separate CLI check of `--refs-from UN-02-03-01-030-002` returned both spans at lines 52–55 and 259–266 [S2] in 539 source bytes. Only `src/main.rs` was approved. We verified citations manually in Git. Revised tool descriptions remain untested.
