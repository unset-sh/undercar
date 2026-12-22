---
id: 01a28dbc-b3e0-74ef-8e01-3abe075ab11c
ata: UN-01-02-01-310-001
title: Can one Markdown input produce the right note diff?
status: historical
scope: unset-sh/undercar
tags: [authoring]
related: [UN-01-02-01-040-001, UN-02-03-01-030-001]
relations:
  UN-01-02-01-040-001: checks
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/b4f47188de01d8a74d99f9d2a443fe09a3a924aa"
    revision: "b4f47188de01d8a74d99f9d2a443fe09a3a924aa"
---

# Can one Markdown input produce the right note diff?

## Scenario

Walk through [write and check](UN-01-02-01-040-001-note-authoring.md) manually in disposable copies of [S1]. Start each case with a heading, one idea and evidence. Search approved IDs, titles and terms before choosing the owner.

1. **Draft.** How does the Git helper disable lazy fetching and replacement objects? Use `src/main.rs:27–40` [S1]. Expect one proposed [REF](../../src/templates/030-code-reference.md) with an unused ID and filename, title, kind, scope and pinned code reference.
2. **Edit.** Which regular file modes qualify? Confirm [UN-02-03-01-030-001](../02-retrieval/UN-02-03-01-030-001-code-eligibility.md). Clarify `100644` and `100755` in its body using lines 56–59 of its existing S2. Preserve the header, links and decisions.

## Expected result

One single-file diff per case. Suggest tags and links for review. Ambiguous ownership or an ID collision must leave files untouched. Check fields, links, audience and cited ranges manually against Git. Derive backlinks and hashes twice from the same snapshot and compare them without changing Markdown. No commits or publishing.
