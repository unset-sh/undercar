# Basic Memory Codex stdio fit-test results

## Outcome and scope

The corrected configuration passed one search/read task and a fresh-session repeat on December 18, 2026, from 08:48:37 to 08:54:42 UTC (about six minutes, within the 20-minute limit). [PR #5](https://github.com/unset-sh/undercar/pull/5) was merged before this separately authorized test. This extends the [SQLite CLI trial](basic-memory-fit-test.md), not a shared-service adoption decision.

Versions: Basic Memory **1.1.0**, resolved FastMCP **4.2.6**, Python **3.12.13**, Codex CLI **0.179.0-alpha.5.1**, model **gpt-6-luna**, SQLite on macOS. Basic Memory was pinned; dependencies were resolved for this trial, not installed from a previously frozen lockfile. No cost comparison was made.

Codex used command-scoped MCP configuration with `--ignore-user-config`, `--ephemeral` and `--no-daemon`. Normal Codex authentication/model access remained available; the Basic Memory stdio child had a scrubbed environment, networking denied, and writes confined to the test directory. There was no HTTP endpoint, persisted project trust, global MCP configuration, package patch or protocol adapter. Profiling/audit hooks were test observation and fail-fast controls.

## Startup failures and configuration corrections

The first session received no fit tools and performed no retrieval. Basic Memory's background update check attempted blocked PyPI DNS. A diagnostic attempt with that update disabled and backend stderr captured failed the required MCP handshake: FastMCP tried to inspect its default version cache outside the permitted directory.

| Setting | Tested value | Purpose |
| --- | --- | --- |
| Basic Memory `auto_update` | `false` in temporary config | Disable the background package update check |
| `FASTMCP_HOME` | Test-owned temporary directory | Keep FastMCP state within the allowed filesystem |
| `FASTMCP_CHECK_FOR_UPDATES` | `off` | Disable FastMCP's version check |

These existing settings fixed startup without relaxing isolation or changing package code. The default configuration did not pass. They supplement the prior SQLite/text/read-only/non-indexing settings; they are not a complete deployment recipe or proof for other versions.

## Recorded results

| Check | Observation | Limit |
| --- | --- | --- |
| Actual Codex connection | Corrected and fresh-session runs exited 0 | One client/model/dependency set |
| Text search and read | Both answers: Markdown; accepted/pending/unverified; native reference `fit/finding-a` | One synthetic record, not a quality benchmark |
| Real tool calls after restart | Observer recorded `bm_search(mode=text, project=fit)` and `bm_read(identifier=finding-a.md, project=fit)` | No HTTP/shared-service path |
| Tool discovery | Client reported 11 read-oriented tools, including search/read | No independent complete protocol-list capture or attempted write call; write enforcement unproven |
| Files/non-indexing | Canonical and pre-seeded derived hashes unchanged; startup logs showed initialization without a new indexing pass | No live filesystem-change/watcher test |
| Inference/network | Corrected and restart runs had zero monitored model calls or connect/DNS events; inspected model caches empty | Selected Python entrypoints only, not a complete system trace; failed startup attempts remain separate evidence |
| Shutdown and isolation | All recorded child PIDs exited; global Codex config hash unchanged | Clean shutdown/restart, not crash recovery |

The backend logged four entities with empty embeddings at successful startup. Each successful process attempted a loopback bind under the network-denying sandbox; no network listener was started. Network denial alone was not used as proof of no inference. Supplied content states were preserved and interpreted; no automatic supersession or Git-citation authority was demonstrated.

## Cleanup, evidence and remaining work

Temporary venv, SQLite/configuration, fixture copies and caches were removed. No persistent test process/service or global configuration change remained. Raw outputs, resolved dependencies, observer scripts and process/hash checks remained local temporary evidence; they are not committed or guaranteed durable. This report records reviewed observations, not a packaged reproducible harness.

PostgreSQL, shared HTTPS/authentication, complete write denial, automatic Git provenance, atomic source publication, revocation, Claude/Cursor and organization-wide adoption remain unverified. The configured Basic Memory tool discovery does not prove automatic Undercar instruction discovery or complete Stage 0 acceptance.

## Docs-only follow-up

The [worked mapping](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/docs/design.md#worked-mapping-to-basic-memory) now records this proposal and its gaps; it has not been runtime-tested. Original scope:

Map the [existing finding fields](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/docs/design.md#lightweight-records-and-retrieval) and [record links](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/docs/design.md#explicit-record-links) onto Basic Memory's native metadata/permalinks using one worked example in the design. Follow canonical Markdown → derived note → search/full read → original Git citation. Keep stable finding identity, indexed document revision, reviewed code revision and decision states distinct. Show how a rename and a proposed supersession affect the mapping without retiring an accepted finding or its sibling.

Record only supported mappings and unresolved gaps; do not create a second schema/graph, implement an importer/adapter, or rewrite consumer source documents. This should determine whether thin integration is plausible before more runtime work. Basic Memory remains a reuse candidate; later runtime tests require a separate scope.
