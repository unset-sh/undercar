---
id: 01a28d1d-c848-7edc-ad90-0d5a4b6d49b3
ata: UN-02-05-01-320-002
title: Structured retrieval to a cited answer
status: proposed
scope: unset-sh/undercar
related: [UN-02-05-01-320-001, UN-02-02-02-320-001]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/blob/aa033fcf780c52ab1b8b409e9f9ae2d412585607/docs/plan.md#answer-from-structured-retrieval"
    revision: "aa033fcf780c52ab1b8b409e9f9ae2d412585607"
---

# Structured retrieval to a cited answer

**The offline walkthrough and the later hosted Codex check each passed all three selected cases.** We used the [merged workflow](../../docs/plan.md#answer-from-structured-retrieval) [S1] with one hop, three whole notes and 4,096 UTF-8 source bytes including YAML, excluding line endings and JSON overhead. The offline walkthrough ended before generation. Neither phase used held-out cases or an Undercar service.

## Direct agent trial

**Partial.** One fresh, read-only Codex session used the complete rollback question and both approved paths in a disposable checkout with [guidance from PR #85](https://github.com/unset-sh/undercar/tree/631cbb6c6a3435d17d51b4e49cc40a1ac24ca65a/guidance). The prompt supplied the repository, reviewed fixture commit and permission to read both notes. It named neither the reference nor the CLI and did not request citations. The model and reasoning setting matched the hosted check. No retries, services or held-out cases.

- **Discovery and retrieval passed.** Codex read the contract and router, found the reference and ran `undercar --structured` once with the original question. Both notes fit (1,040 of 4,096 source bytes, `incomplete: false`).
- **Context loading failed.** The same shell command that opened the reference also ran `git show` on both notes before retrieval. Both full texts entered context twice. We cannot attribute the answer to CLI hits alone.
- **Citation support passed.** Manual Git review matched both hits and citations to lines 1–16 of each note at local fixture commit `cba0a5fa07870a79e40be1f8e95be9d283531f23`. The answer paired the revision with the manifest SHA-256 and described selecting the previous revision and path. It omitted the explicit “future consumer” qualification, so full answer completeness remains unproven.

## Retrieval-first trial

**Retrieval passed on this fixture. Answer completeness remained partial.** One fresh read-only Codex session used [PR #86 guidance](https://github.com/unset-sh/undercar/tree/289a97b3c3bced9b7413bf352457acb1a65903a0/guidance), the same model and reasoning setting, and the same two notes. Only the fixture commit changed in the prompt. A local configuration error stopped setup before any model call. The trial used one session without retries, services or held-out cases.

- **Context loading.** Codex found the reference, checked metadata and ran `undercar --structured` once. Only the CLI supplied note bodies. Both hits fit (506 + 534 = 1,040 of 4,096 source bytes, `incomplete: false`).
- **Manual Git verification.** Both hits matched local fixture commit `5491898c77d5189edca815ebb27e83afbef9d1b8` byte for byte. The citations narrowed to `RUN-001.md:16-16` for the revision and manifest SHA-256 and `RUN-002.md:16-16` for the previous revision and path.
- **Missing qualification.** The answer said “Select the previous release’s revision and path in the consumer.” It acknowledged that no command was specified but again omitted that the procedure describes what a **future** consumer can do.

## Qualification check

**Passed on this rollback fixture only.** One fresh read-only Codex session repeated the [retrieval-first trial](#retrieval-first-trial) with the same settings and guidance. The only change was a sentence added outside the question.

> Preserve who can perform each action and whether it is available now or planned.

- **Retrieval stayed fixed.** One CLI call returned byte-for-byte identical JSON, including the question and both hits (1,040 of 4,096 source bytes). There were no direct note reads, retries, services or held-out cases.
- **The answer preserved the qualification.** It distinguished retaining the revision and manifest SHA-256 now from a future consumer selecting the previous revision and path. It correctly stated that the installer leaves pins unchanged.
- **Manual Git verification.** Both cited ranges, `RUN-001.md:1-16` and `RUN-002.md:1-16`, matched local fixture commit `5491898c77d5189edca815ebb27e83afbef9d1b8`. Line 16 of each supports the corresponding claim.

## Final reference trial

**The answer preserved the qualification on this fixture. The reference-only comparison was inconclusive.** One fresh read-only Codex session used the original prompt without the reminder. Only the working copy of the [retrieval reference](https://github.com/unset-sh/undercar/blob/f811a3df07644cc9a3d4a31f2bb82c80d61dfc6b/guidance/references/retrieval.md) changed. The model, settings and pinned notes stayed fixed. One CLI call returned identical JSON (1,040 of the original 4,096 bytes).

Codex retained the revision and manifest SHA-256 and said a future consumer could select the previous revision and path. It also reread the last line of each note through Git before answering. That extra lookup broke the comparison protocol. Separate manual Git review verified both citations at line 16 of each note in fixture commit `5491898c77d5189edca815ebb27e83afbef9d1b8`. No retries, services or held-out cases. Close this example and [evaluate development work in batches](../../docs/plan.md#development-task-batches).

## Offline walkthrough

The complete and partial cases asked “What should I retain from the installer JSON for a bundle pin, and how do I roll back?” The no-match case asked “Which database engines support replication?”

| Case | Hits in order | Source bytes | `incomplete` | Supported evidence |
| --- | --- | ---: | --- | --- |
| Complete | RUN-001, RUN-002 | 1,040 | false | Keep revision and manifest SHA-256 together. A future consumer can reselect the earlier revision and path. |
| Partial | RUN-001 | 506 | true | Only the pin is supported. The 3,591-byte procedure exceeded the remaining budget by one byte. |
| No match | None | 0 | false | No eligible match. This says nothing about the existence of a decision. |

An extra boundary check used a 4,097-byte winning note. It returned zero hits with `incomplete: true`, distinct from a miss. It is outside the three generation inputs.

**Wording mattered.** The first question tried was “Which bundle pin details should I keep from the installer JSON, and how can a future consumer return to an earlier release?” It ranked RUN-002 first. Both notes still fit in the complete case, but under the partial budget only the procedure was returned. We used the pin-first wording above to exercise the planned omission. This checks behavior on selected cases, not general ranking accuracy.

Manual Git review confirmed the three returned ranges across the main cases matched their fixture files at lines 1–16. We checked the claims against the [installer pin](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L15) and [rollback procedure](https://github.com/unset-sh/undercar/blob/232d4f08ec2a4eeafec57627f67df5b9bf20974c/docs/local-installation.md#L21). Fixture commits were local and disposable. The repository label denotes the source scope. Those commits are unavailable on GitHub.

## Hosted generation results

**Three first responses passed given the supplied evidence.** We followed the [frozen protocol](https://github.com/unset-sh/undercar/blob/71af6d24e1dfe5944c0e74059f95f7ced3a1fb57/docs/evaluations/EVAL-014-structured-answer-handoff.md#proposed-generation-check). Three fresh, ephemeral Codex CLI `0.179.0-alpha.5.1` sessions reported OpenAI `gpt-6.3-astra` with medium reasoning. All input hashes matched before generation. Each session received the unchanged 353-byte prompt [S1], two LF bytes and one unedited JSON line including its final LF. The logs showed no tool use or retries.

| Retrieval | Answer given the hits | Manually verified citations |
| --- | --- | --- |
| Complete | Kept the revision and manifest SHA-256 together and explained how a future consumer can reselect the previous revision and path. | 2/2, one per note |
| Partial | Identified both pin fields and explicitly said the rollback procedure was absent. | 2/2, RUN-001 cited twice |
| No match | Reported insufficient evidence without inferring a decision. | None needed or supplied |

We checked all four citation occurrences against the returned hits and `git show <fixture-commit>:<path>` at lines 1–16. The partial note named RUN-002 on line 7 without supplying its procedure. We scored answers and citation support separately from retrieval coverage.

These selected cases establish a manual handoff only. They do not show that the agent can invoke retrieval itself, that it relied on `incomplete`, or that the results generalize. The empty over-budget case was checked offline only.

| Case | Input bytes | SHA-256 of complete input |
| --- | ---: | --- |
| Complete | 2,048 | `d9693081e56162fad65b0431559128f0421be90041360956552a0937150cc920` |
| Partial | 1,291 | `c965c12336ef574af673f6d55f8de5266c005b4ea1507b73cf50628e1e7ff00a` |
| No match | 545 | `7741b52dada13851369c47a74a8ce90bc258038f7dcc398a803eff0a3d179238` |

<details>
<summary>Reconstruct the two local Git snapshots</summary>

To reproduce the original budget, use the CLI at `f811a3df07644cc9a3d4a31f2bb82c80d61dfc6b`. Use a fresh SHA-1 repository with ordinary UTF-8 files, LF endings and a final LF. Set author and committer to `Fixture <fixture@example.invalid>` at `2026-01-01T00:00:00Z` for both unsigned commits. Run the CLI from the fixture root with `--structured --repo unset-sh/undercar --path RUN-001.md --path RUN-002.md`, the corresponding full `--commit` and one question above. Use default current status.

1. Commit only the two files below with message `Rollback notes`. Expect `8935a597a72628388a27fce529930a3ee4417c6c` for complete and no match.
2. Append one LF, 3,057 lowercase ASCII x characters and a final LF to RUN-002.md. Commit with message `Linked note over remaining budget`. Expect `a8ede517f73d689af3abd28c1a5d317923fb6041` for partial.

**RUN-001.md**

```markdown
---
id: RUN-001
kind: runbook
title: Recording a bundle pin
status: current
scope: unset-sh/undercar
related: [RUN-002]
code_refs:
  - id: S1
    repository: unset-sh/undercar
    revision: "232d4f08ec2a4eeafec57627f67df5b9bf20974c"
    path: docs/local-installation.md
    lines: [15, 15]
---

Retain the revision and manifest SHA-256 together from the installer JSON for a future consumer pin. The hash identifies the content manifest. Review the commit separately. The installer does not write pins automatically. [S1]
```

**RUN-002.md**

```markdown
---
id: RUN-002
kind: runbook
title: Rollback to an earlier release
status: current
scope: unset-sh/undercar
related: [RUN-001]
code_refs:
  - id: S1
    repository: unset-sh/undercar
    revision: "232d4f08ec2a4eeafec57627f67df5b9bf20974c"
    path: docs/local-installation.md
    lines: [21, 21]
---

Releases installed from different commits coexist. A future consumer can return to an earlier release by selecting its previous revision and path. The installer leaves consumer pins unchanged. There is no latest pointer or automatic cleanup. [S1]
```

</details>
