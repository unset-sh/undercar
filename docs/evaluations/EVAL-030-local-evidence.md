---
id: EVAL-030
kind: evaluation
title: Does a pinned Clippy warning survive a local round trip?
status: current
scope: unset-sh/undercar
tags: [evidence]
related: [DSG-011]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/eaebfa40773e8960ff223022414c2eb7bfd50790"
    revision: "eaebfa40773e8960ff223022414c2eb7bfd50790"
---

# Does a pinned Clippy warning survive a local round trip?

Yes, for [one warning](../notes/DSG-011-local-evidence.md). We ran Clippy 0.1.97 on an archive of the pinned Rust sources and manifests [S1]. Import and a separate read returned identical JSON, 974 bytes including the newline. Changing only the project returned insufficient evidence.

We checked the unwrap at `src/notes/refs/preview.rs:11` and the preview test at `tests/retrieval.rs:889` against Git [S1]. The test exercises preview. Its presence does not establish a panic or coverage of that warning. The component assignment is illustrative.

The [temporary Git fixture](../../tests/evidence.rs) separately checks rejection, duplicate import, correction, retained revisions, stale pins and exclusion of a diagnostic canary. The importer trusts the caller's build provenance. Broader retrieval quality, cross-language support and storage performance remain unmeasured.
