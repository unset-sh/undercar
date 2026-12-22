---
id: 01a28d0a-e458-7c33-b2f1-90012fe7939e
ata: UN-02-02-02-320-001
title: Does Granite find a better starting note than BM25?
status: proposed
scope: unset-sh/undercar
related: [UN-02-00-00-320-004, UN-01-02-01-320-001, UN-02-05-01-320-001]
sources:
  - id: S1
    url: "https://huggingface.co/ibm-granite/granite-embedding-small-english-r2/tree/2ab6fa8ea2d674564defd37171ae19079b864b33"
    revision: "2ab6fa8ea2d674564defd37171ae19079b864b33"
---

# Does Granite find a better starting note than BM25?

**Keep BM25.** Both rankers selected an acceptable starting note on 6/6 queries. For each, the first note alone covered all required facts on 2/6 queries. One-hop lookup raised that to 6/6, including all three paraphrases. Granite lost no cases but added no complete paraphrase, so the [frozen criterion for a broader trial](https://github.com/unset-sh/undercar/blob/edc42c128d14c51114831d4a051b694eb6fbefba/docs/evaluations/EVAL-013-structured-note-embeddings.md#compare-the-starting-note-and-the-linked-result) was unmet.

## Frozen fixture and scoring

We used the question strings from the [three hash-verified inputs](UN-02-05-01-320-001-local-rag.md#codex-generation-comparison) and their [published paraphrases](UN-02-00-00-320-004-retrieval-comparison.md#paired-paraphrase-results). Both methods ranked the same six complete English notes including YAML, one passage per file. Each note used the [shared header](../../src/templates/README.md#shared-header) and cited the original Git lines. All six IDs passed `--note` preflight as the first hit with `incomplete: false` under the same approved paths, scope and `--include-status proposed`. The two specifications were proposed and the other four notes current.

Either member of a linked pair counted as a starting match. Completeness required every fact in the row.

| Case | Acceptable starting IDs and links | Required evidence for both wordings |
| --- | --- | --- |
| D02 | `SPEC-001` (denial) ↔ `SPEC-002` (cleanup) | [Proposed revocation rules](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/plan.md#L219) cover immediate denial across revisions and caches, active purge within 24 hours of detection, cache ownership and separate backups. |
| D04 | `RUN-001` (saved pin) ↔ `RUN-002` (rollback) | [Installation and rollback](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L15-L21) require keeping revision and manifest SHA-256 together. Releases coexist. A future consumer reselects the earlier revision/path. Pins stay unchanged and there is no latest pointer. |
| D15 | `DDR-001` (budget, standalone) | [Budget decision](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L1040) distinguishes USD 5 total for the pilot from the monthly cap awaiting usage data. |

The unlinked distractor `RUN-003` covered [repeat-install verification](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L19).

## Results

We passed each first-ranked ID manually to the [same structured lookup](../../README.md#look-up-a-structured-note). Only declared direct links could add evidence. Parentheses show first-note source bytes. The last two columns apply to both rankers.

| Query | BM25 first | Granite first | Complete before → after | Total source bytes |
| --- | --- | --- | --- | ---: |
| D02 original | SPEC-001 (474) | SPEC-001 (474) | No → Yes | 1,032 |
| D02 paraphrase | SPEC-002 (558) | SPEC-001 (474) | No → Yes | 1,032 |
| D04 original | RUN-002 (534) | RUN-001 (506) | No → Yes | 1,040 |
| D04 paraphrase | RUN-002 (534) | RUN-002 (534) | No → Yes | 1,040 |
| D15 original | DDR-001 (400) | DDR-001 (400) | Yes → Yes | 400 |
| D15 paraphrase | DDR-001 (400) | DDR-001 (400) | Yes → Yes | 400 |

D02 needed both denial and cleanup. D04 needed both the pin and the rollback procedure. D15 needed no expansion. All 12 responses fit three hits and 4,096 UTF-8 source bytes including YAML and excluding line endings. None reported omissions. All 20 returned ranges, counting repeats, matched the disposable Git snapshot `0473a64c897f8a5971a6117230d431bc8c66f1fc` byte for byte. Manual review checked the cited claims against the original Git lines above. The fixture was removed after verification.

## Runtime and limits

Granite [S1] initially loaded as BF16. The precision check stopped before scoring. With explicit FP32 and the [UN-02-00-00-320-004 settings](UN-02-00-00-320-004-retrieval-comparison.md#paired-paraphrase-results), we encoded each note and query once on CPU using CLS pooling, normalized 384-dimensional vectors and exact cosine. No input exceeded 174 tokens. Model load took 267 ms, corpus encoding 167 ms and median query encoding plus ranking 6.16 ms. The BM25 batch took 148 ms for six queries including Git reads and indexing. We did not isolate BM25 query latency, so the timings cannot establish a speed advantage.

This small authored fixture had two reciprocal pairs and one standalone answer. It left no room to improve linked coverage over BM25. It cannot establish general accuracy or isolate the effect of note structure across datasets. We ran no generation, hybrid ranking, services or held-out cases.
