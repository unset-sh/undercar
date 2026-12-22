---
id: 01a28dd7-f858-7f1e-b3d1-80842a51a7ce
ata: UN-01-02-01-310-002
title: Can a new REF carry an approved tag and related note?
status: historical
scope: unset-sh/undercar
tags: [authoring]
related: [UN-01-02-01-040-001, UN-01-02-01-040-002, UN-01-02-01-320-003, UN-01-02-01-310-001, UN-02-03-01-030-001]
relations:
  UN-01-02-01-320-003: informed-by
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/b4f47188de01d8a74d99f9d2a443fe09a3a924aa"
    revision: "b4f47188de01d8a74d99f9d2a443fe09a3a924aa"
---

# Can a new REF carry an approved tag and related note?

## Scenario

Use the [UN-01-02-01-310-001](UN-01-02-01-310-001-single-note-authoring.md) draft at [S1] for all four [preview tests](../../tests/retrieval.rs). Resolve ownership separately. Review the tag, target, readership and `src/main.rs:27–40` [S1] manually.

## Expected result

| Draft options | Added YAML fields |
| --- | --- |
| Neither | None |
| `--tag code-search` | `tags: [code-search]` |
| `--related UN-02-03-01-030-001` | `related: [UN-02-03-01-030-001]` |
| Both | Both fields |

Compare parsed values. Keep all other metadata, the path, body and citation unchanged. Return one diff per case. Leave neighbors untouched.

Reuse current-note visibility checks. Reject repeated `--tag` or `--related`, a blank tag, a missing, hidden or self target, or either option on an edit. Return no patch on rejection. Defer suggestions, typed links, indexing and writes.
