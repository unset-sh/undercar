---
id: 01a28d6c-3280-7f35-a27d-8f45dfe1d2b6
ata: UN-02-03-01-030-002
title: When does task search open approved code files?
status: historical
archived: {from: current, reason: "Only repeated what the code shows. The type changed on 23 December 2026"}
scope: unset-sh/undercar
tags: [code-search]
code_refs:
  - id: S1
    repository: unset-sh/undercar
    revision: "4dba147eedc59431905e892733faa046d8339215"
    path: src/task.rs
    lines: [34, 47]
  - id: S2
    repository: unset-sh/undercar
    revision: "c7b68d26d14f06bea18112e22d2bf4f35af76d6f"
    path: src/main.rs
    lines: [764, 771]
  - id: S3
    repository: unset-sh/undercar
    revision: "c7b68d26d14f06bea18112e22d2bf4f35af76d6f"
    path: src/lib.rs
    lines: [97, 100]
---

# When does task search open approved code files?

The first question with a location or test cue triggers loading. Words such as `where`, `function` and `tests` set the location flag [S1]. The CLI then reads all approved code paths and reuses the loaded passages for later code searches in that invocation [S2].

A guide question can therefore succeed even if an approved code file is missing. When a later question triggers loading, an absent Git entry produces a missing-path error before ranking code. Check the approved paths at the pinned commit, including files unrelated to that question [S2, S3].
