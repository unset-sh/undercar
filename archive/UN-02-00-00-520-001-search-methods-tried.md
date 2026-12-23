---
id: 01a2a027-080e-7185-8886-8ade34015165
code: UN-02-00-00-520-001
title: "Which search methods were tried, and why does BM25 stay?"
status: archived
archived: {from: current, reason: "It belongs to the first search, which `undercar search` replaced"}
replaced_by: UN-02-02-01-520-001
by: agent
files: [src/task.rs, src/passages.rs, src/notes.rs]
based_on: [UN-02-00-00-040-001, UN-02-00-00-040-002]
---

# Which search methods were tried, and why does BM25 stay?

**Keep BM25, whole passages of about 4,096 bytes and at most three hits.** Everything else that was tried lost evidence that BM25 found, or added text without finding more. Measure against the development questions before changing [the ranking](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/src/task.rs), [the passages](../../src/passages.rs) or [the number of hits](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/src/notes.rs). This is about the older modes, which read a list of approved paths. `undercar search` returns up to 10 short excerpts and [no longer uses BM25](../02-retrieval/UN-02-02-01-520-001-search-ranking.md).

| Tried | Result | Decision |
| --- | --- | --- |
| [Tantivy instead of native Git search](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-00-00-320-004-retrieval-comparison.md) | 13 of 15 questions complete, against 10 | Use Tantivy |
| [Reranking with TinyBERT, MiniLM or Ettin](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-00-00-320-004-retrieval-comparison.md#offline-reranker-results) | 9, 10 and 8 of 15, against 13 | No reranker |
| [Granite embeddings, alone or mixed with BM25](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-00-00-320-004-retrieval-comparison.md#paired-paraphrase-results) | Better on rephrased questions, but lost a case that BM25 had | No embeddings yet |
| [Granite on short notes with links](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-02-02-320-001-structured-note-embeddings.md) | The same 6 of 6 as BM25 | No embeddings yet |
| [Smaller passages](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-00-00-320-004-retrieval-comparison.md#markdown-passage-results) | 11 of 15, against 13 | Keep 4,096 bytes |
| [Shortening the evidence automatically](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-00-00-320-004-retrieval-comparison.md#automatic-extraction-results) | 9 of 15, against 13, with 58% less text | Return whole passages |
| [Six hits instead of three](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-03-01-320-004-task-hit-limit.md) | 65% more text and no question more complete | Keep three |
| [Following direct links from a note](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-02-02-320-001-structured-note-embeddings.md#results) | From 2 to 6 of 6 complete | Follow one link |

## Not decided yet

- **Following more than one link.** [The comparison](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-04-01-310-001-traversal.md) has not run. Keep one hop if deeper search adds no useful evidence.
- **[Resolving permitted notes automatically](UN-02-04-01-040-002-permitted-dependencies.md).** Adopt it only if all six pairs of [the plan](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-04-01-320-003-navigation.md#acceptance-for-future-paired-runs) can run, no task gets worse and nothing hidden leaks.
- **SQLite instead of Tantivy** is step 4 of [the build order](../00-common/UN-00-00-00-120-001-build-order.md).

## Limits

These are small sets of questions about this repository. They show whether the evidence was found, not whether an agent did better work. The [19 development questions](../../evaluations/datasets) are in the three CSV files. The held-out questions have not been used.
