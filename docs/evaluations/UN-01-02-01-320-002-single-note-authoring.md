---
id: 01a28dc1-dc30-757a-b6a5-b45400a30bb1
ata: UN-01-02-01-320-002
title: Could an author draft or edit one note without changing its neighbors?
status: current
scope: unset-sh/undercar
tags: [authoring]
related: [UN-01-02-01-310-001, UN-01-02-01-040-001]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/b4f47188de01d8a74d99f9d2a443fe09a3a924aa"
    revision: "b4f47188de01d8a74d99f9d2a443fe09a3a924aa"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
---

# Could an author draft or edit one note without changing its neighbors?

[UN-01-02-01-310-001](../notes/UN-01-02-01-310-001-single-note-authoring.md) passed manually in two disposable copies of the notes at [S1]. Each produced one single-file diff.

- **Draft.** Proposed REF-003 (737 characters) described local Git reads at `src/main.rs:27–40` [S1]. It linked to UN-02-03-01-030-001.
- **Edit.** UN-02-03-01-030-001 (1,274 characters) clarified modes `100644` and `100755` at `src/main.rs:56–59` [S2]. The header, links and decisions stayed intact.

We paused on ambiguous path matches and rejected occupied UN-02-03-01-030-002 before editing. We checked citations and readership manually. Two passes produced identical file hashes and backlinks per copy. We discarded both copies. REF-003 remains unreserved.

The cases support deriving routine metadata after confirming ownership. They did not test automated safeguards or indexing.
