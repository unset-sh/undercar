---
id: 01a28c1b-67c0-7672-9fc8-a2a227aae748
ata: UN-02-00-00-320-001
title: Offline rollback retrieval
status: proposed
scope: unset-sh/undercar
related: [UN-00-06-00-320-006]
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

## Prompt-only comparison

**The second answer was also partial.** After [PR #44](https://github.com/unset-sh/undercar/pull/44), one fresh session used the same Apple Foundation Models default on macOS 27.2 and byte-identical retrieval input. The exact model builds could not be compared. The only change to the runner was appending this sentence to the original instruction.

> Address each part of the question, explain what makes the answer possible, and keep each qualification attached to the action it describes.

The session received no prior answer, assessment or tools. The first response was saved before scoring. There were no retries or external services.

```text
Yes, installing a new Undercar bundle does not switch existing consumers, and rollback is possible through re-selecting a previous revision/path. The installer does not modify consumers or their pins ([998a6905260e78f3938f8a5789ad4cbf80987464 — docs/local-installation.md L21]).

- **Switching consumers**: Not possible, as the installer does not modify consumers or their pins.
- **Rollback**: Possible by re-selecting a previous revision/path, allowing a future consumer to return to it.
```

| Check | Comparison with the first answer |
| --- | --- |
| Why rollback works | Both omitted that releases remain installed side by side. |
| Effect on consumers | The second answer correctly tied unchanged pins to installation, but its opening “Yes” contradicted the sentence that followed. “Not possible” overstates the restriction unless limited to what the installer does. |
| Rollback action | Both correctly identified reselecting the prior revision or path. |
| Citation | Both matched the full commit, path and line in the [retrieval input](#retrieval-input), manually checked with `git show`. |

The second response qualified one claim better without improving coverage. One comparison cannot establish a general prompt effect. No shared guidance changed. Independent passage selection and end-to-end RAG remain untested.
