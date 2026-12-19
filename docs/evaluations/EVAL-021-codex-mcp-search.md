---
id: EVAL-021
kind: evaluation
title: Can Codex discover MCP search and explain a rejected TSX file?
status: current
scope: unset-sh/undercar
tags: [mcp, code-search]
related: [EVAL-019]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/cdb56aba79abedd4f713e71fe73ec09ab10614e1"
    revision: "cdb56aba79abedd4f713e71fe73ec09ab10614e1"
code_refs:
  - id: S2
    repository: unset-sh/undercar
    revision: "cdb56aba79abedd4f713e71fe73ec09ab10614e1"
    path: src/main.rs
    lines: [42, 68]
    symbol: read_blob
  - id: S3
    repository: unset-sh/undercar
    revision: "cdb56aba79abedd4f713e71fe73ec09ab10614e1"
    path: src/main.rs
    lines: [349, 358]
---

# Can Codex discover MCP search and explain a rejected TSX file?

## Method

One ephemeral Codex CLI 0.179.0-alpha.5.1 session in an empty directory had a preconfigured stdio connection. We approved GRAPH-002, REF-001, REF-002, README.md and src/main.rs at [S1]. We asked whether task search accepts a tracked `.tsx` component via `--code`, where it decides and what support would require. We named no tool or source path. Allow one retrieval, three hits, 8,192 source bytes and one hop.

## Results and limits

Codex chose `search` once. The response was incomplete (2,735 source bytes). In order, it returned an unrelated front matter test [S3], the extension check [S2] and REF-001 lines 1–30 [S1]. All three ranges matched Git.

Codex correctly identified the rejection before Git lookup and the allowlist at line 44. It recommended documentation review and regression coverage. It flagged missing tests, downstream behavior and the current README. The older README citation came through REF-001. We verified it manually at its own pin.

This single task passed with two useful hits. The disposable trace was discarded. Automatic setup, `read` and other clients remain untested.
