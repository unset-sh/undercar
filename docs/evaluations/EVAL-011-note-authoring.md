---
id: EVAL-011
kind: evaluation
title: Self-contained notes and a concept map
status: proposed
scope: unset-sh/undercar
related: [EVAL-010]
---

# Can two short notes explain source revocation?

Allow 20 minutes for a manual walkthrough after separate approval. Use three disposable Markdown files based on [Undercar’s proposal](https://github.com/unset-sh/undercar/blob/d075fc6e63a0d99afebc2ba3f19aca2a681577d1/docs/plan.md#L270-L271). Keep the example IDs local to the exercise. No repository migration, implementation, model calls, services or held-out cases.

| File | Question | Evidence to preserve |
| --- | --- | --- |
| `SPEC-012.md` | When do reads stop? | Detection immediately blocks every revision and dependent retrieval cache, even during ordinary retention. |
| `SPEC-013.md` | When must copies disappear? | The active purge deadline runs from detection. Preserve the 24-hour limit, covered copies, shared-cache ownership exception and separate backup lifecycle. |
| `GRAPH-001.md` | How do these actions relate? | Label each connection with its supporting ID. Distinguish loss of access, active cleanup and backups. |

## Size guide for this trial

Aim for **600–1,200 characters per note** including spaces, YAML and citations. Shorter is fine. Around 1,500 characters, look for independently changeable conclusions. Keep conditions and exceptions together. Try three to six labeled connections on one map. These are starting points, not validation rules.

Record characters and UTF-8 bytes per file. Check whether all three complete files fit in **4,096 source bytes** together, including headers and inline citations, excluding line endings. Multibyte characters cost more than one byte. Report overflow separately from correctness. Never trim a qualification to pass.

## Walkthrough

1. Read each [note](../design.md#self-contained-notes-and-concept-maps) alone. Require proposed status, scope and its own pinned citation. Check the answer and exceptions manually with `git show d075fc6e63a0d99afebc2ba3f19aca2a681577d1:docs/plan.md` at lines 270–271. Ordinary retention grants no extension after revocation.
2. Simulate [linking while writing](../design.md#linking-while-writing) by hand. Start with the access note, then add cleanup. Reuse `revocation` as a tag. Expect one supported `related` link from cleanup to access and both IDs on the map. Repeat the edit without duplicates or reciprocal writes. A shared tag or ambiguous title alone must add nothing.
3. Follow the map one hop. Check that each arrow agrees with its cited note. Treat one target as superseded, then restricted. Never promote it through a link. If the raw map would reveal restricted information to repository readers, withhold it before commit.

Record any missing fact, unsupported link or disclosure. A pass requires correct standalone answers, supported links and safe visibility. This can check the expected behavior of an authoring workflow. It cannot measure automatic link accuracy or retrieval gains. Keep [greedy BM25](EVAL-010-retrieval-comparison.md#automatic-extraction-results) unchanged.
