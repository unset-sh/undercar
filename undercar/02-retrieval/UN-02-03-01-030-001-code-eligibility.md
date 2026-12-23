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
    url: "https://github.com/unset-sh/undercar/blob/4f25f34b47784a8179ab94a1a1e8f67161fcfe85/README.md#L150"
    revision: "4f25f34b47784a8179ab94a1a1e8f67161fcfe85"
code_refs:
  - id: S2
    repository: unset-sh/undercar
    revision: "c7b68d26d14f06bea18112e22d2bf4f35af76d6f"
    path: src/lib.rs
    lines: [85, 109]
    symbol: read_blob
---

# Which files can task search read as code?

With `--task`, approve each Rust, Python or TypeScript file separately with `--code`. At least one Markdown path is still required [S1].

The code branch of `read_blob` accepts only `.rs`, `.py` and `.ts`. A TypeScript file ending in `.tsx` fails this check. Adding an extension would also require reviewing the documented language list [S1, S2].

Keep the path relative to the repository. Control characters and empty, dot or parent components are rejected. Git must resolve the exact path to a regular file at the pinned commit. A symlink or an uncommitted file cannot supply its contents [S2].

See [how loading and validation connect](UN-02-03-01-020-001-code-search.md).
