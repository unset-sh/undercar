---
id: EVAL-008
kind: evaluation
title: Native Git retrieval for an install lock question
status: proposed
scope: unset-sh/undercar
related: [EVAL-007]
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

**Partial answer, valid citation.** After [PR #46](https://github.com/unset-sh/undercar/pull/46), one fresh Apple Foundation Models session on macOS 27.2 used `SystemLanguageModel.default`. The exact model build was not recorded. The session received the [original EVAL-007 instruction](EVAL-007-offline-rollback.md#offline-generation-result) and the [retrieval input](#retrieval-input) above, including both matches byte for byte. It received no assessment, history or tools. The first response was saved before review. No retries or external services were used.

```text
The install lock protects each revision from being published concurrently by cooperating installers. If installation is interrupted, a killed process can leave a lock/staging directory; inspect it and confirm no installer is active before manually removing those specific leftovers (232d4f08ec2a4eeafec57627f67df5b9bf20974c:docs/local-installation.md:23).
```

Manual `git show` verification confirmed the cited commit, guide path and line 23. The response correctly described the same-revision lock, possible leftovers after a killed process and the check before manual removal. It cited the supporting guide and omitted the test title from its citation.

The answer omitted that normal failures clean up the attempt’s staging directory and lock. The guide included this distinction, so the retrieved evidence was sufficient even though the answer was incomplete. Automatic query selection and end-to-end RAG remain untested.
