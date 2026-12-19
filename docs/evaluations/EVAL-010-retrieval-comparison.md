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

| Case | BM25 | TinyBERT | MiniLM | Native Ettin | Fusion | Distinct terms |
| --- | --- | --- | --- | --- | --- | --- |
| D01 | 1, 4 | 1, 4 | 9 | 1, 4 | 1, 4 | 1, 18 |
| D02 | 1 | 2, 18 | 2, 18 | 8, 14, 18 | 2, 18 | 2 |
| D03 | 1, 2, 9 | 1, 2, 9 | 1, 2, 9 | 1, 2, 9 | 1, 2, 9 | 1, 6, 15 |
| D04 | 1, 4 | 9, 11, 18 | 9, 4, 18 | 9, 4, 18 | 3 | 1, 4 |
| D05 | 1, 2, 3 | 2, 4, 3 | 18 | 2, 1, 3 | 1, 2, 3 | 2, 16, 17 |
| D06 | 1, 3, 8 | 3, 4 | 4, 3 | 4, 3 | 1, 3, 10 | 5 |
| D07 | 1, 8 | 1, 19 | 1, 8 | 1, 8 | 1, 8 | 1, 10, 17 |
| D08 | 1, 20 | 10, 4 | 1, 20 | 1, 20 | 1, 20 | 3, 8 |
| D09 | 1, 13 | 1, 13 | 1, 13 | 11, 9 | 1, 13 | 6, 7 |
| D10 | 1 | 1 | 1 | 13, 7 | 1 | 2, 7 |
| D11 | 1, 9 | 1, 11 | 1, 9 | 1, 9 | 1, 9 | 10, 15 |
| D12 | 1 | 1 | 1 | 9, 6 | 1 | 9, 10, 17 |
| D13 | 1, 8 | 2 | 1, 8 | 1, 8 | 1, 8 | 1, 8 |
| D14 | 1 | 17, 2 | 1 | 17, 2 | 2, 17 | 1 |
| D15 | 1 | 1 | 4 | 4 | 1 | 1 |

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

On Apple M5 with Python 3.12.13, Sentence Transformers 5.7.0 and Torch 2.7.0, the stock ONNX loader failed during processor initialization. Transformers 4.57.6 could not load `TokenizersBackend`. Optimum ONNX 0.1.0 required Transformers >=4.36 and <4.58, excluding the checkpoint's recorded 5.7.0. We stopped without patches or dependency overrides. This ONNX attempt stopped before input validation or scoring. INT8 performance remains unknown.

## Native Ettin results

**Keep BM25.** Native PyTorch scored all 300 development pairs without patches or truncation. Neither alternative recovered a missed case while preserving every BM25 success.

| Order | Covered | Passages | Source bytes | Gained vs BM25 | Lost vs BM25 |
| --- | ---: | ---: | ---: | --- | --- |
| BM25, first 20 | 13/15 | 28 | 54,862 | — | — |
| Native Ettin | 8/15 | 33 | 55,254 | D04 | D02, D09, D10, D12, D14, D15 |
| Equal-weight fusion | 11/15 | 29 | 54,850 | — | D02, D14 |

All 90 returned passages matched pinned Git ranges. Manual review confirmed that only Ettin in this comparison recovered [D04 rollback](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L15-L21). Fusion found planned rollback behavior but missed the manifest SHA-256 and current installer limits. Both alternatives missed [D02 revocation and D14 expiry](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/plan.md#L218-L219). All orders missed D06's full scope. D15 counts only when the passage distinguishes the total pilot budget from the unspecified monthly cap.

The [selection audit](#selection-audit) uses the same frozen top 20 and output budget. Stock CrossEncoder scored each question and verbatim passage once. All scores were finite. The longest pair used 954 of 7,999 tokens including special tokens. Fusion reused one-based BM25 and Ettin ranks `b` and `e` with `1/(60+b) + 1/(60+e)`. Both sorts used descending scores and broke ties by lower BM25 rank.

The [same checkpoint](#ettin-onnx-compatibility-stop) used native FP32 weights, CLS pooling, dense layers and layer normalization. Verified files totaled 71,046,734 bytes. The root `model.safetensors` SHA-256 was `f970cbb7ae7f14082852ca6fb91a3171b346bdd9c78e871e1e8a0fdbde98ceb3`. Apple M5 ARM64 CPU, Python 3.12.13, Torch 2.7.0, Sentence Transformers 5.4.1, Transformers 5.7.0, one intra-op and one inter-op thread, batch size one.

Loading after imports and preflight took 132.2 ms. Scoring including tokenization took 8.700 s total, median 589.6 ms per question. Fusion added a median 2.542 µs per question in a separate process. Peak scoring process RSS was 569.7 MiB. These single-run timings exclude retrieval and do not measure cold start or INT8 performance.

## Complementary evidence results

**Keep greedy BM25 selection.** Maximizing distinct question terms lost D02, D03, D09, D10, D11 and D12 without recovering D04 or D06. The alternative saved 621 bytes across 15 questions.

| Selection from the same BM25 top 20 | Covered | Passages | Source bytes |
| --- | ---: | ---: | ---: |
| Greedy BM25 | 13/15 | 28 | 54,862 |
| Distinct terms | 7/15 | 30 | 54,241 |

The control reproduced the [frozen ranks](#selection-audit). For each question we enumerated sets of one to three whole passages within 4,096 UTF-8 source bytes excluding line endings. We maximized distinct shared lowercase `[a-z0-9]+` tokens of at least four characters, breaking ties by fewer passages and then lexicographically earlier BM25 ranks. Selection saw only questions and verbatim passages.

All 58 returned ranges matched pinned Git. Checking only the original material lines gave 6/15 for distinct terms. Manual review credited D08 because [the worked example](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L688) shows the link direction, review requirement and unchanged sibling. Both methods explained the [unspecified monthly cap](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L1040). This tested selection within a lexical pool only.

## Proposed paraphrase comparison

Does semantic retrieval find evidence BM25 misses when the wording changes? After separate approval, allow **30 minutes** for one disposable local CPU comparison. Use the [five development originals](../../evaluations/datasets/public-context.json) identified below and freeze these paraphrases before scoring. Include both BM25 misses, two previously covered policy questions and one unspecified value. This targeted sample cannot estimate overall accuracy.

| Original ID | Paired paraphrase |
| --- | --- |
| D02 | Under Undercar’s plan, once we learn a source has been withdrawn, how soon must we block reads and erase live copies? |
| D04 | Which details from installing a bundle should I keep to get back to the previous release after updating? |
| D06 | Did DSG-001 settle whether we would rebuild Basic Memory in Rust? |
| D09 | How many links may a lookup traverse, and what can it disclose about a linked item I lack permission to see? |
| D15 | How much are we authorized to spend each month on embeddings after the pilot? |

1. Use the [original four files and Git pin](#observed-results) and identical 4,096-byte grouping. Reproduce the five original BM25 top-20 lists and greedy selections or stop. Before retrieval, pin one small local text embedding model, tokenizer, licence, revision and documented query/document settings. Stop if full inputs cannot fit without truncation or patches. No model sweep, reranking, generation, services, integration or held-out access.
2. For each of the ten queries, independently search the **full pinned corpus** with Tantivy BM25 and exact cosine similarity. Use the same heading and passage text. Embed passages once and reuse the vectors. Take up to 20 per method. For hybrid, deduplicate their union by path and line range and sum `1/(60 + rank)` across the lists using one-based ranks and zero for absence. Keep the best 20. Break all score ties by path then start line. Supply only the query wording, excluding case labels and answer keys.
3. Use the same greedy packing for all three orders, skipping non-fitting passages within three whole passages and 4,096 source bytes. Report originals and paraphrases separately. Manually check every citation and required fact against Git, credit equivalent evidence and require D15 to explain the gap. Distinguish evidence absent from the top 20 from evidence dropped during packing. Record per-case gains and losses, returned bytes, model size, indexing and query time separately.
4. Only consider a larger evaluation if a method improves complete paraphrase coverage over BM25 without losing any covered original or paraphrase or introducing citation errors. Keep BM25 as the default regardless of this pilot.
