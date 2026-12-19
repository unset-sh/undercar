---
id: REF-001
kind: code-reference
title: Which files can task search read as code?
status: current
scope: unset-sh/undercar
tags: [code-search]
related: [GRAPH-002]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/blob/55c94e27d72300284ac708f77f64c910f7f69903/README.md#L53"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
code_refs:
  - id: S2
    repository: unset-sh/undercar
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
    path: src/main.rs
    lines: [40, 64]
    symbol: read_blob
---

# Which files can task search read as code?

With `--task`, approve each Rust, Python or TypeScript file separately with `--code`. At least one Markdown path is still required [S1].

The code branch of `read_blob` accepts only `.rs`, `.py` and `.ts`. A TypeScript file ending in `.tsx` fails this check. Adding an extension would also require reviewing the documented language list [S1, S2].

Keep the path relative to the repository. Control characters and empty, dot or parent components are rejected. Git must resolve the exact path to a regular file at the pinned commit. A symlink or an uncommitted file cannot supply its contents [S2].

See [how loading and validation connect](GRAPH-002-code-search.md).
