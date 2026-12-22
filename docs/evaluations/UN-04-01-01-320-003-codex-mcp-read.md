---
id: 01a28d8a-2e48-75be-b5c9-d516474718ea
ata: UN-04-01-01-320-003
title: Did Codex use both references from a named map?
status: current
scope: unset-sh/undercar
tags: [mcp, code-search]
related: [UN-04-01-01-320-002]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/cdb56aba79abedd4f713e71fe73ec09ab10614e1"
    revision: "cdb56aba79abedd4f713e71fe73ec09ab10614e1"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
---

# Did Codex use both references from a named map?

## Method

One fresh Codex session with temporary stdio configuration ran [UN-04-01-01-310-002](../notes/UN-04-01-01-310-002-codex-mcp-read.md) once after the [search trial](UN-04-01-01-320-002-codex-mcp-search.md). The prompt named UN-02-03-01-020-001 and asked about a renamed module. Only the map and its two direct references were approved at [S1]. Limits were three hits, 8,192 source bytes and one hop.

## Results and limits

**Tool choice passed.** Codex chose `read` once with ID `UN-02-03-01-020-001`. Structured output matched CLI lookup exactly. UN-02-03-01-020-001, UN-02-03-01-030-001 and UN-02-03-01-030-002 arrived in that order, totaling 3,021 source bytes with `incomplete=false`.

**Answer passed.** Codex explained why guide queries can defer loading, how a location cue triggers checks of all approved paths and why a stale path fails before ranking. It advised checking exact regular files at the pinned commit.

All returned text and cited note ranges matched Git at [S1]. We separately verified the implementation references from the note headers at [S2]. The disposable trace was discarded. This checks one named lookup with two useful links. It leaves automatic setup and larger maps untested.
