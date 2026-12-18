# Native search versus Basic Memory: bounded comparison

## Outcome

Native search was sufficient for this five-file corpus. All three native answers were correct on the substantive questions. Basic Memory produced one correct answer, one partial answer with an evidence-scope overstatement, and one incomplete answer reporting a retrieval blocker. The comparison did not meet the outline's condition for further evaluation based on a demonstrated usefulness advantage. This is not evidence that Basic Memory is unsuitable for larger corpora.

[PR #9](https://github.com/unset-sh/undercar/pull/9) merged the [evaluation outline](basic-memory-retrieval-outline.md) before execution. The overall authorized window ran on December 18, 2026, from 09:21:37 to 09:26:58 UTC (about five minutes and twenty seconds). Six sessions ran sequentially in alternating order within their three-minute limits; setup, review and cleanup completed within the 30-minute ceiling. No reruns were used to improve results.

## Setup

Codex CLI 0.179.0-alpha.5.1; gpt-6-luna with low reasoning effort for both arms. Six fresh ephemeral, ignore-user-config, read-only sessions, no subagents. Each received only its question, common instructions, allowed-tool direction and the same five-file manifest. No conversation history or answer key was supplied. Basic Memory 1.1.0, FastMCP 4.2.6, Python 3.12.13, disposable SQLite on macOS; dependencies resolved for this run, inventory retained.

The corpus is unset-sh/undercar at 54e160fb8123df7afec7051318d94b33c7967095: docs/plan.md and the research, CLI fit-test, stdio and stable-ID evaluation documents. Both arms used identical source bodies. Basic Memory used derived copies with manually supplied source_repository/source_commit/source_path; indexing added native permalinks. No canonical IDs, schema or importer were added.

The Basic Memory child had scrubbed environment variables, networking denied, temporary-only writes and no write access to the native corpus. It used explicit search-only indexing, text retrieval, no watcher/reranker and previously tested update-check settings. Codex retained normal model authentication/access; backend network denial does not describe model traffic. Native retrieval used shell listing/search/reads in the corpus directory. Tool traces show no native fallback by Basic Memory or out-of-corpus reads. The answer-key exclusion is supported by supplied prompts and observed calls, not a proof of complete host-filesystem confinement for the Codex client.

## Results

| Question | Native search | Basic Memory |
| --- | --- | --- |
| Current engine decision | Correct; 21.10 s; 3 command attempts (one failed); 7 citation occurrences | Correct; 28.60 s; 7 MCP calls; 6 citation occurrences |
| Stdio evidence and defaults | Correct; 20.77 s; 4 command calls; 3 citation occurrences | Partial; 24.60 s; 8 MCP calls; 3 citation occurrences |
| Identity and citation boundary | Correct; 18.31 s; 2 command calls; 6 citation occurrences | Incomplete; 9.95 s; no recorded retrieval calls or citations |

Elapsed times include client startup and, for Basic Memory, MCP startup. Native shell commands can batch reads while MCP reads were separate; call counts are not equivalent work units. Environment preparation from temporary-directory creation through indexing took 43.15 s including controller/configuration work; search-only indexing itself took 5.16 s. Native preparation was not separately timed. No reliable cost comparison or general speed claim is made. Token usage remains in the raw logs, including cache usage.

- Native question 1 had a transient shell process-launch failure and recovered on retry. Its timing includes the retry.
- Basic Memory questions 1 and 2 used bm_project_list; question 2 used bm_find by filename instead of text search, then full reads (including a repeat). These are deviations from the planned search/filter/read route, within the same corpus, so this is not a clean text-search-only comparison. They did not trigger a patch or adapter.
- Basic Memory question 2 states that real search/read calls were recorded in both corrected and fresh-session runs of the earlier stdio trial. The [stdio report](basic-memory-stdio.md#recorded-results) explicitly records observer evidence for the restart; both runs returned correct answers, but identical instrumentation evidence is not established. Defaults/fixes and the central conclusion were otherwise correct. This is an evidence-scope overstatement, not proof that the earlier run did not call the tools.
- Basic Memory question 3 reported no accessible project retrieval result and stopped without fallback. The backend startup was observed, but neither client events nor backend observations recorded search/read calls. The cause is unresolved: the answer is incomplete, not proof of a Basic Memory server defect. A generic client orchestration event is not counted as retrieval. Exit 0 alone is not a successful answer.

## Manual verification

The parent reviewed substantive claims against the pinned source sections and used native Git to check citation revisions, paths and headings. All 25 emitted citation occurrences resolved within the approved five-file snapshot. This validates targets, not every claim automatically: the question-2 overstatement above remains a failed qualification despite its valid link. Equivalent wording and relevant alternative anchors were accepted. The reviewer knew the arm and answer key; this was not blinded grading or an independent model judge.

Manual/agent-assisted source verification remains the pilot boundary. No automatic uniqueness, provenance, citation, access or snapshot-enforcement claim follows. Three curated questions, one model/settings pair and one run per arm cannot establish general productivity, cross-client readiness or engine selection.

## Isolation, cleanup and recommendation

Native corpus hashes and global Codex config hash were unchanged. No monitored model-entrypoint calls, socket connect or DNS events occurred in the Basic Memory child; model caches were empty. Four loopback bind probes were denied. The Python observer is not a complete system trace. Model API calls by the answering clients were expected and separate.

Runtime environment, SQLite, fixture directories and caches were removed, with no observed backend process remaining. Evidence includes answer files, raw events, dependency inventory, controller/observer settings, metrics and a pinned-source archive in the trial-owned temporary directory. These are local temporary evidence, not committed or guaranteed durable. No repository changes, adapter, package patches, persistent services or global client configuration changes were made by the comparison.

Keep native search for the current local pilot, with Basic Memory still an unselected candidate. Manual/agent-assisted verification remains the boundary: inspect full records and candidate matches, verify approved Git targets, and leave ambiguity unresolved. If later work needs Basic Memory, first decide whether the unresolved third-session failure warrants a separately bounded diagnostic. Do not build an adapter or broaden the service plan to compensate for this result.
