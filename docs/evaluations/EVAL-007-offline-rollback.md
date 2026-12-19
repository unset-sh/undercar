---
id: EVAL-007
kind: evaluation
title: Offline rollback retrieval
status: proposed
scope: unset-sh/undercar
related: [EVAL-006]
---

# Offline rollback retrieval

**One passage sufficed for manual review.** After [PR #42](https://github.com/unset-sh/undercar/pull/42), a native Git search used rollback, consumer pin and previous release terms without a path filter. The pinned revision predates the question and answer key. One of the three allowed passages was enough.

The reviewer had already seen the source and expected answer. The initial retrieval check used no model or service. The installer was not run. A separate generation check follows below.

## Retrieval input

Does installing a new Undercar bundle switch existing consumers, and how would rollback work?

> A different commit installs alongside previous releases. There is no `latest` pointer and no automatic cleanup. Re-selecting a previous revision/path lets a future consumer return to it; this installer does not modify consumers or their pins. Repository removal and shared-release deletion are not implemented.

[998a6905260e78f3938f8a5789ad4cbf80987464 — docs/local-installation.md L21](https://github.com/unset-sh/undercar/blob/998a6905260e78f3938f8a5789ad4cbf80987464/docs/local-installation.md#L21)

## Manual assessment

The numbered output of `git show 998a6905260e78f3938f8a5789ad4cbf80987464:docs/local-installation.md` matched the quoted passage exactly at line 21. It supports all three points.

- Releases install alongside earlier versions.
- Installation leaves consumers and their pins unchanged.
- A consumer can return to an earlier release by selecting its revision or path. The installer does not switch it automatically.

This is evidence about the documented installer behavior. The source describes consumer integration as future work.

## Offline generation result

**Partial answer, accurate citation.** After [PR #43](https://github.com/unset-sh/undercar/pull/43), one fresh Apple Foundation Models session on macOS 27.2 used the default on-device model. The exact model build was not recorded. The session received only the [retrieval input](#retrieval-input) and this instruction, without tools, chat history or the assessment.

> Answer briefly using only the supplied passage. Cite the supplied source with its commit, path and line number.

The answer was saved before scoring. There were no retries or external services.

```text
Installing a new Undercar bundle does not switch existing consumers, and rollback works by re-selecting a previous revision/path without modifying consumers or their pins.
[998a6905260e78f3938f8a5789ad4cbf80987464 — docs/local-installation.md L21]
```

The answer correctly described the effect on existing consumers and how to reselect an earlier release. It omitted that releases coexist, which explains why the previous release remains available. It also attached the unchanged-pins guarantee to rollback. The passage limits that guarantee to installation. A consumer may need to change its selection.

Manual `git show` verification confirmed the cited commit, path and line. One response with supplied evidence leaves independent discovery, automatic passage selection and end-to-end RAG untested.

## Proposed completeness check

For one future comparison, append only this sentence to the original instruction.

> Address each part of the question, explain what makes the answer possible, and keep each qualification attached to the action it describes.

Use the same input and default model in a fresh session. Withhold the answer key and prior response. Save the first answer, then check all three points above, the scope of any guarantees and the Git citation separately. A complete answer must cover all three points without unsupported claims and cite the correct source. One comparison cannot establish a general improvement.
