---
id: 01a28c5f-0070-71c9-8cb6-a821948061c3
code: UN-02-00-00-040-001
title: "Local Rust retrieval baseline"
status: archived
archived: {from: proposed, reason: "It belongs to the first search, which `undercar search` replaced"}
replaced_by: UN-02-02-01-520-001
by: agent
based_on: [UN-00-06-00-040-001]
---

# Local Rust retrieval baseline

**Use an embedded Tantivy index over a pinned set of Markdown documents.** One Rust CLI invocation reads an approved local Git snapshot, builds an in-memory index, answers one or more queries and exits. Return cited passages for a human or client to read. Keep native Git search as the pilot, comparison and fallback. No implementation is authorized here.

This resolves the first local architecture choice only. A small corpus makes rebuilding practical to try. Measure that cost separately from query time. The [shared service](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/docs/design.md#central-notes-and-automatic-indexing) still needs an engine decision before implementation. Avoid operating two permanent indexes.

## Why this approach

| Evidence | Decision for Undercar |
| --- | --- |
| [RAG](https://arxiv.org/abs/2005.11401) combines external retrieval with generation. [RAGChecker](https://arxiv.org/abs/2408.08067) diagnoses the two stages separately. | Make evidence retrieval independently useful. The client can generate later. Keep model calls out of the retrieval baseline. |
| [BEIR](https://arxiv.org/abs/2104.08663) found BM25 competitive across heterogeneous tasks and stronger average results from more expensive approaches. | Use library BM25 as a reproducible starting point. Its advantage over Git search on our notes is unknown. |
| [Chunk-size research](https://arxiv.org/abs/2505.21700) found different optima by task and embedding model. [UN-02-00-00-320-003](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-00-00-320-003-simplification-retrieval.md) recovered missing context by expanding to a section on one question. | Start with heading boundaries and intact blocks. Neither study establishes a universal byte limit or a reason to drop every fallback. |
| [Lost in the Middle](https://aclanthology.org/2024.tacl-1.9/) found that evidence position can matter. [LongLLMLingua](https://arxiv.org/abs/2310.06839) explores model-assisted compression. | Put strong evidence first and remove repeated spans. Keep verbatim text and qualifications. Avoid inference and rewritten quotations. |
| [cAST](https://aclanthology.org/2025.findings-emnlp.430/) studies syntax-aware code retrieval. [GraphRAG](https://arxiv.org/abs/2404.16130) targets corpus-wide synthesis. | Leave live code to Serena and native tools. Preserve fenced examples. Keep explicit record links and supersession separate from similarity. Defer code indexing and inferred graphs. |
| [Hybrid fusion research](https://arxiv.org/abs/2210.11934) shows that even reciprocal rank fusion is parameter-sensitive. | If vocabulary mismatch causes misses, compare lexical, [pgvector](https://github.com/pgvector/pgvector) and fused results on identical eligible sources. Consider Laya only if evidence already reaches the candidate pool but ranks poorly. |

## What to reuse

- **Search.** [Tantivy 0.27.0](https://docs.rs/tantivy/latest/tantivy/query/struct.TermQuery.html) supports in-memory indexing and term queries. [TopDocs](https://docs.rs/tantivy/latest/tantivy/collector/struct.TopDocs.html) provides BM25 ranking. [SQLite FTS5](https://www.sqlite.org/fts5.html#the_bm25_function) also has BM25 and would be attractive with an existing SQLite store. Prefer one Rust search library over adding SQL storage for this local task. [PostgreSQL text ranking](https://www.postgresql.org/docs/current/textsearch-controls.html#TEXTSEARCH-RANKING) remains a shared candidate with different scoring. Do not assume the rankings transfer.
- **Parsing and CLI.** Prefer [pulldown-cmark 0.13.6](https://docs.rs/pulldown-cmark/latest/pulldown_cmark/struct.Parser.html#method.into_offset_iter) for source byte ranges and [clap 4.6.10](https://docs.rs/clap/latest/clap/) for arguments. [MarkdownSplitter](https://docs.rs/text-splitter/latest/text_splitter/struct.MarkdownSplitter.html) is an option if splitting becomes complicated. Avoid two parsers. Versions identify the docs reviewed. Verify compatibility, licences and pins before adding dependencies.
- **Existing systems.** [Basic Memory](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/00-common/UN-00-06-00-320-003-basic-memory-postgres-fit.md) demonstrated a narrow database lifecycle. [SilverBullet](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/00-common/UN-00-06-00-320-004-silverbullet-text-fit.md) indexed uncommitted changes. [SilverBullet MCP](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/00-common/UN-00-06-00-320-006-silverbullet-mcp-fit.md#text-retrieval-result) also retrieved candidates requiring manual authority review. These trials have yet to establish a commit-bound offline read path with our citations. Keep both available for shared workflows. Prefer supported interfaces and upstream fixes for reproducible gaps over forks or a second notes application.

## One local read path

1. **Freeze the input.** Start with one explicitly approved public-safe path list at a full local commit. Use [Git ls-tree](https://git-scm.com/docs/git-ls-tree) and [cat-file](https://git-scm.com/docs/git-cat-file) to read regular blobs without checkout, replacement objects, lazy fetching or filters. Reject missing or unsupported inputs and incomplete builds. Keep evaluation answers, reports and working-tree edits outside the corpus.
2. **Preserve evidence.** Map parser offsets back to original lines. Index contiguous, non-overlapping section text with its heading path for discovery. Split large sections between complete blocks. Split oversized lists only between complete top-level items, retaining the heading path and each item’s nested content. Keep tables and fenced blocks intact. Flag an indivisible oversized block as omitted. Preserve source status and explicit IDs where supplied. Never infer approval from rank or a heading.
3. **Retrieve.** Match explicit scoped IDs and paths literally. For prose, use the same analyzer for documents and literal question terms, with BM25 over matching terms. Check identifier punctuation separately. Deduplicate by source range and break score ties by path and start line before cutoff. Tantivy's default document-address tie break alone does not guarantee stable order across rebuilds.
4. **Return evidence.** For comparison with UN-02-00-00-320-003, take up to three ranked passages within 4,096 source bytes using its counting convention. Report citation overhead separately. Return original text, repository, commit, path, line range and available status. Surface omissions, conflicts and empty results. Manual Git review decides sufficiency. These comparison limits leave the shared token budget unchanged.
5. **Discard the index.** Rebuild for a new snapshot. If build time becomes material, consider [Git tree differences](https://git-scm.com/docs/git-diff-tree) with blob reuse, deletion and rename handling, and atomic publication. A changed allowlist or parser also invalidates derived state. Recheck eligibility independently before any shared access.

## Decision after the baseline

Use the [local dataset](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/docs/plan.md#local-retrieval-and-evaluation-dataset) once implementation is authorized. Keep the simpler native route if the library adds no useful coverage or context savings. If both miss evidence, inspect source coverage and passage boundaries before adding a model. No result here establishes retrieval quality, shared access control or end-to-end answer accuracy.
