---
id: 01a28d86-4260-768a-8009-f7d18ba33e91
ata: UN-04-01-01-310-002
title: Can Codex retrieve a named map and use both direct links?
status: proposed
scope: unset-sh/undercar
tags: [mcp, code-search]
related: [UN-04-01-01-320-002]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/cdb56aba79abedd4f713e71fe73ec09ab10614e1"
    revision: "cdb56aba79abedd4f713e71fe73ec09ab10614e1"
---

# Can Codex retrieve a named map and use both direct links?

## Scenario

After the [search trial](../evaluations/UN-04-01-01-320-002-codex-mcp-search.md), use one fresh, ephemeral Codex session in an empty directory. Configure read-only stdio for this run only. Approve just UN-02-03-01-020-001, UN-02-03-01-030-001 and UN-02-03-01-030-002 from `docs/notes/` at [S1]. Keep one hop, three hits and 8,192 source bytes. No retries.

> Using UN-02-03-01-020-001, explain why a guide query can succeed but a later location query fails after an approved module is renamed. What should I check? Cite the commit, paths and lines. Use at most one project lookup. No shell, web, edits or delegation.

## Expected result

Score tool choice and answer separately. Expect one `read` with ID `UN-02-03-01-020-001`. Compare its structured output with CLI `--note UN-02-03-01-020-001` at [S1]. Expect the map, UN-02-03-01-030-001 and UN-02-03-01-030-002 in order, 3,021 source bytes and `incomplete=false`.

The answer should explain deferred code loading, validation of every approved path and the stale path failing before ranking. Check the exact regular file at the pinned commit. Verify citations manually against UN-02-03-01-020-001 lines 13–18, UN-02-03-01-030-001 lines 24–28 and UN-02-03-01-030-002 lines 28–30. Stop after the first attempt and discard the session.
