---
id: 01a28c77-dbb8-777d-bbc9-fcefa52d7f21
ata: UN-02-00-00-320-004
title: Native Git and Tantivy retrieval on development questions
status: proposed
scope: unset-sh/undercar
related: [UN-02-00-00-040-001, UN-02-00-00-320-003]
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

- **Git** ranked case-insensitive whole-word matches of four or more letters. Sum `ln((N + 1) / (df + 1))` for distinct matching terms per line, using all matching lines for N and lines containing each term for df. Ties kept Git order. The [section method](UN-02-00-00-320-003-simplification-retrieval.md#markdown-section-retrieval-result) grouped the first three lines by heading and expanded within the shared budget. D03's raw lines totaled 4,216 bytes, so the last line was skipped without replacement. For candidate coverage each ranked line expanded independently if its section fit, otherwise the line stood alone.
- **Tantivy** ranked Markdown passages. A temporary trace captured the [first 20 ranges per question](UN-02-00-00-320-004-candidates.json) before packing. Standard output matched the [merged CLI](https://github.com/unset-sh/undercar/commit/6a98a7738fdad5bdfa93d052e500875d89a01f07) byte for byte. The CLI can fill spare space from below rank 20. The two methods use different candidate units, so these results compare complete retrieval paths.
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

Read these one-based ranks in output order against the [frozen candidate ranges](UN-02-00-00-320-004-candidates.json). Verify each range with `git show <commit>:<path>` at the original source pin.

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

## Paired paraphrase results

**Keep BM25.** Granite and hybrid each recovered D04, D09 and D15 on rewrites. On originals both gained D04 but lost D02, failing the [no-regression criterion](https://github.com/unset-sh/undercar/blob/30c1233f067e5915f47e3fec061f656ae3d1f1e7/docs/evaluations/EVAL-010-retrieval-comparison.md#proposed-paraphrase-comparison). Fusion added no complete cases over Granite. These five targeted pairs include both known BM25 misses and one unspecified value. They cannot estimate general accuracy.

| Wording | Method | Required evidence in top 20 | Complete after selection | Passages | Source bytes |
| --- | --- | ---: | ---: | ---: | ---: |
| Original | BM25 | 5/5 | 3/5 | 9 | 17,910 |
| Original | Granite | 5/5 | 3/5 | 14 | 17,250 |
| Original | Hybrid | 5/5 | 3/5 | 11 | 18,476 |
| Rewrite | BM25 | 4/5 | 0/5 | 12 | 17,651 |
| Rewrite | Granite | 5/5 | 3/5 | 12 | 19,451 |
| Rewrite | Hybrid | 5/5 | 3/5 | 11 | 18,379 |

All 69 returned passages matched [pinned Git](#observed-results). Manual review used the same facts and qualifications for each [development original](../../evaluations/datasets/public-context.json) and its fixed rewrite. D15 required the distinction between the USD 5 pilot and the unspecified monthly cap.

| Original ID | Paired paraphrase |
| --- | --- |
| D02 | Under Undercar’s plan, once we learn a source has been withdrawn, how soon must we block reads and erase live copies? |
| D04 | Which details from installing a bundle should I keep to get back to the previous release after updating? |
| D06 | Did DSG-001 settle whether we would rebuild Basic Memory in Rust? |
| D09 | How many links may a lookup traverse, and what can it disclose about a linked item I lack permission to see? |
| D15 | How much are we authorized to spend each month on embeddings after the pilot? |

Both methods independently searched all 133 passages with identical headings and text. The original BM25 top 20 and selections matched the frozen control for all five questions. Hybrid merged the two top-20 lists by path and range, summed `1/(60 + rank)` using one-based ranks and zero for absence, and retained 20. Ties used path then start line. All three used the same greedy selection.

[Granite Small English R2](https://huggingface.co/ibm-granite/granite-embedding-small-english-r2/tree/2ab6fa8ea2d674564defd37171ae19079b864b33) and tokenizer, Apache-2.0, 98,938,597 bytes excluding README. CPU FP32, CLS pooling, no prefixes, normalized 384-dimensional vectors, exact cosine. Longest input 958 of 8,192 tokens, no truncation. Apple M5, one thread, batch size one, Torch 2.7.0, Sentence Transformers 5.4.1 and Transformers 5.7.0.

BM25 indexing took 76.62 ms excluding Git and splitting. Granite loaded in 284 ms after imports and encoded the corpus in 15.407 s, with 705 MiB peak process RSS. Median query times were 0.543 ms for BM25 and 5.385 ms for Granite. Fusion added a median 7.35 µs, with a median summed serial cost of 5.972 ms. Single local run, debug Rust and Python, excluding final selection.

### Why evidence was dropped

The [selection loop](https://github.com/unset-sh/undercar/blob/30c1233f067e5915f47e3fec061f656ae3d1f1e7/src/main.rs#L166-L181) accepts each whole passage that fits, never revisits earlier choices and stops at three. We checked saved ranks and byte counts against Git. Of 30 method/query results, 15 were incomplete. Only BM25 on rewritten D02 lacked required evidence in the top 20. In the other 14, the necessary passages fit together within three passages and 4,096 source bytes excluding line endings.

The table classifies the **first missing required passage in rank order**. Numbers are one-based ranks. “Bytes” means the scan skipped that rank. “Full” means it had already accepted three passages. A dash means complete.

| Question | BM25 | Granite | Hybrid |
| --- | --- | --- | --- |
| Original D02 | — | Full 13 | Bytes 5 |
| Original D04 | Bytes 9 | — | — |
| Original D06 | Full 10 | Full 14 | Full 6 |
| Rewrite D02 | Absent | Bytes 4 | Bytes 10 |
| Rewrite D04 | Full 20 | — | — |
| Rewrite D06 | Bytes 5 | Full 5 | Full 6 |
| Rewrite D09 | Bytes 3 | — | — |
| Rewrite D15 | Bytes 2 | — | — |

Seven skips and seven early stops overlap in cause. **All 14** first missing passages exceeded the bytes left at that point, including those beyond the third selection. Raising only the passage count would leave these gaps. In 10 of 14, retaining rank one already made the known complete set too large, even if every later choice changed.

- **D02:** Granite ranked the [revocation deadline](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/plan.md#L219) at 13 and 4. Its first passage used 711 bytes, leaving 3,385 for a 3,557-byte passage. The rewrite retrieved immediate denial but omitted the 24-hour deadline.
- **D06:** The other four cases were Granite and hybrid on both wordings. Their first passage identified proposal status. The [three required passages](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/DSG-001-minimal-rust-notes-index.md#L1-L35) total 3,621 bytes. On the original, Granite spent 598 bytes on lines 80–82. After three selections, 2,639 bytes remained for the 2,762-byte scope passage.

This explains how order and whole-passage limits interacted. It does not establish why the models ranked those passages first or prove another selector would find the right set. The saved report retained selected ranges and material ranks, not complete score lists. No new inference was needed for this audit.

## Manual evidence span audit

**Shorter excerpts can preserve the required facts, but earlier choices still matter.** We used the expected answers to choose complete paragraphs, list items or front matter by hand from the [paired comparison](#paired-paraphrase-results). We checked each inclusive range against Git at `232d4f08ec2a4eeafec57627f67df5b9bf20974c`. No new retrieval or inference ran.

| Case | Whole evidence passages (bytes) | Excerpts (bytes) | Verbatim Git ranges |
| --- | ---: | ---: | --- |
| D02 | 3,557 | 628 | [plan.md 219](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/plan.md#L219-L219) |
| D04 | 3,165 | 741 | [local-installation.md 15](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L15-L15), [local-installation.md 21](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L21-L21) |
| D06 | 3,621 | 905 | [UN-00-06-00-040-001-minimal-rust-notes-index.md 1–8](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/DSG-001-minimal-rust-notes-index.md#L1-L8), [UN-00-06-00-040-001-minimal-rust-notes-index.md 12](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/DSG-001-minimal-rust-notes-index.md#L12-L12), [UN-00-06-00-040-001-minimal-rust-notes-index.md 16–18](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/DSG-001-minimal-rust-notes-index.md#L16-L18) |
| D09 | 2,881 | 870 | [design.md 630](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L630-L630) |
| D15 | 2,921 | 751 | [design.md 1040](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L1040-L1040) |

D02 keeps both deadlines and the separate backup policy. D04 keeps the revision, manifest hash and consumer rollback limits. D06 preserves proposal status, the open engine decision and the CLI boundary. D09 retains the one-hop and non-disclosure rules. D15 explains why the pilot budget gives no monthly cap.

Of the 15 incomplete outputs, rewritten D02 under BM25 lacked the deadline in its top 20. Extraction cannot recover missing text. For the remaining 14, we kept the indicated whole passages and filled the remaining slots by hand with any missing evidence. We could skip intervening candidates. Each response allowed three ranges and 4,096 UTF-8 source bytes excluding line endings and citations.

| Choices kept fixed | Fits across methods | BM25 only |
| --- | ---: | ---: |
| All selections before the first missing required rank | 3/14 | 2/6 |
| Only the first selection | 12/14 | 4/6 |
| Only the first selection, allowing one contiguous D06 excerpt | 14/14 | 6/6 |

In both BM25 D06 failures, the first selection plus three excerpts needed four slots despite totaling only 3,599 bytes. Taking [lines 1–18](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/DSG-001-minimal-rust-notes-index.md#L1-L18) across three adjacent retrieved passages kept every intervening line and used two slots including the first selection (3,904 bytes). All 14 known evidence sets already fit as whole passages if we could discard the first selection. These counts measure feasibility with known answers, not automatic coverage.

## Automatic extraction results

**Keep greedy BM25.** Block extraction saved 31,972 source bytes (58.3%) but lost D01, D03, D05 and D10. Neither method completed D04 or D06. The extractor failed the [frozen acceptance criterion](https://github.com/unset-sh/undercar/blob/d2c9f4d2f75b0744b2ab4ea33a138134fbe44dcc/docs/evaluations/EVAL-010-retrieval-comparison.md#proposed-automatic-extraction-test).

| Selection | Complete evidence | Ranges | Source bytes |
| --- | ---: | ---: | ---: |
| Greedy BM25 | 13/15 | 28 | 54,862 |
| Block BM25 | 9/15 | 45 | 22,890 |

We reproduced the [control ranks](#selection-audit) on D01–D15. Both methods used the same [20 candidates per question](UN-02-00-00-320-004-candidates.json), three ranges and 4,096 UTF-8 source bytes excluding line endings and citations. No paraphrases, held-out questions, models or services were used.

The disposable harness parsed the four pinned files once with pulldown-cmark 0.13.6. It kept top-level list items with nested content, front matter, tables and fences intact and attached leading headings to the following block within a candidate. No incomplete blocks or orphan headings were skipped. Each pool had its own in-memory Tantivy 0.27.0 index over verbatim blocks. The CLI’s BM25 query logic used only the question, with ties by parent rank then start line. We greedily selected matching blocks without merging, expansion, answer hints or tuning.

Manual Git review confirmed the missing stopping and recording criteria (D01), installation restrictions (D03), lock recovery steps (D05) and connected-mode trigger (D10). D06 retrieved [proposal status](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/DSG-001-minimal-rust-notes-index.md#L1-L8) without [the scope and exclusions](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/DSG-001-minimal-rust-notes-index.md#L12-L18). D15 retained the distinction between a pilot budget and an unspecified monthly cap.

All 45 blocks matched Git and stayed inside their parents. Each entry below gives the one-based frozen candidate rank followed by `@` and the inclusive source lines at `232d4f08ec2a4eeafec57627f67df5b9bf20974c`.

| Case | Selected blocks in order | Bytes |
| --- | --- | ---: |
| D01 | 2@236, 9@227, 10@328 | 1682 |
| D02 | 1@219, 3@1170, 19@848 | 2101 |
| D03 | 1@31, 4@471, 2@1–3 | 1539 |
| D04 | 16@988, 11@72, 6@44 | 1133 |
| D05 | 1@31, 4@182, 12@51 | 1810 |
| D06 | 4@43, 3@1–8, 1@70 | 811 |
| D07 | 1@560–562, 1@564–571, 2@1123 | 973 |
| D08 | 1@626, 3@688, 2@607 | 1820 |
| D09 | 1@630, 10@895, 13@414–422 | 2185 |
| D10 | 1@895, 4@1115, 3@328 | 1804 |
| D11 | 2@893, 1@957–959, 14@199 | 1499 |
| D12 | 1@1044, 1@1042, 9@613 | 1551 |
| D13 | 1@1046, 2@249, 10@1123 | 1166 |
| D14 | 1@218, 2@678, 4@176 | 1370 |
| D15 | 4@1260, 1@1040, 2@52 | 1446 |

One local debug run parsed in 6.57 ms and indexed 1,783 block instances across pools, including repeats. Median temporary build time was 26.42 ms per pool and median search plus selection took 0.456 ms, excluding Git and judging. Source bytes do not measure total tokens. Block size, heading context and scoring statistics changed together. The trial did not test [self-contained notes or concept maps](../../docs/design.md#self-contained-notes-and-concept-maps).
