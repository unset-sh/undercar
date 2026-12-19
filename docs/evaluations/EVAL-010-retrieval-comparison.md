---
id: EVAL-010
kind: evaluation
title: Native Git and Tantivy retrieval on development questions
status: proposed
scope: unset-sh/undercar
related: [DSG-002, EVAL-009]
---

# Native Git and Tantivy retrieval on development questions

**Tantivy returned the selected evidence for 13 of 15 development questions, compared with 10 for Git.** It used more source bytes. All required passages for the two remaining Tantivy cases were available by rank 15. That gives us a reason to test reranking. It does not establish that either model will improve selection.

## Observed results

Use the [development questions and expected evidence](../../evaluations/datasets/public-context.json) with only the four listed files at [232d4f08](https://github.com/unset-sh/undercar/tree/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs). The five held-out questions were excluded. No model or service ran.

| Measure | Weighted Git | Tantivy BM25 |
| --- | ---: | ---: |
| Final responses covering the selected evidence | 10/15 | 13/15 |
| Questions where a subset of the first 10 could cover it | 12/15 | 14/15 |
| Questions where a subset of the first 20 could cover it | 13/15 | 15/15 |
| Final passages verified against Git | 41/41 | 37/37 |
| Total source bytes | 42,491 | 59,709 |

Final responses and candidate subsets had the same limit of three passages and 4,096 UTF-8 source bytes per question, excluding citations and line endings. The subset check used known evidence to ask what was possible. It did not change the returned results. D15 counts only for evidence that the [monthly limit was unspecified](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L1040). Among the 14 answerable questions the final counts were 9 and 12.

- **Git** ranked case-insensitive whole-word matches of four or more letters. Sum `ln((N + 1) / (df + 1))` for distinct matching terms per line, using all matching lines for N and lines containing each term for df. Ties kept Git order. The [section method](EVAL-009-simplification-retrieval.md#markdown-section-retrieval-result) grouped the first three lines by heading and expanded within the shared budget. D03's raw lines totaled 4,216 bytes, so the last line was skipped without replacement. For candidate coverage each ranked line expanded independently if its section fit, otherwise the line stood alone.
- **Tantivy** ranked Markdown passages. A temporary trace captured the [first 20 ranges per question](EVAL-010-candidates.json) before packing. Standard output matched the [merged CLI](https://github.com/unset-sh/undercar/commit/6a98a7738fdad5bdfa93d052e500875d89a01f07) byte for byte. The CLI can fill spare space from below rank 20. The two methods use different candidate units, so these results compare complete retrieval paths.
- **Verification** matched all 78 returned texts to the pinned Git ranges and checked meaning manually. The table below identifies the material lines used for coverage, within the dataset citations. A missing line need not mean every relevant fact was absent. D08 needs only line 626. This small local run measures evidence coverage, not generated answers, generalization or comparable end-to-end latency.

| Case | Material lines under `docs/` | Git final | Tantivy final |
| --- | --- | --- | --- |
| D01 | design.md 224, 226 | Covered | Covered |
| D02 | plan.md 219 | Covered | Covered |
| D03 | local-installation.md 3, 11 | Incomplete | Covered |
| D04 | local-installation.md 15, 21 | Incomplete | Incomplete |
| D05 | local-installation.md 23 | Covered | Covered |
| D06 | DSG-001-minimal-rust-notes-index.md 5, 12, 18 | Incomplete | Incomplete |
| D07 | design.md 562 | Covered | Covered |
| D08 | design.md 626 | Covered | Covered |
| D09 | design.md 630 | Covered | Covered |
| D10 | design.md 895, 898 | Incomplete | Covered |
| D11 | design.md 959 | Incomplete | Covered |
| D12 | design.md 1044 | Covered | Covered |
| D13 | design.md 1046 | Covered | Covered |
| D14 | plan.md 218 | Covered | Covered |
| D15 | design.md 1040 | Gap explained | Gap explained |

Git still missed D04, D06 and D10 at depth 10, and D04 and D06 at depth 20. Tantivy could cover [D04 rollback](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L15-L21) with ranks 4 and 9 (3,165 bytes). [D06 proposal scope](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/DSG-001-minimal-rust-notes-index.md#L1-L18) needed ranks 3, 10 and 15 (3,621 bytes).

## Proposed offline reranker test

After separate authorization, allow **45 minutes for one local CPU comparison**. No application integration, service, training, generation, hosted inference or held-out cases.

1. Use the ARM64 INT8 ONNX exports of [TinyBERT-L2-v2](https://huggingface.co/cross-encoder/ms-marco-TinyBERT-L2-v2/tree/main/onnx) and [MiniLM-L2-v2](https://huggingface.co/cross-encoder/ms-marco-MiniLM-L2-v2/tree/main/onnx) from the MS MARCO cross-encoders. Pin and record model and tokenizer revisions, file hashes, licences, runtime and CPU settings before scoring. Stop if local execution needs patches, remote code or an unsupported export.
2. Reconstruct the saved ranges with `git show <commit>:<path>` using inclusive one-based lines. Verify the pin, paths and ordered ranges before use. Give each model only the same 15 questions paired with the same 20 verbatim passages per question (300 pairs per model). No answer keys or metadata. Use each matching tokenizer, a 512-token pair limit including special tokens, and truncate only the passage for scoring. Record truncations.
3. Compare original BM25 order with each model's descending relevance scores, breaking ties by original rank. Use only those 20 candidates for **all three** runs. Scan in order, skip passages that do not fit and return up to three original, untruncated passages within 4,096 source bytes. Record the restricted BM25 control separately from the full CLI result above.
4. Manually verify every returned Git citation and expected fact, including qualifications and D15. Record gained and lost cases, source bytes, model load time, per-question scoring latency and peak memory on the same machine. Consider a follow-up only if a model recovers at least one miss without losing a previously covered case or citation integrity. Otherwise keep BM25. Even a gain here requires independent evaluation before adoption.
