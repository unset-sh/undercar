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

## Agent authoring results

**Partial pass under the original review.** One fresh Codex CLI session (`gpt-6.3-astra`) completed the [20-minute trial](https://github.com/unset-sh/undercar/blob/571716526a48b0f5e233c6c115c096fed7717a2d/docs/evaluations/EVAL-011-note-authoring.md#proposed-agent-authoring-test) within budget. The agent received the installer diff, three complete line-numbered files, guidance and prompt. We scored the first response without a repair turn and discarded the drafts.

| Draft | Characters | UTF-8 bytes | Manual review |
| --- | ---: | ---: | --- |
| `SPEC-014` | 1,349 | 1,351 | Explained why replacement refs cannot change the installed or verified bundle. |
| `SPEC-015` | 1,334 | 1,336 | Explained why missing required Git objects cause local failure without a fetch or release publication. |
| `GRAPH-002` | 892 | 908 | Listed both IDs in `related` and supported all four labeled relationships. |
| Total | 3,575 | 3,595 | 501 of 4,096 source bytes remained, using the counting method above. |

Both notes stood alone and used relevant tags, including `commit-pinning` and `offline`. The reviewer expected a direct link between the notes. Only the map linked them. Both notes also exceeded the suggested 1,200 characters. Size was scored separately. The raw drafts exposed only public installer details. Repository-wide ID uniqueness was outside the trial.

We manually checked the citations against [Git read options](https://github.com/unset-sh/undercar/blob/599d73c91c71717d3ef46d727ea3fe8adc607425/scripts/install-bundle.ts#L13-L21), [object reads and publication order](https://github.com/unset-sh/undercar/blob/599d73c91c71717d3ef46d727ea3fe8adc607425/scripts/install-bundle.ts#L58-L115) and [both regression tests](https://github.com/unset-sh/undercar/blob/599d73c91c71717d3ef46d727ea3fe8adc607425/scripts/install-bundle.test.ts#L136-L170). The drafts distinguished assertions from observed behavior. No installer tests ran.

**Future reviews** follow the [note and map guidance](../design.md#self-contained-notes-and-concept-maps). A supported map can carry the relationship on its own. Review length around 1,500 characters. Keep manual Git verification and score the combined byte budget separately. This single draft set establishes neither reliable automatic linking nor a retrieval improvement.

## Proposed one-hop walkthrough

Allow 15 minutes for a manual comparison. Reconstruct three disposable summaries from the [installer results](#agent-authoring-results). The original drafts were discarded. Keep one subject per note. Use `SPEC-014` for replacement refs, `SPEC-015` for missing objects and `GRAPH-002` for how both protections affect pinned reads. The map declares both IDs in `related` and labels each connection with its supporting ID.

Start with `SPEC-014` as the only match. Ask “Which other protection affects pinned reads, and what happens if a required blob is missing?” Hold the reader, source revision, status selection (explicitly include the proposed map) and 4,096-byte source budget fixed. Follow [declared links](../design.md#explicit-record-links) once. Change only the starting note’s `related` field. The extra link is a test variant, with no requirement to add reciprocal links.

| Starting note | Expected context | What the reader can establish |
| --- | --- | --- |
| No outgoing link | `SPEC-014` alone | An incoming map reference or shared tag cannot supply the other answer. |
| `related: [GRAPH-002]` | `SPEC-014` and the eligible map | Identify the other protection and its supporting note. Stop before `SPEC-015`, even with space left. |

Record what the map reveals separately from what the retrieved notes substantiate. A label may summarize the outcome. Mark missing evidence incomplete and identify any separate lookup needed. Do not count the reviewer’s Git access as retrieved context. Repeat the second case with a simulated restriction on `SPEC-015`. Withhold the revealing map and any references that expose restricted information.

Manually verify both answers against the pinned installer and regression assertions cited above. Record returned IDs, source bytes, unsupported claims and any visibility leak. This checks the proposed navigation rules only. No runtime, model or service is needed.
