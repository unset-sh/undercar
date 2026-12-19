---
id: EVAL-028
kind: evaluation
title: Did the Rust REF preview reproduce both note changes?
status: current
scope: unset-sh/undercar
tags: [authoring]
related: [TEST-009, DSG-010, EVAL-027]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/b4f47188de01d8a74d99f9d2a443fe09a3a924aa"
    revision: "b4f47188de01d8a74d99f9d2a443fe09a3a924aa"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
  - id: S3
    url: "https://github.com/unset-sh/undercar/tree/9a42759bae3dea4bdab22584ea0ebe29e1486a07"
    revision: "9a42759bae3dea4bdab22584ea0ebe29e1486a07"
---

# Did the Rust REF preview reproduce both note changes?

[TEST-009](../notes/TEST-009-single-note-authoring.md) passed for two disposable single-file patches [S3]. We verified citations manually against Git.

- REF-003 (605 characters with LF endings) cited `src/main.rs:27–40` [S1]. Unlike the [manual draft](EVAL-027-single-note-authoring.md), it omitted tags and the REF-001 link.
- REF-001 (1,274 characters with LF endings) clarified modes at `src/main.rs:56–59` [S2]. Header bytes and links stayed intact.

For each LF and CRLF input, patches matched defaults with `diff.context=0` and `core.autocrlf=true` separately and together. Both applied. Repeated checks found identical hashes and backlinks. Ownership stayed manual. No ID was reserved.
