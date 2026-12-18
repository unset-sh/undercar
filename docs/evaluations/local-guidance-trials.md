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
