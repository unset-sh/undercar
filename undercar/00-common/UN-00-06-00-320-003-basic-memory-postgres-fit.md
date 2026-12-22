---
id: 01a28b18-f798-7183-8100-b17d21e78b1e
ata: UN-00-06-00-320-003
title: Basic Memory PostgreSQL text-only fit-test results
status: proposed
scope: unset-sh/undercar
related: [UN-00-06-00-320-001, UN-00-06-00-320-002]
---

# Basic Memory PostgreSQL text-only fit-test results

Results recorded for review. The [original scope](https://github.com/unset-sh/undercar/blob/e39db6f62ce5f4835dc52edb1cf5f80042e15657/docs/evaluations/EVAL-003-basic-memory-postgres-fit.md) was merged in [PR #27](https://github.com/unset-sh/undercar/pull/27) before execution. The corrected configuration passed the bounded CLI fixture. This is not production adoption or a universal no-inference guarantee.

The earlier no-download preflight stopped before testing. This retry separately allowed package/image acquisition while prohibiting model downloads, inference and package patches. It ran on 2026-12-18 from 21:40:57 to 21:47:25 UTC, including preparation and runtime cleanup (6 minutes 28 seconds, within the 45-minute ceiling). Report preparation followed cleanup.

## Versions and isolation

- Basic Memory 1.1.0, FastMCP 4.2.6, Python 3.12.13, asyncpg 0.32.0; full dependency freeze and 148 downloaded wheel hashes retained. Dependencies were resolved for this run, not installed from a previously reviewed frozen lockfile.
- Five selected files in the downloaded Basic Memory wheel matched source commit `51036fbadc850dc1686dcb9c22df76885d153201` before execution. All 593 installed Basic Memory package files matched the wheel after execution. This is package-integrity evidence, not a full source-to-wheel audit.
- Python ARM64 image: python@sha256:3f9c7f75b916e8279e24136d7a57769aba9e193715be52570417698c52d6eed0.
- PostgreSQL 17.8 / pgvector 0.8.1: pgvector/pgvector@sha256:e117f7e160d2bac88ced018d073944214a558c54e3ebf725fe7f33e232ea05f0.
- Already running local Docker 29.10.1, desktop-linux Unix socket. Preparation downloaded binary Python packages only; application runtime installed offline from that wheelhouse.
- Runner and database used a dedicated internal Docker network with no published ports or host socket mounts. Runner root was read-only, state/derived files trial-owned, canonical Git notes not mounted into the containers. Database storage used tmpfs. Limits: runner 2 CPUs/2 GiB/128 PIDs, database 1 CPU/768 MiB/128 PIDs; temporary PostgreSQL credentials only.
- Explicit PostgreSQL/pgvector backend, text search, index_changes=false, read_only=true, reranker disabled, telemetry/update checks disabled, isolated config/FastMCP/model caches. HF_HUB_OFFLINE and TRANSFORMERS_OFFLINE enabled. Exact settings retained with database credential redacted.

## Setup corrections

Two registration attempts failed before indexing because config loading attempted to create the default /root/basic-memory project on the read-only root filesystem. An explicit empty projects map alone was insufficient: config loading also constructs defaults. The existing BASIC_MEMORY_HOME=/state/default-notes setting resolved it, alongside the trial config directory and explicit fixture project. The successful supported registration used project add fixture /notes --no-wait --local, then reindex --search --project fixture; no ordinary embedding-enabled project-index command was used.

The first observation harness also logged a shutdown-only AttributeError when a module name became None. Its guard was corrected before successful startup. This was a test-harness correction, not a package patch or provider replacement; initial failures are retained. No package changes, adapter or model stub were needed.

## Results

Three canonical Markdown notes at Git f453542967938c5de277e4ae5e132badad8a666f represented two current findings and one superseded finding. Revision 70afae7f4c4ec38025875699470e567ae5ea7522 renamed one, edited another and deleted the superseded note. Derived provenance was manually supplied from Git. Basic Memory added native permalink metadata to derived copies only.

| Check | Observed result |
| --- | --- |
| Initial indexing | 3 observed, 3 indexed, 0 failed, 0 deleted. PostgreSQL catalog inspection confirmed the schema and pgvector extension. |
| Text and metadata | Cedar query found alpha.md; repository/status filters returned alpha.md and beta.md; repository/authored-ID lookup found FND-001. Full reads retained authored states and source provenance; search results did not expose all custom metadata. |
| Revision handling | Second pass: 2 observed, 2 indexed, 0 failed, 2 deleted. Authored FND-001 resolved at renamed.md; Birch replaced Maple; FND-003 disappeared from current results. The rename was not proof of retained Basic Memory internal identity. |
| Git verification | Script-assisted Git checks verified all three initial notes, both updated notes and the fresh reader's note against declared commit/path, canonical hash, authored metadata, body and full-note line count. The agent manually inspected the initial and renamed Alpha sources. A wrong commit/path control was rejected by Git outside Basic Memory; not an ingestion-time validation test. |
| Fresh reader | A fresh CLI process found Cedar at renamed.md; a subsequent fresh full-read process preserved its second-revision provenance. No MCP lifecycle or agent bootstrap was tested. |
| Readiness | Files idle (2/2), relations idle (0 pending), embeddings pending (2). Overall pending was expected for text-only operation, not a failed note-index test or permission to generate embeddings. |
| Preservation | Canonical Git objects matched recorded hashes; temporary canonical checkout and Undercar worktree remained clean. Historical first-revision citation resolved before cleanup. |

104 harness assertions passed within this one fixture sequence, including command exits and field comparisons; these are not 104 independent evaluations or a benchmark. Expected text and source bytes came from fixture definitions and native Git, not solely from Basic Memory's supplied metadata.

## Inference observation and limits

The selected Python profiler was configured to stop before known Basic Memory embedding/reranking entrypoints and model library/provider calls executed; audit hooks observed network events and denied listener probes. Across 21 recorded CLI starts there were no monitored model-entrypoint hits; model-cache locations contained no files. Twenty-one loopback bind probes were denied.

No model calls or model downloads were performed or observed. This is not a complete system trace: C-level asyncpg connections were not captured by the Python audit hook even though PostgreSQL was demonstrably used. Network isolation was separately checked through the internal Docker network and port configuration; zero Python connect events are not evidence that no database connections occurred. The selected hooks do not prove every possible inference route absent in every configuration/version.

## Cleanup and decision boundary

Removed runner/database containers, their temporary storage, the dedicated network, credentials, virtualenv, wheelhouse, derived notes and temporary Git repository. Container/network listings returned no experiment matches. Shared downloaded images remain cached; no shared pruning was performed. Sanitized evidence and controller scripts remain in the trial-owned temporary directory, not committed or guaranteed durable. This report is the maintained summary, not a packaged reproducible harness. Synthetic Git targets no longer resolve locally after cleanup; their observed verification is recorded.

This supports the tested Basic Memory PostgreSQL text-only CLI path with corrected trial configuration. It does not establish semantic quality, automatic provenance/ID enforcement, source authorization, atomic snapshot publication, concurrency, HTTP/MCP/client compatibility, model-free behavior under other defaults or production readiness. Native search/manual verification remain the pilot; Stage 0 stays partial, Claude testing deferred and the earlier no-retrieval failure unresolved.

Smallest next step: review these results and configuration corrections before choosing further integration. Basic Memory remains an unselected reuse candidate; this narrow PostgreSQL result supplements the [source review](UN-00-06-00-320-002-basic-memory-postgres.md) and [earlier SQLite trials](../../docs/evaluations/basic-memory-fit-test.md), without resolving the separate [client comparison limitations](../../docs/evaluations/basic-memory-retrieval-results.md). No deployment or broader runtime work follows automatically.
