---
id: EVAL-010
kind: evaluation
title: Native Git and Tantivy retrieval on development questions
status: proposed
scope: unset-sh/undercar
related: [DSG-002, EVAL-009]
---

# Native Git and Tantivy retrieval on development questions

**Tantivy returned the selected evidence for 13 of 15 development questions, compared with 10 for Git.** It used more source bytes. All required passages for the two remaining Tantivy cases were available by rank 15. The [offline reranker comparison](#offline-reranker-results) favored keeping BM25.

## Observed results

Use the [development questions and expected evidence](../../evaluations/datasets/public-context.json) with only the four listed files at [232d4f08](https://github.com/unset-sh/undercar/tree/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs). The first comparison used no model or service. Both comparisons excluded the five held-out questions.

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

## Offline reranker results

**Keep Tantivy BM25.** Neither reranker recovered a missed case while preserving all covered cases. The control below stops at rank 20, so it returned fewer passages than the unrestricted CLI above despite covering the same 13 questions.

| Order | Covered | Passages | Source bytes | Load (ms) | Median scoring (ms/question) | Peak process RSS (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| BM25, first 20 | 13/15 | 28 | 54,862 | — | — | — |
| TinyBERT-L2-v2 | 9/15 | 29 | 54,686 | 52.3 | 76.6 | 92.9 |
| MiniLM-L2-v2 | 10/15 | 26 | 55,127 | 22.6 | 305.1 | 166.1 |

- TinyBERT recovered neither miss and lost D02, D08, D13 and D14.
- MiniLM recovered D04 but lost D01, D02, D05 and D15. It found the [deferred spending decision](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L1260) without the distinction between the pilot budget and a monthly limit.
- Both missed the [revocation deadlines](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/plan.md#L219). All three missed D06's full scope. Manual review used the same evidence criteria above. All 83 returned passages matched the pinned Git ranges byte for byte.

Each model scored the same 300 question and passage pairs once, without answer keys or added metadata. Scores sorted descending with original rank breaking ties. All three orders used the same greedy selection within the frozen 20, skipping passages that did not fit and returning up to three original passages within 4,096 source bytes.

**Configuration remains an open question.** Each tokenizer truncated the right end of the passage in 197/300 pairs at the 512-token limit including the question and special tokens. The returned text stayed intact. BM25 indexed the full passages with heading paths. A reranker could miss a qualification near the end or lack a parent heading. This run did not isolate those effects, compare precision formats or tune settings. It cannot establish why coverage fell.

### Selection audit

Read these one-based ranks in output order against the [frozen candidate ranges](EVAL-010-candidates.json). Verify each range with `git show <commit>:<path>` at the original source pin.

| Case | BM25 | TinyBERT | MiniLM |
| --- | --- | --- | --- |
| D01 | 1, 4 | 1, 4 | 9 |
| D02 | 1 | 2, 18 | 2, 18 |
| D03 | 1, 2, 9 | 1, 2, 9 | 1, 2, 9 |
| D04 | 1, 4 | 9, 11, 18 | 9, 4, 18 |
| D05 | 1, 2, 3 | 2, 4, 3 | 18 |
| D06 | 1, 3, 8 | 3, 4 | 4, 3 |
| D07 | 1, 8 | 1, 19 | 1, 8 |
| D08 | 1, 20 | 10, 4 | 1, 20 |
| D09 | 1, 13 | 1, 13 | 1, 13 |
| D10 | 1 | 1 | 1 |
| D11 | 1, 9 | 1, 11 | 1, 9 |
| D12 | 1 | 1 | 1 |
| D13 | 1, 8 | 2 | 1, 8 |
| D14 | 1 | 17, 2 | 1 |
| D15 | 1 | 1 | 4 |

### Run settings

Apple M5 ARM64, Python 3.12.13, ONNX Runtime 1.32.0 CPU, one intra-op and one inter-op thread, sequential execution, NumPy 2.5.5 and tokenizers 0.21.4 with parallelism off. Both runs used the supported passage-only truncation API after a setup failure before scoring. Load includes tokenizer and session setup. Scoring includes tokenization and 20 sequential inferences per question. These single-run figures exclude retrieval. BM25 reused saved ranks.

Both Apache-2.0 exports used `onnx/model_qint8_arm64.onnx` and their matching tokenizer at the linked revision. Shared tokenizer SHA-256 is `d241a60d5e8f04cc1b2b3e9ef7a4921b27bf526d9f6050ab90f9267a1f9e5c66`.

| Revision | ONNX SHA-256 | Config SHA-256 |
| --- | --- | --- |
| [TinyBERT](https://huggingface.co/cross-encoder/ms-marco-TinyBERT-L2-v2/tree/81d1926f67cb8eee2c2be17ca9f793c7c3bd20cc) | `7497b40504d425ef6482693039690106dca4f1f8d88fb5c4aedd63e73ed6ef68` | `2144195e107cd7ea61556478e7add12986ebfbc3085f924fc0b90c2410604879` |
| [MiniLM](https://huggingface.co/cross-encoder/ms-marco-MiniLM-L2-v2/tree/1b5cd67b15209f24824c50370e0397743aa9b787) | `09fb2faaa61c554136314e6e4476f330638a5b157f1f7715cfe7aa319164b212` | `7868e36c3024c21f7a3ac64e058b36898a331035784cce7ec1496b434aa44c4f` |

## Markdown passage results

**Keep the 4,096-byte grouping target.** Smaller passages saved 232 source bytes across D01–D15 but added eight passages and 259 bytes of JSON output. Coverage fell by two cases with no gains.

| Grouping target | Covered | Passages | Source bytes | JSON output bytes |
| --- | ---: | ---: | ---: | ---: |
| 4,096 bytes | 13/15 | 37 | 59,709 | 67,072 |
| 2,048 bytes | 11/15 | 45 | 59,477 | 67,331 |

The [original CLI](https://github.com/unset-sh/undercar/commit/6a98a7738fdad5bdfa93d052e500875d89a01f07) reproduced the unrestricted control byte for byte. Both runs rebuilt BM25 over the same four pinned documents and used the full ranking. Only the grouping and list-splitting thresholds changed. Both preserved whole blocks and nested items, omitted no oversized blocks and kept the same three-passage, 4,096-byte output limit. All 82 returned passages matched Git.

- D08 lost the [reviewed supersession rule and protection for sibling findings](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L626). D10 kept [general guidance that calls are optional](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L158) but missed [when connected clients should request context](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L898).
- D04 and D06 remained incomplete. D12 split [document and query permissions](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L1042-L1044) across two passages but retained both. D15 still explained the missing monthly limit. The test measured BM25 grouping only. It cannot explain the earlier reranker losses.

## Ettin ONNX compatibility stop

**Blocked before scoring.** We reconstructed all 300 development passages from the pinned Git revision. Replaying the frozen BM25 order reproduced all 28 selections (54,862 source bytes). Manual Git review confirmed 13/15 cases, including D15's unspecified monthly cap. D04 still lacked rollback instructions and D06 lacked the engine decision and CLI scope.

The [Ettin 17M v1 checkpoint](https://huggingface.co/cross-encoder/ettin-reranker-17m-v1/tree/9e4aa35321a6dd1a43ca313f500c4b4f7cfb5cc6) (Apache-2.0) supplied an ARM64 INT8 encoder and separate scoring modules. The verified files totaled 20,980,510 bytes. The encoder SHA-256 was `b485f6bf9da93544a6caee44c3170d12db4d5aa35350ea21d1dfd4a8281ed903` and the tokenizer JSON SHA-256 was `28c5e078e4c52aa37cf0e6de1a212878f3dbd58dd1c70466298efe0b6b86db35`.

On Apple M5 with Python 3.12.13, Sentence Transformers 5.7.0 and Torch 2.7.0, the stock ONNX loader failed during processor initialization. Transformers 4.57.6 could not load `TokenizersBackend`. Optimum ONNX 0.1.0 required Transformers >=4.36 and <4.58, excluding the checkpoint's recorded 5.7.0. We stopped without patches or dependency overrides. The input limit and complete scoring path remain unverified. Neither Ettin nor fusion produced a ranking, timing or memory result. Keep BM25.

## Proposed native PyTorch retry

After separate authorization, allow **30 minutes** for one disposable CPU run. Use the same checkpoint with its native weights and [stock CrossEncoder](https://huggingface.co/cross-encoder/ettin-reranker-17m-v1), without the ONNX extra. A wheel-only dry run on this Mac resolved Python 3.12.13 with Torch 2.7.0, Sentence Transformers 5.4.1 and Transformers 5.7.0. It did not install packages, load weights or run inference. Native results cannot establish INT8 performance. No training, generation, integration, services or held-out cases.

1. **Freeze the control.** Use D01–D15 and the [original 20 candidates per question](EVAL-010-candidates.json) from 4,096-byte grouping. Reconstruct the exact text at the original Git pin and reproduce the [BM25 selection ranks](#selection-audit), 28 passages and 13/15 coverage. Stop on mismatch. The unrestricted 37-passage run is a separate comparison.
2. **Check compatibility first.** Load the pinned tokenizer and native weights locally on CPU. Record licences, versions, hashes, total artifact size and CPU settings. Verify pooling, dense layers and normalization load from the checkpoint and every pair fits the verified input limit including special tokens. Stop on truncation, missing weights, unsupported dependencies, remote code, patches or a need for custom scoring.
3. **Score once.** Supply only the question and verbatim passage, with no headings added, metadata or answer keys. Use one finite relevance score per pair (300 total). Sort descending, breaking ties by original BM25 rank. Reuse those ranks for equal-weight reciprocal rank fusion. With one-based BM25 rank `b` and Ettin rank `e`, sort by `1/(60+b) + 1/(60+e)` descending, then by lower `b`. Fix 60 before scoring and do not tune it.
4. **Compare identically.** For each order, scan only the 20 candidates and skip passages that do not fit. Return up to three original passages within 4,096 source bytes excluding line endings. Manually verify every Git citation and expected fact, including qualifications and D15. Report per-case gains and losses, source bytes, load time, scoring and fusion latency separately, and peak process memory. Consider further evaluation only for an order that recovers D04 or D06 without losing any covered case or citation integrity. Otherwise retain BM25. Development gains alone do not authorize adoption.
