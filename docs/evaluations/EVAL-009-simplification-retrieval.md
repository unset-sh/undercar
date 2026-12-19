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

**Laya deferred.** Even the top ten lacked the setup and control details specified by the [Investigation skill](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/skills/investigation/SKILL.md#L20) and [design](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L224). Those references served only as manual checks. Reranking cannot recover absent text. No Laya scoring ran and its quality remains unknown.

## Proposed Markdown section test

Can nearby Markdown supply the missing record details at a reasonable context cost? Run one offline comparison using only the three weighted hits above, in order, at the same commit. The nearby guidance is already known, so this checks a retrieval method on one example.

1. Start with the three original lines. For each hit, locate the nearest preceding Markdown heading and include it through the line before the next heading of any level or end of file. Ignore heading-like text in fenced code. Group hits by file and section, keeping their earliest rank.
2. For this test only, replace each group’s lines with its complete section if the resulting combined source text fits 4,096 bytes, excluding citation prefixes and line breaks. Otherwise retain the original hit lines and flag the fallback. Count each source line once. No truncation, replacement hits or reranking.
3. Save the unedited passages with commit, path and line ranges before scoring. Verify every range manually with `git show`. Compare stopping guidance and record contents separately against the weighted top three. Check for setup and control details, preserved stopping conditions, total bytes and unrelated context. Record gaps and stop without tuning, generation or model scoring.
