---
id: EVAL-009
kind: evaluation
title: Simplification retrieval baseline and ranking comparison
status: proposed
scope: unset-sh/undercar
related: [EVAL-008]
---

# Simplification retrieval baseline and ranking comparison

> When should an agent stop a simplification experiment, and what should it record?

**The baseline retrieved partial stopping guidance and missed what to record.** After [PR #50](https://github.com/unset-sh/undercar/pull/50), the [EVAL-008 search](EVAL-008-native-git-retrieval.md#question-based-retrieval-result) ran unchanged at `232d4f08ec2a4eeafec57627f67df5b9bf20974c`. Eight distinct terms matched 380 lines. The first three ranked lines were saved unedited before review, with ties in Git order.

| Rank | Verified source | Matching terms | Support |
| --- | --- | --- | --- |
| 1 | [Design L1170](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L1170) | when, agent, stop, record | Unrelated Langfuse cleanup and export instructions |
| 2 | [Design L176](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L176) | when, agent, what | Unrelated workflow routing guidance |
| 3 | [Design L226](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L226) | when, stop, experiment | General investigation stopping conditions only |

Manual `git show` checks confirmed all three lines. The third says to stop when evidence supports the decision or when scope, risk or authorization changes materially. None mentions simplification or identifies the contents of an experiment record. The two unrelated lines contributed 1,563 of 2,027 text bytes (77%), excluding citation prefixes and line endings. This measures one question. No tuning, model calls or services were involved.

## Proposed comparison

Does adding a local relevance scorer improve the first three results enough to justify another dependency? This is a proposed offline test only.

1. **Freeze the candidates.** Reuse the question, commit and 380 matching lines above. Give each distinct matching term a weight of `ln(381 / (1 + df))`, where `df` counts candidate lines containing that term. Sum weights per line and freeze the ten highest scores. Break ties in Git order. Save the first three as the weighted keyword result.
2. **Check coverage before inference.** Verify against pinned guidance that the ten lines contain evidence for both parts. If either is missing, record a candidate selection gap and stop. A reranker cannot recover excluded text. If the keyword top three already cover both parts without unrelated lines, stop there.
3. **Only if separately authorized**, use one pinned local [Laya](https://github.com/NandhaKishorM/laya) checkpoint to score each of those same ten lines once. Supply only the question and line text. Ask how directly the line answers the question, using ordered labels “unrelated”, “topic only”, “answers one part”, “answers both”. Rank by expected ordinal score, breaking ties in Git order. Record package and checkpoint revisions. Stop if local scoring requires a service or silent truncation. No generated answers, retries or tuning.
4. **Compare the top three.** Preserve the original lines and manually verify every citation with `git show`. Assess stopping conditions and record contents separately as absent, partial or sufficient. Compare unrelated bytes and elapsed time, including model loading. Prefer keywords unless reranking improves coverage without losing support for either part, or reduces unrelated bytes at equal coverage. A gain here justifies testing another question before adoption.

This measures the added value of reranking a keyword shortlist. It cannot establish standalone Laya retrieval quality or a general ranking policy.
