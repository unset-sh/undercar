---
id: 01a29f0c-82d8-7d70-9b21-2633bf4c6bc5
ata: UN-03-03-01-320-001
title: Does a pinned Clippy warning survive a local round trip?
status: current
scope: unset-sh/undercar
tags: [evidence]
related: [UN-03-03-01-040-001]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/eaebfa40773e8960ff223022414c2eb7bfd50790"
    revision: "eaebfa40773e8960ff223022414c2eb7bfd50790"
---

# Does a pinned Clippy warning survive a local round trip?

Yes, for [one warning](../notes/UN-03-03-01-040-001-local-evidence.md). We ran Clippy 0.1.97 on an archive of the pinned Rust sources and manifests [S1]. The original pilot returned 974 bytes. On both v1 runs, including the replay with ATA reservations, import and a separate read returned identical JSON at **978 bytes** including the newline, within 8,192 bytes. The fresh SQLite store carried the v1 marker. Changing only the project returned insufficient evidence without links.

We checked the unwrap at `src/notes/refs/preview.rs:11` and the preview test at `tests/retrieval.rs:889` against Git [S1]. The test exercises preview. Its presence does not establish a panic or coverage of that warning. The declared Atomic Notes component and evidence code gave `UN-01-01-01-420-001`.

Separate [Git fixture](../../tests/evidence.rs) and [store tests](../../src/evidence/store.rs) passed with lost or rewound counters and SQLite ANALYZE. They rejected ownership mismatches and apparent tests in comments or strings. The importer trusts the caller's build provenance. Broader retrieval quality, cross-language support and storage performance remain unmeasured.
