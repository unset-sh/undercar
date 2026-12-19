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

## Weighted keyword result

**Stopping guidance improved from partial to sufficient. Record contents improved from absent to partial.** After [PR #51](https://github.com/unset-sh/undercar/pull/51), the same 380 lines reproduced the original top three before weighting. Each line then scored the sum of `ln(381 / (1 + df))` for each distinct matching term, where `df` counts candidate lines containing that term. Ties retained Git order. The top ten and top three were saved before review. Git search took 57.5 ms and ranking took 2.9 ms in this single run, excluding verification.

| Rank | Pinned Git source | Score | Assessment |
| --- | --- | --- | --- |
| 1 | [docs/plan.md L227](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/plan.md#L227) | 7.9045 | Evaluation checklist, no direct answer |
| 2 | [docs/design.md L220](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L220) | 6.2872 | Experiment sequence and partial record contents |
| 3 | [docs/design.md L226](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L226) | 6.0646 | Stopping conditions |
| 4 | [docs/design.md L236](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L236) | 6.0646 | Debugging, adjacent context |
| 5 | [docs/design.md L1170](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L1170) | 5.9183 | Unrelated trace cleanup |
| 6 | [docs/design.md L402](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L402) | 5.0270 | Documentation workflow |
| 7 | [vendor/ponytail/skills_ponytail_SKILL.md L21](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/vendor/ponytail/skills_ponytail_SKILL.md#L21) | 5.0270 | General scoping |
| 8 | [docs/design.md L176](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L176) | 5.0060 | Workflow routing |
| 9 | [docs/design.md L152](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L152) | 4.8521 | Investigation context |
| 10 | [docs/plan.md L222](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/plan.md#L222) | 4.8521 | Proposed finding records and version evidence, partial |

Manual `git show` and byte checks confirmed all ten lines. The top three contained 1,526 source bytes excluding citation prefixes and line breaks. The first 698 bytes supplied no direct answer. Rank 2 connected the simplification experiment to the stopping conditions at rank 3. Stop once evidence supports the decision or scope, risk or authorization changes materially. Rank 2 also identified the question, existing evidence, experiment, observation, decision or gap and next action.

**Laya deferred.** Even the top ten lacked the setup and control details specified by the [Investigation skill](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/skills/investigation/SKILL.md#L20) and [design](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L224). Those references served only as manual checks. Reranking cannot recover absent text. If revisited, evaluate Laya as a second-stage relevance scorer over retrieved passages using labeled Undercar questions. Intent classification is a separate task. No Laya scoring ran and its quality on this corpus remains unknown.

## Markdown section retrieval result

**Both parts had sufficient evidence for this question.** The [test defined in PR #52](https://github.com/unset-sh/undercar/blob/7a49313473984fe6898ba84b5fcbab26c4b4e8d5/docs/evaluations/EVAL-009-simplification-retrieval.md#proposed-markdown-section-test) kept the three weighted hits and pinned revision unchanged. Hits in the same section shared one expansion, from the heading up to the next heading of any level. An expansion that exceeded the combined 4,096-byte budget fell back to the original hit lines.

| Weighted ranks | Saved passage | Source bytes |
| --- | --- | ---: |
| 1 | The 13,298-byte planning section exceeded the budget. Only [plan line 227](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/plan.md#L227) remained. | 698 |
| 2 and 3 | Design lines 220 and 226 expanded once to the [Investigation section, lines 218–229](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L218-L229). | 2,275 |

Manual `git show` and byte checks verified both saved ranges. The context grew from 1,526 to 2,973 source bytes, an increase of 1,447 excluding citation prefixes and line breaks. Line 226 preserved the stopping conditions. Line 224 supplied the missing setup and control details alongside expected behavior, sources and versions, observations, conclusions and limits, decision and next action. The planning checklist and the example caveat on design line 228 added no direct answer.

The nearby guidance was known in advance. This result establishes evidence coverage for one example only. Laya remains deferred. No reranking, generation or services were used.

## Context reduction result

**Removing the planning fallback saved 698 source bytes (23.5%) and preserved both answers for this question.** The [comparison scoped in PR #53](https://github.com/unset-sh/undercar/pull/53) kept the question and [Investigation section](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L218-L229) unchanged. Only [plan line 227](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/plan.md#L227) and its citation were omitted. Manual `git show` and byte checks confirmed both ranges. Source text fell from 2,973 to 2,275 bytes, excluding citations and line endings.

- **When to stop.** Line 226 retains the decision threshold, material changes in scope, risk or authorization, and the agreed budget and permissions.
- **What to record.** Lines 220–224 retain expected behavior, sources and versions, setup and control, observations, limits, decision or unresolved gap and next action. They also preserve failures and distinguish observations from implementation.

The omitted checklist concerns a separate evaluation. This known example establishes manual evidence coverage only. It does not justify discarding fallback lines generally.

## Proposed second question

> Under the Undercar plan, when must access stop after source revocation is detected, and when must active copies be purged?

Run one offline comparison at the same pinned revision. Use the [weighted method](#weighted-keyword-result) with this question’s own terms and candidate counts. Replace 381 in the weight formula with the new matching line count plus one. Keep the first three hits in rank order and repeat the [section expansion](#markdown-section-retrieval-result) with the same 4,096-byte budget.

Save the unedited result and a copy omitting only fallback lines and their citations. If there is no fallback, report that the reduction was untested. If every hit falls back, record that removal leaves no evidence. Do not substitute another question or passage.

Verify each range manually with `git show`. Score access cutoff and active-copy purge separately before and after removal, including timing and scope qualifications. Record bytes saved and any lost support. Count a reduction as useful only if both answers remain sufficient. Stop without tuning, generation or Laya scoring.
