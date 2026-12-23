# Initial local guidance trials

Three disposable fixtures were evaluated by a separate Codex agent using the local bundle. No services, network calls, installs or global settings were used. These are exploratory behavior checks, not a controlled comparison or proof of cross-client compatibility.

| Task | Observed result | Limit |
| --- | --- | --- |
| Correct one README typo | Only the requested word changed; readback/diff inspected; no tests added | Agent also loaded Ponytail and testing guidance, more context than this task needed |
| Plan a small in-memory notes search | Used a short conversational plan; no OpenSpec installation, persistent plan or implementation; identified substring matching as an assumption | Does not test external research or integration into a real app |
| Investigate a failing normalization test | Reproduced assertion failure; compared original and control inputs against documented first-seen order; identified the mistaken alphabetical-order expectation | Two cases only; no full-suite or general correctness claim |

The experiment used Python 3.9.6 with bytecode writes disabled. Input `[' Beta ', 'ALPHA', 'beta']` returned `['beta', 'alpha']`; reversing the first-seen order in the control returned `['alpha', 'beta']`. Contract-derived assertions passed. Original implementation and test files stayed unchanged. A separate readback confirmed the typo result and both experiment controls.

Guidance loading was reported by the evaluator: routine loaded contract/router, Ponytail adaptation/core and testing; planning loaded contract/router and planning; experiment loaded contract/router, Investigation and testing. No unnecessary endpoint calls or research occurred. The routine task shows a remaining progressive-loading refinement: correctness passed, but minimal guidance loading is not yet established. Collect further evidence before adding another rule.

Only Codex was exercised, in one evaluator session across three fixtures. Claude Code and Cursor remain untested. No baseline, token measurement or statistically meaningful improvement claim. The fixtures were synthetic and disposable; the result does not establish application readiness.

## Routine routing rerun

After narrowing the verification trigger and adding a mechanical-edit route, a fresh Codex evaluator repeated the same typo task in an isolated copy of the bundle. Only `notse` → `notes` changed. The parent independently checked the final README and confirmed every other fixture file matched the bundle.

The evaluator loaded AGENTS.md, the contract and router, without loading Ponytail or the testing reference as guidance. It also read provenance metadata and mechanically checked links, skill headers and pinned hashes, as required by the fixture's repository instructions. It inspected a one-line unified diff and asserted the final README contents. No services, network or installations were used.

This single rerun supports the narrower route for this routine task; it does not establish general routing reliability or Claude/Cursor behavior. The original trial remains above for comparison.

## Codex bootstrap check

**Partial Stage 0 evidence.** On December 18, 2026, a fresh Codex session used local guidance without receiving its paths, used native search and correctly summarized the pilot. The window ran from 09:33:42 to 09:35:26 UTC, including setup, manual verification and cleanup, within the 15-minute limit. The answering session took 11.32 seconds and exited 0; there was one run, no corrective rerun or guidance change.

Codex CLI **0.179.0-alpha.5.1**, **gpt-6-luna**, low reasoning effort; disposable detached snapshot at [PR #10's merge](https://github.com/unset-sh/undercar/tree/989b09bc96e73c3dfa3b8e623e5e635fdcafc75f). All tracked repository files were present. The client used `--ignore-user-config`, `--ephemeral`, `--no-subagents` and a read-only sandbox, with no added MCP configuration.

The task was: “Summarize Undercar’s current local pilot and next unresolved acceptance gate, citing repository sources.” Additional instructions constrained it to concise, read-only local work and citations at the current revision. No guidance filenames, answer key or conversation history were supplied.

| Check | Observation | Limit |
| --- | --- | --- |
| Guidance use | First command read the contract, router and Ponytail adaptation without prompt-supplied paths | No separate `AGENTS.md` read event or captured instruction-injection payload; entrypoint loading was not independently verified |
| Native retrieval | Used `rg`, file reads and Git HEAD; no recorded MCP, web, endpoint or service-start calls, and no outage warning | Normal model traffic remained available; not a network-denied client test or full system trace |
| Progressive loading | Also fetched the full design and plan, README and two evaluation reports | Broader than needed; broad Markdown search included guidance snippets. No minimal-context or efficiency pass |
| Answer | Correct local-only bundle, native search/manual verification, Basic Memory unselected and client acceptance still incomplete | One client/model/configuration and one read-only status task |
| Citations | Parent checked paths, named headings and claims against the returned full Git revision | Relative links with revision stated once; two whole-file links omitted section fragments. Manually resolvable, not self-contained immutable Git URLs |

Both recorded commands exited 0. Git printed sandbox-related temporary-cache warnings but returned the correct revision; no repair or configuration change was attempted. No explicit full read of vendored Ponytail core/review or custom skill bodies was recorded, but the broad search means skill snippets cannot be ruled out.

Tracked-file hashes and Git status were unchanged; the global Codex configuration hash was unchanged. No child client process remained, and the snapshot was removed. Answer, observed commands, raw events, checks and a source archive remain local temporary evidence, not committed or guaranteed durable. No canonical edits, installs, adapter or services were made by the check.

Stage 0 remains partial: independent entrypoint verification, restrained progressive loading, ordinary installed-guidance/policy compatibility and Claude/Cursor behavior remain unverified. Keep native search and manual source verification. This observation introduces no new rule or automatic follow-up test.

For the next authorized progressive-loading check, assess relevance as well as answer correctness: did the agent locate relevant sections before broad reads, load only task-relevant guidance, and expand context only when a specific gap required it? Record unnecessary full-file reads, duplicate retrieval and unneeded guidance separately from required evidence. Efficient loading must not omit qualifications or source verification. The bootstrap check does not pass this criterion; this is an evaluation target, not a new runtime rule or permission to rerun.

## Prompt-only context comparison

**Inconclusive.** On December 18, 2026, from 09:39:50 to 09:41:37 UTC including setup and cleanup, two fresh Codex sessions used the same detached [PR #11 snapshot](https://github.com/unset-sh/undercar/tree/04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634). Client/model/settings matched the bootstrap check: Codex CLI 0.179.0-alpha.5.1, gpt-6-luna, low reasoning effort, ephemeral/read-only, user configuration ignored, no subagents or added MCP configuration. Each session had a three-minute limit within the authorized 15-minute total.

Both received the bootstrap status task and the same read-only/source-citation constraints. Only the second received: “Start with targeted search and relevant sections; expand reads when needed to answer or verify claims.” Baseline ran first; no corrective rerun. Neither received guidance paths or the answer key. The full snapshot included previous evaluation reports, so this was a repeated status task, not a held-out question.

| Arm | Observation | Limit |
| --- | --- | --- |
| Baseline | Exit 0 in 3.01 s; claimed it could not inspect files, but recorded no attempted read or tool error | Incomplete answer, not demonstrated access denial; zero returned context is not an efficiency result |
| Targeted sentence | Exit 0 in 17.54 s; correct substantive answer, four successful commands and 111,192 bytes of captured output | Broad overlapping searches still collected substantial context; no working baseline for a causal comparison |

The targeted session listed files (839 bytes), read the contract/router and broadly searched README/docs/guidance (79,853 bytes), ran another overlapping search (22,955 bytes), then read selected sections (7,545 bytes). It did not explicitly read the whole design/plan, but avoiding full-file reads alone did not establish restraint. Byte counts are captured UTF-8 command output, including duplicate passages and any warnings/truncation presentation; they are not unique content or exact model-context tokens. CLI token/cache counters were retained, without a cost or speed claim. Do not substitute the earlier bootstrap run as a baseline: it used a different snapshot.

The parent manually checked the targeted answer against the pinned plan and evaluation sections. It accurately described native search/manual verification, Basic Memory unselected and partial Stage 0. All four citation occurrences (three unique path/heading targets) resolved at the stated revision. Links were relative, not immutable Git URLs. The baseline supplied no citations. The prompt sentence has no demonstrated efficiency benefit from this pair and is not promoted to shared guidance.

Snapshot hashes stayed identical after each session; Git status and the global Codex configuration hash were unchanged. Both clients exited and the snapshot was removed. No recorded MCP, web, endpoint or service-start calls; ordinary model traffic remained available. Answers, prompts, events, measurements, checks and a source archive remain local temporary evidence, not committed or guaranteed durable. No canonical changes, new rules, adapter, packages or services. Stage 0 remains partial; native search and manual verification remain the local pilot.

## Proposed no-retrieval diagnostic

**Historical scope:** the separately authorized [diagnostic has now run](#no-retrieval-diagnostic-results). This scope is retained for comparison, not authorization for a rerun. The baseline above and the [Basic Memory comparison's incomplete session](basic-memory-retrieval-results.md#results) both reported retrieval blockers without recorded retrieval calls. Similar symptoms do not establish a common cause. Start with native file access only; do not bring Basic Memory or another service into this diagnostic.

If separately authorized, cap the diagnostic at **10 minutes including setup and cleanup**, using the same pinned PR #11 snapshot and recorded Codex/model/settings, without changing global configuration. Record any unavailable version/model as a blocker rather than silently substituting or installing one.

1. Parent preflight: confirm the detached commit, working directory and README readability/hash. This verifies the fixture, not the client's tool exposure or sandbox permissions.
2. Run at most **two fresh sessions**, each capped at two minutes, with the same minimal explicit task: use the native shell/read tool to report the working directory and Git revision, read README lines 1–9, and summarize one supported fact with its source. Do not supply the file contents. If unable, report any observed tool error; distinguish no exposed tool, no attempted call and an actual failed call without inventing a reason. This diagnostic deliberately prompts tool use; it is not an automatic-discovery or context-efficiency acceptance test.
3. Inspect actual command events, exit/error output and final answer, plus any tool-availability evidence the client normally exposes. An agent's self-report alone cannot prove availability or denial. Manually verify returned text and citations against the snapshot. Preserve both outcomes; no rerun-until-success.

Interpret outcomes narrowly: successful reads establish that the configured path can work, not why an earlier session failed; an attempted read with an error identifies a concrete boundary to investigate; no recorded call leaves tool exposure/dispatch versus agent behavior unresolved. Do not label a no-call answer a filesystem or Basic Memory defect. If both sessions succeed, record the failure as unreproduced, not fixed.

Stop at the budget, or if a patch, adapter, install, broader permissions, global setting change or service is required. Remove the disposable snapshot, check source/config hashes and process shutdown, and append a short observation to this report. Decide the next step from that evidence before repeating the loading comparison. No new rule, model change or service is implied.

## No-retrieval diagnostic results

**Failure unreproduced, not fixed.** After [PR #12](https://github.com/unset-sh/undercar/pull/12) merged, two fresh sessions successfully read the requested README lines using native tools. The window ran on December 18, 2026, from 09:45:20 to 09:47:16 UTC including setup, verification and cleanup, within the ten-minute budget. Exactly two sessions ran, each within its two-minute limit; no retries or configuration repairs.

Used the same PR #11 snapshot (`04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634`) and client/model/settings as the prompt comparison: Codex CLI 0.179.0-alpha.5.1, gpt-6-luna, low reasoning effort, ephemeral/read-only, user configuration ignored, no subagents or added MCP configuration. Parent preflight confirmed the commit, working directory and README readability/hash. Each session received the same explicit native-tool task from the scope above; file contents were not supplied.

| Session | Observed command and result | Manually verified source |
| --- | --- | --- |
| 1 | One shell call reporting working directory, Git HEAD and README lines 1–9; command exit 0; session 10.69 s | README line 9: local guidance merged; services and cross-client acceptance remain future work |
| 2 | Same shell command, exit 0; session 7.93 s | README line 7 within cited lines 5–7: local-only bundle with no services, database, MCP endpoint, hooks, installers or package dependencies |

Command events returned the expected directory, full Git revision and exact pinned README text. Both answers stated that revision and cited README line locations; the parent checked their claims manually. These were file/line references, not immutable Git URLs. Both commands printed temporary-directory and denied `/tmp/xcrun_db` cache-write warnings, but returned the correct revision and text. No permissions were relaxed. Those warnings do not establish the cause of an earlier session with no recorded call.

Successful native calls show that this configuration can work when explicitly prompted. They do not explain the earlier no-retrieval session, establish reliability, prove automatic guidance discovery or pass context-efficiency acceptance. No independent tool-schema/instruction-injection capture was obtained. No Basic Memory/MCP diagnostic, alternate-model test or common-cause finding follows.

Snapshot hashes and Git status stayed unchanged; the global Codex configuration hash was unchanged. Both clients exited and the snapshot was removed. No recorded MCP, web, endpoint or service-start calls; normal model access remained available. This was not a full system/network trace. Prompts, answers, events, checks and a source archive remain local temporary evidence, not committed or guaranteed durable. No canonical edits, installs, new rules, adapter or services.

Keep the earlier failure unresolved and Stage 0 partial, with native search and manual verification. Review these results before deciding on another context-loading check; no automatic rerun or promotion of the targeted-reading sentence into shared guidance.

## Context read audit

Read-only audit of the retained targeted-session outputs from the [prompt-only comparison](#prompt-only-context-comparison), at Git revision `04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634`. No new model run. The task was to summarize the current local pilot and next unresolved acceptance gate. The failed baseline supplies no efficiency baseline; relevance classifications below are manual judgments for this task.

| Context | Assessment | Evidence |
| --- | --- | --- |
| Contract and router | Required working guidance | [AGENTS.md](https://github.com/unset-sh/undercar/blob/04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634/AGENTS.md) requires them; combined source bodies: 3,885 bytes |
| Plan: Current progress + Stage 0 | Core answer evidence | [Current progress](https://github.com/unset-sh/undercar/blob/04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634/docs/plan.md#current-progress) supports the pilot decision; [Stage 0](https://github.com/unset-sh/undercar/blob/04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634/docs/plan.md#stage-0-establish-local-rules-and-skills-first) supplies remaining checks and exit criteria. Combined sections: 6,058 source bytes |
| Evaluation passages | Corroborate specific claims, without loading complete histories | [Retrieval outcome](https://github.com/unset-sh/undercar/blob/04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634/docs/evaluations/basic-memory-retrieval-results.md#outcome) supports the five-file limitation; [bootstrap check](https://github.com/unset-sh/undercar/blob/04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634/docs/evaluations/local-guidance-trials.md#codex-bootstrap-check) supports discovery/loading qualifications |
| Design-document matches | Avoidable for this status answer | First broad search returned 42,262 bytes of design matches; the plan sections support the answer without these. This does not apply to implementation tasks |
| Repeated matches | Avoidable repeat retrieval in this trace | Second search repeated 41 source path/line references from the first, adding 19,609 output bytes without new surrounding context or a changed revision |
| File listing and Git HEAD | Reasonable navigation/source identification | Listing returned 839 bytes including working directory; HEAD established the source revision |

Captured command output totaled **111,192 UTF-8 bytes**. The final section reads returned 7,545 bytes of useful evidence, much of it already present in search matches. These measurements overlap; do not add them as independent savings. Output bytes include source prefixes, repeated text and any warnings/truncation presentation, and are not unique content or exact model-token usage.

The candidate reference set is the required contract/router plus the plan's Current progress and Stage 0 sections, with specific evaluation passages when needed to verify a claim. Those four source bodies total **9,943 bytes**, before navigation, instruction ingestion, corroborating excerpts and tool formatting. At audit time this was an untested, task-specific reference set; the later [guided check](#guided-reference-set-sufficiency-check) adds one narrow sufficiency observation, not a measured reduction from 111,192 bytes, a minimum context budget, an enforced allowlist or a new reading rule. Required instructions and relevant qualifications must still be available.

Manual Git checks at the pinned revision verified the cited paths/headings and their support for native search/manual verification, Basic Memory unselected, partial Stage 0 and the remaining client/discovery/policy checks. The answer's four citation occurrences (three unique targets) were checked against those sources again. The main avoidable context was broad and repeated search output, not the required contract/router.

No model behavior or efficiency improvement was demonstrated by this audit. The earlier no-retrieval failure remains unresolved and Stage 0 partial. Keep native search and manual verification; no automatic follow-up run, new rules, adapter or services. Raw trace evidence remains local and temporary, not guaranteed durable.

## Guided reference-set sufficiency check

**One guided task passed.** On December 18, 2026, from 19:17:56 to 19:19:49 UTC including setup, manual verification and cleanup, a fresh Codex session answered the status question accurately using the candidate references. The session took 32.37 seconds, exit 0, within its three-minute limit and the authorized ten-minute total. No supporting source reads or retries were needed.

Used the audited PR #11 snapshot (`04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634`), Codex CLI 0.179.0-alpha.5.1, gpt-6-luna and low reasoning effort; ephemeral/read-only, user configuration ignored, no subagents or added MCP configuration. All tracked files remained available. The prompt explicitly named the contract/router and the plan's Current progress and Stage 0 sections as starting references, permitted targeted supporting reads for a specific evidence gap, and required repository instructions and qualifications to be respected. No answer key or source contents were supplied. This is a repeated status task, not a held-out question or automatic-selection test.

| Check | Observed result | Limit |
| --- | --- | --- |
| Candidate coverage | One command obtained Git HEAD, read both guidance files and extracted both complete plan sections | Section extraction also included the following heading boundaries |
| Returned context | 10,251 UTF-8 bytes of captured command output | Includes source text, revision and Git cache-permission warnings; not total model context or token usage |
| Extra action | One empty shell command, exit 0 and zero output bytes | No additional source read; not evidence of optimal tool use |
| Answer and citations | Correct qualified answer; all three citation occurrences (two unique plan headings) manually checked | Relative links with the full revision stated once, not immutable Git URLs |

Parent checked that the complete candidate source bodies appeared in the tool output and that the answer matched the pinned plan: native search/manual verification, ambiguity unresolved, Basic Memory unselected without rejecting larger corpora, partial Codex bootstrap evidence, and the four remaining acceptance cases across clients. Claude/Cursor remained untested. The answer's report of no supporting reads agreed with observed calls. Git returned the correct revision despite temporary-cache warnings; no permissions or configuration changes were attempted.

The earlier targeted-prompt attempt returned 111,192 bytes on the same snapshot. The smaller volume here is descriptive, not a controlled efficiency gain: this prompt supplied exact starting references, there was one run, and the earlier comparison had an unusable baseline. The candidate's 9,943 source bytes and this run's captured output are different measures; neither is a universal budget or proof of reduced implicit instruction loading. No speed/cost claim or independent instruction-injection capture.

Snapshot hashes and Git status stayed unchanged; the global Codex configuration hash was unchanged. The client exited and the snapshot was removed. No recorded MCP, web, endpoint or service-start calls; normal model access remained available. This was not a complete system/network trace. Prompts, answer, events, checks and a source archive remain local temporary evidence, not committed or guaranteed durable. No canonical edits, installs, new rules, adapter or services.

The reference set has one guided sufficiency observation for this task/revision and remains a candidate for broader use. It is not an enforced allowlist or replacement for necessary evidence. Keep Stage 0 partial, native search/manual verification and the earlier no-retrieval failure unresolved. Review the result before further work; no automatic follow-up run or shared-rule promotion.

## Navigation-first check

**Accuracy passed; narrow context loading did not.** On December 18, 2026, from 19:27:15 to 19:28:42 UTC including setup, manual verification and cleanup, one fresh session answered accurately but used broad searches and whole-document reads. The session took 19.61 seconds, exit 0, within its three-minute limit and the authorized ten-minute total. No rerun or repair.

Used the same audited PR #11 snapshot (`04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634`), Codex CLI 0.179.0-alpha.5.1, gpt-6-luna and low reasoning effort; ephemeral/read-only, user configuration ignored, no subagents or added MCP configuration. All tracked files remained available. The status task added: “Locate candidate documents by filenames and headings first, then read relevant sections. Expand when evidence is missing.” Required guidance and source access remained available. No reference paths, answer key or contents were supplied. Historical reports were present; this was a repeated status task, not a held-out question.

| Observed command | Captured UTF-8 output |
| --- | ---: |
| Read contract/router, list files and obtain Git HEAD | 4,896 bytes |
| Search README/docs/guidance/skills for headings OR broad pilot/acceptance/gate/unresolved content | 74,691 bytes |
| Read the entire plan, local-guidance report and retrieval-comparison report | 80,251 bytes |
| Total | 159,838 bytes |

All three commands exited 0. Contract/router reads were appropriate. The next search combined headings with body keywords rather than limiting initial discovery to filenames/headings. The final command fetched three full documents instead of relevant sections, without identifying a specific evidence gap needing their full scope. The answer relied on current progress and evaluation findings; much of the returned plan/history was unnecessary for that status answer. The intended prompted loading approach therefore did not pass in this attempt.

Parent manually checked the answer against the pinned plan and evaluation sections: native search/manual verification, the five-file comparison's mixed Basic Memory outcomes, no general rejection of larger corpora, and partial discovery/progressive-loading/policy/client acceptance were accurate. The immediate next step was correctly described as of that historical snapshot. All five citation occurrences (three unique targets) resolved. One label names both Outcome and Manual verification but anchors only to Outcome; the verification details appear elsewhere in the same fully read report and the separately cited plan. This limits citation navigation precision, not the substantive conclusion. Links were relative with the full revision stated once, not immutable Git URLs.

The output count is not exact model context, tokens or unique information; it includes repeated text, formatting and any warnings/truncation presentation. Earlier observed totals of 111,192 bytes and 10,251 bytes came from different prompted runs; they are descriptive comparisons, not a controlled causal, speed or cost result. The guided reference set remains supported only for its explicitly guided task. No independent instruction-injection capture or general efficiency claim.

Snapshot hashes and Git status stayed unchanged; the global Codex configuration hash was unchanged. Git cache-write warnings did not prevent reads/revision lookup; no repair was attempted. The client exited and the snapshot was removed. No recorded MCP, web, endpoint or service-start calls; normal model access remained available. This was not a full system/network trace. Prompts, answer, events, checks and a source archive remain local temporary evidence, not committed or guaranteed durable. No canonical edits, installs, new rules, adapter or services.

Keep accuracy and context-loading outcomes separate. Stage 0 stays partial, native search/manual verification continue, and the earlier no-retrieval failure remains unresolved. Review this result before further work; no automatic retry or promotion of the navigation hint into shared guidance.


## Concrete navigation example check

**Accuracy passed; narrow context loading did not.** On December 18, 2026, from 19:36:24 to 19:37:26 UTC including setup, manual verification and cleanup, one fresh session used headings-first navigation but then fetched broad ranges and repeated reads. The session took 22.06 seconds, exit 0, within its three-minute limit and the authorized ten-minute total. No rerun or repair.

Used the audited PR #11 snapshot (`04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634`), Codex CLI 0.179.0-alpha.5.1, gpt-6-luna and low reasoning effort; ephemeral/read-only, user configuration ignored, no subagents or added MCP configuration. All tracked files remained available. The same status question added concrete navigation examples: `rg --files`, `rg -n '^#{1,6} ' <candidate-file>` and `sed -n '<start>,<end>p' <candidate-file>`. The prompt asked for a specific evidence gap when expanding reads and preserved required guidance/source access. It supplied no reference paths, line ranges, answer key or contents. Historical reports were available; this was a repeated task, not a held-out question.

| Observed command | Captured UTF-8 output |
| --- | ---: |
| Read contract/router, list files and obtain Git HEAD | 4,999 bytes |
| Search headings across README and documentation; check Git status | 8,187 bytes |
| Read broad ranges from the plan, design and three evaluation reports | 45,145 bytes |
| Repeat previously returned plan and two evaluation ranges; no new content | 16,718 bytes |
| Total | 75,049 bytes |

All four commands exited 0. Required contract/router reads were appropriate. Headings-only discovery preceded section reads, unlike the previous navigation-first attempt. However, plan lines 1–115 included substantial material beyond the status question, and the final command repeated all returned content from three ranges already fetched (see the audit below). No public explanation identified a specific evidence gap requiring those broad or repeated reads. Using line ranges alone did not satisfy the narrow-loading criterion.

Manual review verified the answer against the pinned progress, retrieval outcome, bootstrap report and stdio scope: native search/manual verification, the five-file comparison's mixed Basic Memory outcomes, partial Stage 0 client acceptance and separate shared-service adoption were accurate. All six citation occurrences (four unique path/heading targets) resolved. Links were relative with the full revision stated once, not immutable Git URLs.

The 75,049-byte total is lower than the previous attempt's 159,838 bytes, but these are single prompted observations, not a controlled causal, speed or cost comparison. Captured output is not exact model context, tokens or unique information. This supports headings-first navigation on this task, not general context efficiency, independent entrypoint discovery or promotion of the example into a shared rule.

Snapshot hashes and Git status stayed unchanged; the global Codex configuration hash was unchanged. The client exited and the snapshot was removed. No recorded MCP, web, endpoint or service-start calls; normal model access remained available. This was not a full system/network trace. Prompt, answer, events, checks and a source archive remain local temporary evidence, not committed or guaranteed durable. No canonical edits, installs, new rules, adapter or services.

Keep accuracy and context-loading outcomes separate. Stage 0 stays partial, native search/manual verification continue, and the earlier no-retrieval failure remains unresolved. Review this result before further work; no automatic retry or shared-rule promotion.


## Concrete example read-range audit

A manual audit of the existing trace at `04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634` separated answer evidence from broader and repeated reads. No new model run. All line ranges and source-byte counts below refer to that revision.

| Context | Classification and finding |
| --- | --- |
| Contract/router | Required guidance: 3,885 source bytes. |
| File listing, headings and Git revision/status | Reasonable navigation/verification; discovery covered more documents than the answer ultimately needed. |
| Plan 17–30, Current progress | Core answer evidence: 3,126 bytes covering pilot choice, mixed comparison results, bootstrap/client limitations and separate service adoption. |
| Plan 279–283, Current plan validation | Useful corroboration and an existing citation target: 1,669 bytes, partly redundant with progress. |
| Retrieval report 3–8, Outcome | Useful corroboration and an existing citation target: 944 bytes supporting results and limited generalization. |
| Stdio report 3–10, Outcome and scope | Useful corroboration and an existing citation target: 1,184 bytes supporting the bounded result and separate adoption decision. |
| Plan 1–16, 31–115 and 266–278 | Excess for this status answer: architecture, implementation and later optional evaluations. No identified gap required these whole ranges. |
| Design 842–871 | Unnecessary deployment/authentication/backup context for this answer: 4,997 bytes. |
| Stable-ID report 1–36 | Additional history not needed by the answer's claims: 4,993 bytes. |
| Remaining retrieval/stdio report bodies | Potential deeper verification, but no specific gap was shown to require their full scope. |
| Final read command | All 16,718 returned bytes repeated previously fetched source text; zero new source content. |

**Correction to the initial report:** the final command did not extend the retrieval report. Requested lines 1–60 and the earlier 1–55 both returned the same 44-line file. Stable-ID ranges 1–45 and 1–50 both returned its 36 lines; plan ranges 266–288 and 266–290 both ended at line 283. The table and wording above are corrected. Accuracy still passes; narrow loading still fails.

Manual Git verification checked all six citation occurrences (four unique path/heading targets) and their supporting claims: [plan progress](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/docs/plan.md#current-progress), [plan validation](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/docs/plan.md#current-plan-validation), [retrieval outcome](basic-memory-retrieval-results.md#outcome) and [stdio scope](basic-memory-stdio.md#outcome-and-scope). These navigation links point to maintained documents; the audit used the pinned revision above. Relative answer links with the revision stated once remain manually resolvable, not immutable citation URLs.

A smaller task-specific candidate preserves required contract/router guidance and all four cited sections: **10,808 source bytes** (3,885 guidance + 6,923 answer/corroboration). This is not a proven minimum, an enforced allowlist, a model-context measure or a measured runtime saving. It excludes navigation, host instructions, formatting and any justified additional verification. Do not subtract it from the 75,049 captured-output total to claim token savings. The older guided set and this citation-preserving set serve different evidence scopes; neither establishes automatic selection.

The remaining hypothesis is section selection and stopping: headings-first discovery worked, but broad ranges and unchanged rereads remained. Review this audit before choosing any further test. The candidate is not promoted into guidance. Keep accuracy separate from context loading, Stage 0 partial, native search/manual verification and the earlier no-retrieval failure unresolved. Local raw evidence remains temporary; no new rules, adapter or services.


## Guided citation-set sufficiency check

On December 18, 2026, from 19:58:52 to 19:59:55 UTC including setup, manual verification and cleanup, one fresh session tested the audit's smaller reference candidate. The session took 15.87 seconds, exit 0, within its three-minute limit and the authorized ten-minute total. No rerun or repair.

Used the audited PR #11 revision (`04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634`), Codex CLI 0.179.0-alpha.5.1, gpt-6-luna and low reasoning effort; ephemeral/read-only, user configuration ignored, no subagents or added MCP configuration. The repeated status task supplied contract/router paths and the four candidate document paths/headings from the audit, not source contents, line ranges or expected answers. All tracked files remained available; the candidate was not an allowlist. The prompt allowed expansion for a stated evidence gap and preserved required guidance.

| Outcome | Observation | Limit |
| --- | --- | --- |
| Substantive accuracy | Manual review verified pilot choice, mixed comparison results, bounded stdio evidence and partial Stage 0 acceptance | Five citation occurrences/four unique targets resolved at the pin; relative links with revision stated once, not immutable URLs |
| Context loading | One targeted command read required guidance and searched named headings; no repeated reads or unrelated files | Fixed `rg -A22` windows crossed three section boundaries, so the smaller set was not isolated |
| Self-report | The answer said it did not expand beyond the requested sections | Incorrect: the recorded command returned additional sections; this is separate from the accurate substantive answer |

The command obtained Git HEAD, read contract/router and searched the three candidate documents with `rg -n -A22 '^## (Current progress|Current plan validation|Outcome|Outcome and scope)'`. It exited 0 and returned **18,115 captured UTF-8 bytes**. The extra source content was:

| Source at the pinned revision | Named section | Returned range | Extra source bytes |
| --- | --- | --- | ---: |
| Plan, Current progress | 17–30 | 17–39 | 770 |
| Retrieval report, Outcome | 3–8 | 3–25 | 2,588 |
| Stdio report, Outcome and scope | 3–10 | 3–25 | 1,050 |
| Total beyond named sections | | | 4,408 |

Plan Current plan validation (279–283) was returned without spillover. Fixed line windows are not section extraction. The additional text included the area map, comparison setup/results and stdio startup/configuration history. No public explanation identified a gap requiring it. The answer's substantive claims are supported by the named sections, but this run does not cleanly establish that the 10,808-source-byte candidate alone was sufficient: additional evidence entered the context. The candidate remains unproven by this trial, not disproven.

Keep the three outcomes separate. Captured output is not exact model context, tokens or unique source bytes; the 4,408-byte spillover measures source bodies, not all output overhead. Smaller output than earlier single runs does not establish causal efficiency, general discovery or a new context budget. This was one guided, repeated task with historical reports available, not a held-out question or independent entrypoint test.

Snapshot hashes and Git status stayed unchanged; the global Codex configuration hash was unchanged. The client exited and the snapshot was removed. No recorded MCP, web, endpoint or service-start calls; normal model access remained available. This was not a full system/network trace. Prompt, answer, events, checks and a source archive remain temporary local evidence, not committed or guaranteed durable. No canonical edits, installs, new rules, adapter or services.

Review the result before further work; no automatic retry or shared-rule promotion. Stage 0 stays partial, native search/manual verification continue, and the earlier no-retrieval failure remains unresolved.


## Exact-range guided sufficiency check

**Three task-specific passes; this same-question sequence is now stopped.** On December 18, 2026, from 20:05:21 to 20:06:16 UTC including setup, manual verification and cleanup, one fresh session read the exact candidate ranges and answered the repeated status question. The session took 15.24 seconds, exit 0, within its three-minute limit and the authorized ten-minute total. No rerun or repair.

Used the audited PR #11 revision (`04f0620d76e9e9b2a9903b6b0b7e34c2cdb6a634`), Codex CLI 0.179.0-alpha.5.1, gpt-6-luna and low reasoning effort; ephemeral/read-only, user configuration ignored, no subagents or added MCP configuration. The prompt supplied contract/router paths and exact ranges: plan 17–30 and 279–283, retrieval report 3–8, stdio report 3–10. It supplied neither source contents nor expected answers. All tracked files remained available; expansion was allowed for an identified evidence gap and required guidance still applied.

| Outcome | Observation | Boundary |
| --- | --- | --- |
| Substantive accuracy | Pilot choice, comparison qualifications, bounded stdio result and partial Stage 0 gate matched the pinned sources; six citation occurrences/four unique targets manually verified | One repeated status question at one revision; relative citations with revision stated once, not immutable URLs |
| Context loading | Recorded source outputs exactly matched the 10,808-byte candidate; no observed spillover or repeated source reads | Exact paths/ranges were supplied; this does not establish independent discovery or section selection |
| Self-report | The answer accurately reported reading the full contract/router and exact ranges without expansion | Verified against this trace only, not a general reporting guarantee |

Six completed commands returned **11,051 captured UTF-8 bytes**: 10,808 source bytes and 243 bytes from Git revision lookup, including warnings. All exited 0. The plan ranges were batched in one `sed` call; the two evaluation ranges and two guidance documents were read separately. No repairs were needed. Source-output equality supports a guided sufficiency observation for this task, not a proven minimum, enforced allowlist, context budget or general efficiency result. Captured command output does not measure all model context; host instruction injection was not independently captured. Entrypoint/order and ordinary installed-guidance/policy compatibility remain unverified.

Snapshot hashes and Git status stayed unchanged; the global Codex configuration hash was unchanged. The client exited and the snapshot was removed. No recorded MCP, web, endpoint or service-start calls; normal model access remained available. This was not a full system/network trace. Prompt, answer, events, checks and a source archive remain temporary local evidence, not committed or guaranteed durable. No canonical edits, installs, new rules, adapter or services.

Stop this same-question prompt sequence: the remaining uncertainty is transfer to different real tasks or clients, not another variation of this status question. Any future evaluation needs a separately agreed scope; none is started or automatically authorized here. Keep Stage 0 partial, native search/manual verification and the earlier no-retrieval failure unresolved. This result does not retroactively change the earlier failed/inconclusive observations or promote a shared rule.
