# Basic Memory stable-ID and Git citation trial

## Outcome and scope

The narrow CLI trial passed on December 18, 2026, from 09:07:02 to 09:10:39 UTC, including setup and cleanup (under four minutes, within the 20-minute budget). It exercised the [worked mapping](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/docs/design.md#worked-mapping-to-basic-memory) after [PR #7](https://github.com/unset-sh/undercar/pull/7) merged. Native filters and full reads supplied enough evidence for agent-assisted identity and Git-target checks in a small synthetic fixture. This does not establish automatic validation or shared-service readiness.

Basic Memory **1.1.0**, Python **3.12.13**, disposable SQLite on macOS. The parent agent invoked native CLI commands; this was not another configured MCP-client or cheaper-model trial. Dependencies were resolved for this run, not installed from a previously frozen lockfile.

## Setup and observations

A temporary Git repository contained a code commit C and a later finding document at D. A second disposable clone renamed the document at D2. Only derived copies were indexed; their source metadata was manually supplied. Basic Memory ran with a scrubbed environment, network access denied, writes confined to the trial directory and writes to canonical fixture snapshots denied. Existing text-search, read-only, non-watching and update-check settings were reused. No package patch or adapter was needed.

| Check | Observation | Boundary |
| --- | --- | --- |
| Exact identity lookup | Native `tool search --mode text --filters` with `source_repository` + `id` returned one matching note before and after rename | Metadata filters find candidates; they do not establish source authority |
| Full reads | Preserved finding ID, accepted/pending/pending states and code commit C | Search results omitted custom metadata; inspect the full record |
| Rename and reindex | One indexed, one deleted; one current match at the new path; native permalink retained | Generated external ID changed; do not use it as canonical identity |
| Git targets | Native Git resolved the returned document commit/path and `Recommendation` heading at D and D2; code evidence resolved separately at C | Local synthetic Git targets, not live GitHub URLs; source metadata was not automatically generated |
| Old citation after rename | D/old path remained resolvable through Git history | Not historical retrieval from Basic Memory or a retention guarantee |
| Duplicate-ID control | Two matching notes, `has_more=false`; treated as unresolved ambiguity | Basic Memory did not reject the duplicate; neither first-result selection nor approximate totals prove uniqueness |
| Incorrect provenance | Full read returned a deliberately wrong document commit unchanged; Git rejected the path at that commit | Agent-side verification rejected the citation; Basic Memory did not validate it |
| Source preservation | Canonical fixture hashes unchanged and both Git checkouts clean | Small controlled fixtures only |

There were zero monitored model-entrypoint calls, socket-connect or DNS events, and inspected model caches were empty. Eleven loopback bind probes were denied. These are selected Python observations, not a complete system trace or universal no-inference guarantee. An inventory-only `uv` command initially failed under the host sandbox; a trial-local cache resolved it without changing runtime isolation.

## Pilot boundary and remaining gaps

Keep verification manual/agent-assisted: search within the approved source scope, inspect full records and all candidate matches, and check repository identity, document commit, path and heading against the approved Git snapshot. Check code evidence at its own revision. A duplicate, missing target or conflicting provenance stays unresolved; do not issue a verified citation. A metadata repository label is not authorization or proof of repository identity.

This trial did not implement or prove automatic provenance generation, uniqueness enforcement, relation/supersession traversal, pagination at scale, atomic snapshot publication, cross-repository authorization, revocation, historical database retrieval or shared-client operation. The proposed-supersession rule remains part of the design; it was not retested here. No new schema, adapter or services are authorized by these results.

## Cleanup and next step

Temporary environment, SQLite, fixtures and caches were removed; no backend process remained. Canonical project files and global configuration were untouched. Outputs, dependency inventory, verification results, observer scripts and a synthetic Git bundle remain local temporary evidence, not committed or guaranteed durable. This report is a reviewed observation record, not a reusable test harness.

Review these results and the manual pilot boundary before choosing further work. Basic Memory remains a reuse candidate; automatic validation and shared-service adoption remain separate decisions. No additional runtime trial is authorized by this report.
