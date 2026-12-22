---
id: 01a28c28-b9e8-75cd-953d-407cb08ff975
ata: UN-02-00-00-320-002
title: Native Git retrieval for an install lock question
status: proposed
scope: unset-sh/undercar
related: [UN-02-00-00-320-001]
---

# Native Git retrieval for an install lock question

**Both parts of the question had supporting evidence in the first match.** After [PR #45](https://github.com/unset-sh/undercar/pull/45), a case-sensitive `git grep -n -F` search for the predefined phrase `install lock` covered the pinned revision without a path filter. The search returned two lines under a cap of three. Both were saved in Git order before review, with no edits or substitutions.

## Retrieval input

```text
What does the install lock protect, and what can happen if installation is interrupted?

232d4f08ec2a4eeafec57627f67df5b9bf20974c:docs/local-installation.md:23:Each revision has an exclusive install lock. Cooperating installers cannot publish that revision concurrently. New files are prepared and verified in a temporary sibling directory before rename; normal failures clean up only that attempt's staging directory and lock. A killed process can leave a lock/staging directory: inspect it and confirm no installer is active before manually removing those specific leftovers. Never delete a release to bypass a verification error. Installation directories must be owned and controlled by the invoking user; protection against other processes deliberately modifying files during installation is outside this local tool's scope.
232d4f08ec2a4eeafec57627f67df5b9bf20974c:scripts/install-bundle.test.ts:127:test("refuses a source-checkout destination and preserves an existing install lock", async () => {
```

## Manual assessment

Numbered `git show` output confirmed both citations. The saved lines also matched the source bytes exactly.

- The [installation guide, line 23](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L23) explains that the lock prevents cooperating installers from publishing the same revision concurrently. Normal failures clean up that attempt’s staging directory and lock. A killed process can leave them behind. Before removing those specific leftovers, confirm no installer is active.
- The [test title, line 127](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/scripts/install-bundle.test.ts#L127) names a case involving an existing lock. The title alone cannot establish the lock’s behavior or cleanup guarantees.

The retrieval step used a predefined phrase and ran without an installer, model or service.

## Offline generation result

**Partial answer, valid citation.** After [PR #46](https://github.com/unset-sh/undercar/pull/46), one fresh Apple Foundation Models session on macOS 27.2 used `SystemLanguageModel.default`. The exact model build was not recorded. The session received the [original UN-02-00-00-320-001 instruction](UN-02-00-00-320-001-offline-rollback.md#offline-generation-result) and the [retrieval input](#retrieval-input) above, including both matches byte for byte. It received no assessment, history or tools. The first response was saved before review. No retries or external services were used.

```text
The install lock protects each revision from being published concurrently by cooperating installers. If installation is interrupted, a killed process can leave a lock/staging directory; inspect it and confirm no installer is active before manually removing those specific leftovers (232d4f08ec2a4eeafec57627f67df5b9bf20974c:docs/local-installation.md:23).
```

Manual `git show` verification confirmed the cited commit, guide path and line 23. The response correctly described the same-revision lock, possible leftovers after a killed process and the check before manual removal. It cited the supporting guide and omitted the test title from its citation.

The answer omitted that normal failures clean up the attempt’s staging directory and lock. The guide included this distinction, so the retrieved evidence was sufficient even though the answer was incomplete. This generation run used the two fixed-phrase matches.

## Question-based retrieval result

**The first hit covered both parts of the question. The other two added no supporting evidence.** After [PR #47](https://github.com/unset-sh/undercar/pull/47), the search reused only the question from the [retrieval input](#retrieval-input) and revision `232d4f08ec2a4eeafec57627f67df5b9bf20974c`. No phrase, path filter or answer key was supplied.

The question yielded eight distinct words of at least four letters — `what`, `does`, `install`, `lock`, `protect`, `happen`, `installation` and `interrupted`. Case-insensitive whole-word Git search found 234 matching text lines. Lines were ranked by the number of distinct terms in their content, keeping Git order for ties. The first three were saved unchanged before review.

| Rank | Source | Matching terms | Evidence |
| --- | --- | --- | --- |
| 1 | [Installation guide, line 23](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L23) | install, lock, installation | Explains how the lock prevents concurrent publication of the same revision, normal cleanup and possible leftovers after forced termination. |
| 2 | [README, line 7](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/README.md#L7) | does, installation | General setup information. The second term occurs in a link target. |
| 3 | [Design, line 13](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/design.md#L13) | does, install | Describes the scope of a proposal. |

Manual `git show` checks confirmed all three citations. The two unnecessary lines added 775 bytes of text alongside the 668-byte guide passage, excluding citation prefixes and line breaks. This known question demonstrates sufficient evidence without a hand-picked phrase. It cannot establish a general ranking cutoff. This retrieval-only run stopped before generation. No model calls or services were used.

## End-to-end offline RAG result

**Retrieval and citation checks passed for this known question. Answer completeness was partial.** After [PR #48](https://github.com/unset-sh/undercar/pull/48), one disposable run repeated the [question-based search](#question-based-retrieval-result) and sent the question and all three ranked lines directly to a fresh Apple Foundation Models session. It used the original UN-02-00-00-320-001 instruction with `SystemLanguageModel.default` on macOS 27.2. The exact model build was unknown. The input and first answer were saved before review. No manual selection, retries or external services were involved.

```text
The install lock protects each revision, preventing cooperating installers from publishing that revision concurrently (232d4f08ec2a4eeafec57627f67df5b9bf20974c:docs/local-installation.md:23). If installation is interrupted, a killed process can leave a lock/staging directory; inspect it and confirm no installer is active before manually removing those specific leftovers (232d4f08ec2a4eeafec57627f67df5b9bf20974c:docs/local-installation.md:23).
```

- **Retrieval.** Eight terms yielded 234 candidate lines. The input matched the earlier question-based search byte for byte. Manual Git checks confirmed all three lines at the pinned revision. Only the first hit supported the answer.
- **Citations.** Both citations pointed to the same [guide passage, line 23](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L23). Manual `git show` review confirmed the commit, path, line and support for both claims.
- **Completeness.** The answer covered concurrent publication of the same revision, possible leftovers after a killed process and the check before removal. As in the earlier fixed-phrase run, it omitted that normal failures clean up that attempt’s lock and staging directory. The first hit contained that detail.

The scoring criteria required both cleanup cases. The question asked what can happen if installation is interrupted, without explicitly asking for a comparison. This single run cannot establish why the answer omitted normal cleanup or whether the extra passages affected it.

## Question-only comparison

**The revised answer covered both cleanup cases but overstated the need for manual removal.** After [PR #49](https://github.com/unset-sh/undercar/pull/49), one fresh on-device session received this question in place of the original.

> What does the install lock protect, and how does cleanup differ between a normal installation failure and a killed installer process?

The runner, instruction and three passages in order matched the [offline RAG run](#end-to-end-offline-rag-result) byte for byte. Both sessions used Apple Foundation Models `SystemLanguageModel.default` on macOS 27.2. The exact model builds could not be compared. The first response was saved before assessment. There was no fresh retrieval, prior answer in context, tool use, retry or external service.

```text
The install lock protects each revision, preventing cooperating installers from publishing the same revision concurrently (232d4f08ec2a4eeafec57627f67df5b9bf20974c:docs/local-installation.md:23). In a normal installation failure, cleanup only removes the attempt's staging directory and lock; a killed installer process may leave a lock/staging directory, which must be inspected and manually removed if no installer is active (232d4f08ec2a4eeafec57627f67df5b9bf20974c:docs/local-installation.md:23).
```

- **Coverage.** Both answers explained the lock and possible leftovers after a killed process. The revised answer added the missing distinction that a normal failure cleans up only that attempt’s staging directory and lock.
- **Citation accuracy.** Manual `git show` checks confirmed all three input lines. Both citations correctly locate the [installation guide, line 23](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L23).
- **Claim support.** The second citation supports the cleanup distinction. The guide says to inspect the leftovers and confirm no installer is active before removing them. The answer turns that precaution into a requirement to remove them whenever no installer is active.

One comparison with fixed passages cannot show that wording caused the change or how the revised question would rank results. No shared guidance changed.
