---
id: 01a28cb6-bd60-7154-824c-3af6f6879b6f
ata: UN-01-02-01-320-001
title: Authoring self-contained notes and concept maps
status: proposed
scope: unset-sh/undercar
related: [UN-02-00-00-320-004]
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

**Future reviews** follow the [note and map guidance](../../docs/design.md#self-contained-notes-and-concept-maps). A supported map can carry the relationship on its own. Review length around 1,500 characters. Keep manual Git verification and score the combined byte budget separately. This single draft set establishes neither reliable automatic linking nor a retrieval improvement.

## Manual one-hop results

**Navigation worked in this example. The supporting evidence remained incomplete.** The [manual walkthrough](https://github.com/unset-sh/undercar/blob/86a6550b56c92970224a3b41c9635287a172dd31/docs/evaluations/EVAL-011-note-authoring.md#proposed-one-hop-walkthrough) used three disposable summaries reconstructed from the installer trial. Starting only from `SPEC-014`, we asked “Which other protection affects pinned reads, and what happens if a required blob is missing?” The proposed map was eligible for this comparison.

| Scenario | Reader-visible context | Source bytes | Result |
| --- | --- | ---: | --- |
| Incoming map reference only | `SPEC-014` | 684 | No outgoing link identified the other protection. |
| Explicit link to map | `SPEC-014` + `GRAPH-002` | 1,069 | The map named disabled lazy fetching and failure before publication. Its supporting note was a second hop away. |
| Same link, simulated restriction on `SPEC-015` | Sanitized `SPEC-014` | 684 | We withheld the revealing map and removed its reference. No restricted note ID or map label remained in the returned text. |

The linked note used 704 bytes and the map 365. Adding the 831-byte supporting note would have used **1,900 of 4,096 bytes**. We calculated that total from the reconstructed files. The supporting note was never returned in the one-hop comparison.

Manual review of the [pinned installer and regression assertions](#agent-authoring-results) confirmed that a missing required blob causes local failure without fetching or publishing a release. We excluded the reviewer's Git access when scoring the reader's evidence. The restriction applied to the note, while the shared Git source remained public. This exercise tested neither automated enforcement nor runtime retrieval.

## Manual selective expansion results

**One extra note supplied the missing evidence for this installer question.** The [manual comparison](https://github.com/unset-sh/undercar/blob/0dd8f6e41fd1ba7d400276144c0224b553fe7f91/docs/evaluations/EVAL-011-note-authoring.md#proposed-selective-evidence-expansion) used one frozen set of three disposable summaries. Both variants started with the same linked note, reader, question, revision and status selection as the [one-hop walkthrough](#manual-one-hop-results). Each response shared one 4,096-byte budget across all lookups, counting UTF-8 source text, YAML and citations without line endings.

| Access | Variant | Reader-visible context | Source bytes | Evidence |
| --- | --- | --- | ---: | --- |
| Allowed | One hop | `SPEC-014`, `GRAPH-002` | 1,069 | Map summary only for the missing blob |
| Allowed | Selective | `SPEC-014`, `GRAPH-002`, `SPEC-015` | 1,900 | Complete for this question |
| Restricted | One hop | Sanitized `SPEC-014` | 684 | Incomplete |
| Restricted | Selective | Sanitized `SPEC-014` | 684 | Incomplete |

The expanded context included the full 831-byte supporting note and left 2,196 bytes. Its citations supported disabled lazy fetching and local failure before destination creation or release publication. We manually checked the [pinned installer and regression assertions](#agent-authoring-results) without counting reviewer access as reader evidence. No tests ran.

With `SPEC-015` restricted, we withheld the map and removed its reference from the starting note. Both outputs were byte-for-byte identical and exposed no restricted ID, label or existence hint. The Git source remained public. Manual filtering on one example cannot establish automated access enforcement or general retrieval gains.

**Candidate only.** Keep [one hop](../../docs/design.md#explicit-record-links) by default. For a specific evidence gap, consider at most one complete supporting note named on the relevant map connection and declared in the map’s `related` list. Recheck reader access, scope, status and freshness for all notes, the map and sources before disclosure. If the target is ambiguous, unavailable or exceeds the remaining budget, leave the answer incomplete. Stop without further traversal. Keep manual Git verification.
