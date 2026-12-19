---
id: EVAL-011
kind: evaluation
title: Authoring self-contained notes and concept maps
status: proposed
scope: unset-sh/undercar
related: [EVAL-010]
---

# Authoring self-contained notes and concept maps

## Manual walkthrough results

**The revocation example passed manual review.** We followed the [original walkthrough](https://github.com/unset-sh/undercar/blob/c75aa17b1e1788d0895797652b45214f8c946553/docs/evaluations/EVAL-011-note-authoring.md#walkthrough) with three disposable files. Each note stood alone, identified its scope and proposed status, and cited the [pinned plan](https://github.com/unset-sh/undercar/blob/d075fc6e63a0d99afebc2ba3f19aca2a681577d1/docs/plan.md#L270-L271). This verified the proposed wording only.

| File | Characters | UTF-8 bytes | Manually verified content |
| --- | ---: | ---: | --- |
| `SPEC-012.md` | 685 | 687 | Detection immediately blocks reads of every revision and dependent cache, even during ordinary retention. |
| `SPEC-013.md` | 841 | 843 | The active purge is due within 24 hours of detection. The note covered affected copies, remaining authorized cache owners, revalidation and separate backup retention. |
| `GRAPH-001.md` | 652 | 654 | Three labeled arrows distinguished immediate denial, active cleanup and the backup exception. |
| Total | 2,178 | 2,184 | 1,912 source bytes remained. |

Counts include spaces, YAML and citations and exclude line endings. The reviewer simulated linking by hand. A shared `revocation` tag and an ambiguous title alone added nothing. After source review, cleanup linked once to access. Repeating the edit added no duplicate or reciprocal link. Both IDs appeared once in the map header.

**Visibility caveat.** Marking cleanup superseded left the map unchanged, so its cleanup claims could no longer be treated as current. In a separate restricted-target scenario, the header and two arrows still exposed the target. The reviewer withheld the map. If the underlying facts are restricted too, check the other note’s shared source link. No files were published. This exercise did not test automatic linking, access enforcement or retrieval gains.

## Proposed agent authoring test

After separate approval, allow **20 minutes for one fresh agent session** on the [installer change](https://github.com/unset-sh/undercar/commit/599d73c91c71717d3ef46d727ea3fe8adc607425). Use an isolated read-only source packet. Supply the commit ID, repository and paths, the diff against its parent and the three complete files at that revision (`scripts/install-bundle.ts`, `scripts/install-bundle.test.ts` and `docs/local-installation.md`). Include only the [note and link guidance](https://github.com/unset-sh/undercar/blob/c75aa17b1e1788d0895797652b45214f8c946553/docs/design.md#L561-L609) and the prompt below. Exclude this evaluation, earlier reports, answer keys and chat history. No external search, code execution, services, repository edits or held-out cases.

### Author prompt

> Explain this change to a maintainer in two self-contained Markdown notes and one `GRAPH-*` concept map. Return three disposable drafts. Choose the questions, stable IDs, titles and useful tags yourself. Give each note its own scope, status and exact Git citations. Show how the concepts connect using labeled arrows backed by the notes. Add only supported links and avoid reciprocal edits. Distinguish what the code does from what tests assert and what you personally verified. Check the raw files for audience safety.
>
> Aim for 600–1,200 characters per note, shorter where sufficient. Keep all three files within 4,096 UTF-8 source bytes, including headers and citations but excluding line endings. Preserve exceptions even if you exceed the target.

### Reviewer only

Freeze the first response before scoring. Record the client, model, input revision and any incomplete output. No repair turn. Manually check each citation with `git show 599d73c91c71717d3ef46d727ea3fe8adc607425:<path>` and inclusive line numbers.

- Check the [Git read helper](https://github.com/unset-sh/undercar/blob/599d73c91c71717d3ef46d727ea3fe8adc607425/scripts/install-bundle.ts#L13-L20) and [installer guidance](https://github.com/unset-sh/undercar/blob/599d73c91c71717d3ef46d727ea3fe8adc607425/docs/local-installation.md#L11). Verify both protections independently. Replacement refs cannot substitute other contents for the pin. Missing required objects cause local failure without fetching or publishing a release.
- Check the [regression tests](https://github.com/unset-sh/undercar/blob/599d73c91c71717d3ef46d727ea3fe8adc607425/scripts/install-bundle.test.ts#L136-L170) for repeat verification, fresh installs and a partial clone. Reading assertions cannot establish a passing run.
- Read each note alone, then follow the map one hop. Require useful tags, an evidence-backed association between notes, both IDs in the map’s `related` list and support for each labeled arrow. Reject invented, ambiguous, duplicate or self-links and disclosures in raw Markdown. Accept equivalent wording and IDs.

Record factual gaps, link errors and visibility concerns separately from size. A content pass requires complete standalone explanations, accurate citations and safe, supported relationships. Report the combined budget independently. Discard the drafts after review. One prompted example cannot establish reliable autonomous linking or justify changing [greedy BM25](EVAL-010-retrieval-comparison.md#automatic-extraction-results).
