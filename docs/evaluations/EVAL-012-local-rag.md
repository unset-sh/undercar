---
id: EVAL-012
kind: evaluation
title: Three-case local retrieval-to-answer baseline
status: proposed
scope: unset-sh/undercar
related: [EVAL-008, EVAL-010]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/blob/f7e9c1a5d9157f1d8cf9e3d8ede8ed5ce188309b/docs/plan.md#L116-L134"
    revision: "f7e9c1a5d9157f1d8cf9e3d8ede8ed5ce188309b"
code_refs:
  - id: S2
    repository: unset-sh/undercar
    revision: "232d4f08ec2a4eeafec57627f67df5b9bf20974c"
    path: docs/plan.md
    lines: [216, 221]
  - id: S3
    repository: unset-sh/undercar
    revision: "232d4f08ec2a4eeafec57627f67df5b9bf20974c"
    path: docs/local-installation.md
    lines: [15, 21]
  - id: S4
    repository: unset-sh/undercar
    revision: "232d4f08ec2a4eeafec57627f67df5b9bf20974c"
    path: docs/design.md
    lines: [1040, 1040]
  - id: S5
    repository: unset-sh/undercar
    revision: "232d4f08ec2a4eeafec57627f67df5b9bf20974c"
    path: docs/design.md
    lines: [334, 335]
---

# Three-case local retrieval-to-answer baseline

**Two questions had sufficient retrieved evidence. None of the three answers met all requirements.** All seven returned passages matched Git byte for byte. No answer supplied a fully correct citation in the requested format.

## Method

One offline Rust CLI invocation used greedy Tantivy BM25 over the four pinned Markdown paths and the original D02, D04 and D15 development questions [S1]. Each fresh Apple Foundation Models session on macOS 27.2 used `SystemLanguageModel.default`, default settings, the same minimal prompt and one unedited JSON response. We scored the first answer only. No retries, tools during generation, link expansion, shared services or held-out cases.

## Results

| Case | Hits | Source bytes | JSON bytes | Answer bytes | Evidence | Answer | Citation |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| D02 | 2 | 4,068 | 4,497 | 1,329 | Sufficient | Contradictory | Wrong passage |
| D04 | 2 | 3,943 | 4,380 | 828 | Partial | Partial and contradictory | Correct range, malformed |
| D15 | 3 | 4,030 | 4,549 | 407 | Sufficient | Incomplete excerpt | Wrong passage |

Each response stayed within the limits of three hits and 4,096 UTF-8 source bytes excluding line endings. JSON totals include the question, metadata, escaping and framing, excluding the final newline. The prompt and answer are separate.

Manual Git review distinguished evidence available to the reader from the reviewer's reference answers.

- **D02.** The answer denied explicit deadlines after quoting the proposal. Line 219 requires immediate denial on detection and active purge within 24 hours [S2].
- **D04.** The answer named the revision and manifest hash, then said the hits did not specify what to save. The returned lines 1–16 include both at line 15. Rollback steps at line 21 were absent [S3]. The citation used a literal repository placeholder.
- **D15.** The excerpt mentioned a future cap but omitted the distinction between the USD 5 total pilot budget and an undecided monthly limit [S4]. Both D02 and D15 attributed their excerpts to unrelated operations guidance [S5].

This single run cannot isolate the effects of the model, prompt or JSON format. The exact model build was unavailable. Keep manual Git verification. Code-aware tools and structural graphs were outside this baseline.
