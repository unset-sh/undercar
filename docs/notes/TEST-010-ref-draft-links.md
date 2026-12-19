---
id: TEST-010
kind: test-scenario
title: Can a new REF carry an approved tag and related note?
status: proposed
scope: unset-sh/undercar
tags: [authoring]
related: [DSG-006, DSG-010, EVAL-028, TEST-009, REF-001]
relations:
  EVAL-028: informed-by
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/b4f47188de01d8a74d99f9d2a443fe09a3a924aa"
    revision: "b4f47188de01d8a74d99f9d2a443fe09a3a924aa"
---

# Can a new REF carry an approved tag and related note?

## Scenario

Extend the [preview tests](../../tests/retrieval.rs) with the [TEST-009](TEST-009-single-note-authoring.md) draft at [S1]. After separate owner discovery, preview the same input twice, first unchanged and then with the proposed options `--tag code-search --related REF-001`. Review the existing tag and target manually.

## Expected result

Only `tags: [code-search]` and `related: [REF-001]` differ in the resulting Markdown. Keep the proposed status, ID, path, body and citation. Verify `src/main.rs:27–40` [S1] and readership manually. Return one diff. Leave neighbors untouched.

Reuse current-note visibility checks. Reject a missing, hidden or self target, a blank tag or either option on an edit with no patch. Keep ownership, tags and links explicit. Defer suggestions, typed links, indexing and writes.
