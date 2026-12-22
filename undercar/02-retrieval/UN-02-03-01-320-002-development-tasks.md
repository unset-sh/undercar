---
id: 01a28d5b-ea88-737e-9db4-f700c8f35254
ata: UN-02-03-01-320-002
title: Does task selection support fresh development decisions?
status: current
scope: unset-sh/undercar
related: [UN-02-03-01-320-001]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/f1735c5acedf5fba92513412bc0904e63e83f96b/docs/evaluations"
    revision: "f1735c5acedf5fba92513412bc0904e63e83f96b"
---

# Fresh development tasks

Adding approved code supplied complete evidence for four of six development decisions. Both document modes covered two. The [results CSV](UN-02-03-01-320-002-results.csv) records each response’s ranges, source types, byte count and omissions.

## Comparison

We ran the unchanged local CLI against S1 using the [six frozen questions](UN-02-03-01-320-002-questions.csv), scope and scoring from S2. Each condition received only question text, once per question. DEV-015 stayed unchanged.

1. Unified BM25 over README.md, docs/local-installation.md, guidance/references/retrieval.md, guidance/references/testing.md and the Markdown reports for [UN-02-00-00-320-006](UN-02-00-00-320-006-development-retrieval.md) and [UN-02-03-01-320-001](UN-02-03-01-320-001-task-context.md).
2. Task mode over exactly those documents.
3. Task mode with the same documents plus src/main.rs, src/task.rs, src/notes.rs, src/passages.rs, tests/retrieval.rs, scripts/install-bundle.ts, scripts/install-bundle.test.ts and scripts/evaluate-development.py for every question.

We saved all 18 responses before scoring. Every response returned three hits and flagged omitted evidence. The largest used 7,423 of 8,192 UTF-8 source bytes, excluding line endings. Note expansion stayed within one hop. No retries, tuning, model calls, services or held-out cases were used.

## Manual scoring

We scored only the returned text. Complete requires all requested facts, partial requires some and missing means none. Equivalent evidence counted. Manual review checked support against S1 after scoring. All 54 ranges, including repeats, matched Git byte for byte. Verification supplied no missing facts.

| Condition | Complete | Partial | Missing | Total source bytes |
| --- | ---: | ---: | ---: | ---: |
| Unified BM25 | 2 | 2 | 2 | 34,898 |
| Task documents | 2 | 2 | 2 | 37,456 |
| Task documents and code | 4 | 2 | 0 | 28,438 |

Both document modes scored identically on each task. All ranges below refer to S1.

| Task | Both document modes | With code | Evidence and gaps |
| --- | --- | --- | --- |
| DEV-014 | Partial | Partial | All found pinned input restrictions at `README.md:24`. Code added the extension and regular-file checks at `src/main.rs:40-63`. None returned the documented language list at `README.md:53`. |
| DEV-015 | Missing | Partial | Code found the missing-path error at `src/main.rs:52-55`. No response showed when a location cue triggers loading at `src/main.rs:259-266`. |
| DEV-016 | Partial | Complete | `README.md:62` explained the 64-line limit. Code identified the splitter and how it can divide a function at `src/task.rs:123-150`. |
| DEV-017 | Missing | Complete | Rollback instructions alone did not identify a test. `scripts/install-bundle.test.ts:64-75` checked preservation of old bytes and the original hash on return. |
| DEV-018 | Complete | Complete | `docs/local-installation.md:21` explicitly ruled out automatic cleanup. The preservation test corroborated it. |
| DEV-019 | Complete | Complete | [UN-02-03-01-320-001](UN-02-03-01-320-001-task-context.md) lines 26–33 and 40 limited the 10/10 result to evidence coverage after tuning on that batch. |

Two of seven code hits were unrelated. DEV-017 and DEV-018 both returned `scripts/install-bundle.test.ts:136-149`. Its hash check concerns replacement refs and cannot prove rollback or deletion. Neither lost required evidence.

No score regressed. This small batch measures evidence sufficiency only. Keep the selector unchanged and use the two partial cases to guide the [first knowledge collection](../../docs/plan.md#first-knowledge-collection-and-local-mcp).
