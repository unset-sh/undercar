---
id: 01a28d6c-3280-7e5c-aaac-62e7e1e5ff44
ata: UN-02-03-01-030-001
title: Which files can task search read as code?
status: historical
archived: {from: current, reason: "Only repeated what the code shows. The type changed on 23 December 2026"}
scope: unset-sh/undercar
tags: [code-search]
related: [UN-02-03-01-020-001]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/blob/55c94e27d72300284ac708f77f64c910f7f69903/README.md#L53"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
code_refs:
  - id: S2
    repository: unset-sh/undercar
    revision: "4dba147eedc59431905e892733faa046d8339215"
    path: src/lib.rs
    lines: [20, 44]
    symbol: read_blob
---

# Which files can task search read as code?

With `--task`, approve each Rust, Python or TypeScript file separately with `--code`. At least one Markdown path is still required [S1].

The code branch of `read_blob` accepts only `.rs`, `.py` and `.ts`. A TypeScript file ending in `.tsx` fails this check. Adding an extension would also require reviewing the documented language list [S1, S2].

Keep the path relative to the repository. Control characters and empty, dot or parent components are rejected. Git must resolve the exact path to a regular file at the pinned commit. A symlink or an uncommitted file cannot supply its contents [S2].

See [how loading and validation connect](UN-02-03-01-020-001-code-search.md).
