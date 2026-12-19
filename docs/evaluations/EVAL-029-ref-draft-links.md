---
id: EVAL-029
kind: evaluation
title: Could authors choose a tag and a related note independently?
status: current
scope: unset-sh/undercar
tags: [authoring]
related: [TEST-010, EVAL-028, DSG-010]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/b4f47188de01d8a74d99f9d2a443fe09a3a924aa"
    revision: "b4f47188de01d8a74d99f9d2a443fe09a3a924aa"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/2ef5a3218e0e7970a32619147edb9f2bf4b4c05b"
    revision: "2ef5a3218e0e7970a32619147edb9f2bf4b4c05b"
---

# Could authors choose a tag and a related note independently?

[TEST-010](../notes/TEST-010-ref-draft-links.md) passed on the [Rust draft](EVAL-028-rust-ref-preview.md) at [S1] using [S2]. Each patch applied in a disposable copy.

| Author choice | REF-003 characters (LF) |
| --- | ---: |
| Neither | 605 |
| `code-search` | 627 |
| `REF-001` | 626 |
| Both | 648 |

Only the requested YAML fields changed. The path, body, pin and neighbors stayed intact. We manually verified `src/main.rs:27–40`, the tag and visibility through GRAPH-002 and REF-002 [S1].

Repeated options, blank tags, missing, hidden or self targets and either option on edits produced no patch. Regression tests also rejected other scopes and unavailable linked notes. Authors chose both values. Suggestion quality remains untested.
