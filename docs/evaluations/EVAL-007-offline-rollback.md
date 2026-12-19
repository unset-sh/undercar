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

The reviewer had already seen the source and expected answer. Independent discovery, automatic passage selection and generation remain untested. The installer was not run. No model calls or services were used.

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
