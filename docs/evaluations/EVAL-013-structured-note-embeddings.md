---
id: EVAL-013
kind: evaluation
title: Does Granite find a better starting note than BM25?
status: proposed
scope: unset-sh/undercar
related: [EVAL-010, EVAL-011, EVAL-012]
sources:
  - id: S1
    url: "https://huggingface.co/ibm-granite/granite-embedding-small-english-r2/tree/2ab6fa8ea2d674564defd37171ae19079b864b33"
    revision: "2ab6fa8ea2d674564defd37171ae19079b864b33"
---

# Does Granite find a better starting note than BM25?

**Proposed, pending separate approval.** Allow 30 minutes for one disposable local retrieval comparison. Keep BM25 as the default. No generation, services, integration, tuning or held-out access. Stop if the pinned model, matching inputs or existing CLI cannot be used without patches.

## Freeze the fixture before scoring

Use only D02, D04 and D15 from the [frozen original questions](EVAL-012-local-rag.md#codex-generation-comparison) and their [published paraphrases](EVAL-010-retrieval-comparison.md#paired-paraphrase-results). Extract only the question strings from the three hash-verified inputs. Keep prompts, earlier hits, answers and scoring criteria out of both rankers.

Commit six short public Markdown notes in one temporary Git repository. Use the [shared header](../note-templates/README.md#shared-header), exact repository scope, one subject, a title and plain paragraphs without body headings so each note forms one CLI passage. Preserve qualifications and cite pinned sources in each header. Freeze the commit, approved paths, statuses, links and six queries before either ranking.

BM25 does not filter by document status. Before ranking or embedding, run `--note` for each of the six IDs with the same approved paths, scope and explicit status selection. Require each ID as the first hit with `incomplete: false`. Stop if any check fails. Both rankers must use all six eligible notes.

Freeze the following scoring key for both wordings before either run. Either member of a linked pair counts as a starting match. Score completeness separately against every required fact in its row.

| Case | Acceptable starting IDs and links | Required evidence for both wordings |
| --- | --- | --- |
| D02 | `SPEC-001` (denial) ↔ `SPEC-002` (cleanup) | [Proposed revocation rules](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/plan.md#L219) cover immediate denial across revisions and caches, active purge within 24 hours of detection, cache ownership and separate backups. |
| D04 | `RUN-001` (saved pin) ↔ `RUN-002` (rollback) | [Installation and rollback](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L15-L21) require keeping revision and manifest SHA-256 together. Releases coexist. A future consumer reselects the earlier revision/path. Pins stay unchanged and there is no latest pointer. |
| D15 | `DDR-001` (budget, standalone) | [Budget decision](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L1040) distinguishes USD 5 total for the pilot from the monthly cap awaiting usage data. |

The sixth note, `RUN-003`, covers [repeat-install verification](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L19). Leave it unlinked as a plausible distractor. Keep each expected evidence set within budget. Never add question wording or case IDs to the notes.

## Compare the starting note and the linked result

1. Rank the same six complete notes, including YAML, for every query. Use the existing CLI’s first BM25 hit. Count an empty result as a miss. Independently embed each note once and each query once using Granite [S1] with the [EVAL-010 settings](EVAL-010-retrieval-comparison.md#paired-paraphrase-results). Use CPU FP32, CLS pooling, no prefixes, normalized 384-dimensional vectors and exact cosine. Break ties by path. No truncation, hybrid ranking or reranking.
2. Pass each winning ID manually to [the same structured lookup](../../README.md#look-up-a-structured-note). Score the first hit alone, then the same response including direct links. Keep visibility checks and declared order. Never append other ranked hits. Share three whole notes and 4,096 UTF-8 source bytes including YAML, excluding line endings and JSON overhead.
3. Record the winning ID, expected-note match, complete evidence before and after links, bytes and omissions per query. Manually check every returned inclusive range with `git show <fixture-commit>:<path>` and verify each claim against the original pinned Git lines. Record model load, corpus encoding and query times separately.

Only consider a broader trial if Granite adds a complete linked result on a paraphrase, loses no complete BM25 result across all six queries and all citations and limits pass. Report ties and regressions. This small authored fixture cannot establish general accuracy or justify changing the default.
