# Basic Memory SQLite fit-test results

## Outcome and scope

The narrow CLI checks passed on December 18, 2026. The trial ran from 08:33:48 to approximately 08:42 UTC, within the 45-minute budget. This supports further evaluation, not adoption or an end-to-end no-inference guarantee. It follows the [research trial](basic-memory-research.md).

Basic Memory **1.1.0**, Python **3.12.13**, disposable SQLite, macOS; host Codex CLI reported **0.179.0-alpha.5.1**. Codex invoked Basic Memory CLI commands through its execution tools, not a configured MCP connection. Four installed files (CLI indexing, local project indexing, configuration and semantic runtime) matched source commit `51036fbadc850dc1686dcb9c22df76885d153201` byte-for-byte; this was not a full-package source audit.

`gpt-6-luna` answered the three retrieval questions. The parent handled setup, fixtures, instrumentation and verification after the cheaper agent stopped prematurely over a Python-version mismatch and a misleading source comment. A suitable Python was already installed; the actual provider constructor was lazy. This was a supervised trial, with no measured cost comparison or claim of independent cheap-model execution.

## Setup and recorded observations

Four synthetic Markdown fixtures represented a plain guide, an accepted-but-unimplemented export decision, a proposed replacement and an independent verified shortcut decision. Native search supplied the baseline. Only derived copies were indexed. A separate disposable Git clone supplied a second revision for a rename; neither canonical snapshot was changed by indexing.

The configuration used SQLite, `index_changes=false`, `read_only=true`, default text search, disabled reranking and telemetry, and isolated configuration/vault/model caches. Runtime networking was denied and filesystem writes were confined to the test directory; inherited credentials were excluded. A Python profiler stopped before selected embedding/model/reranking entrypoints, while audit hooks recorded socket operations. No package patch or integration adapter was created.

| Check | Recorded result | Limit |
| --- | --- | --- |
| `bm reindex --search --project fit` | Exit 0; four observed, four indexed, zero failures | Explicit search-only CLI path |
| Three text searches followed by full reads | 3/3 answers correct: Markdown accepted/pending/unverified; JSON proposed/pending/unverified; shortcut accepted/implemented/verified | Parent checked returned frontmatter; search snippets do not carry every custom field |
| Canonical preservation | All four original SHA-256 values unchanged; both disposable Git snapshots clean | Derived copies changed, as expected |
| Rename and search-only reindex | Exit 0; one indexed, one deleted, zero failures | Does not prove atomic whole-snapshot publication |
| Supplied provenance | `source_repository`, `source_commit` and `source_path` survived a full read after rename/reindex; parent resolved the reference against the fixture Git snapshot | Hand-authored fixture metadata, not automatically generated or validated Git citations |
| No-inference observations | No monitored model-entrypoint calls, no socket connect/DNS audit events, inspected model caches empty | Selected Python paths only, not a complete system trace |
| Fresh processes | Later CLI processes reopened SQLite and returned expected results | No MCP lifecycle, watcher or actual client bootstrap tested |

The proposed replacement did not cause the agent to retire the accepted finding. This demonstrates preservation and interpretation of supplied states, not automatic supersession enforcement. Native references were note paths/permalinks; a later hand-authored metadata fixture established provenance retention only.

Twelve loopback bind attempts were audited across CLI invocations under the network-denying sandbox; no listener or persistent service was started. Network denial alone was not taken as proof of no inference. An optional parent-side read-only SQLite row-count inspection failed and was not pursued; there is no claim about vector-table counts.

## Limits and cleanup

No PostgreSQL, shared authentication, source revocation, automatic provenance mapping, whole-snapshot consistency or Claude/Cursor acceptance was tested. No controlled productivity comparison was made. Full-record reads were necessary to inspect custom states/provenance.

Temporary venv, database/configuration, vault copies and caches were removed; no test process remained. Canonical Undercar files and global client settings were untouched during the trial. This document preserves the reviewed observations; raw logs, dependency inventory, observer scripts and fixture bundles remained local temporary evidence and are not committed or guaranteed durable. This is not a packaged reproducible test harness.

## Historical next-step proposal

This proposal was subsequently authorized and exercised; see the [stdio results and configuration corrections](basic-memory-stdio.md). The original scope follows for comparison.

After this report is reviewed, separately authorize at most **20 minutes including setup** for **one Codex MCP connection over stdio**, using the same pinned Basic Memory version and disposable SQLite. Reuse the tiny fixtures and isolation controls; do not broaden to HTTP, PostgreSQL, embeddings or managed client distribution.

Check discovery of the intended read tools, one text search plus full read, shutdown and restart, and the same inference/file-preservation observations. Record the actual Codex/model versions and whether MCP startup honors the non-indexing configuration. A stdio child is still a runtime process; this proposal grants no permission to start it now. Stop on a required patch/adapter, inability to keep the trial isolated, or the time limit. Restore any temporary client configuration and remove test-owned runtime resources.

This addresses the largest remaining difference from the CLI trial. Keep Basic Memory a reuse candidate until that and the later adoption gates pass; do not build a custom retrieval engine meanwhile.
