---
id: 01a28b06-1b78-745f-99d8-644085f9e760
ata: UN-00-06-00-320-001
title: PostgreSQL and pgvector experiment results
status: proposed
scope: unset-sh/undercar
---

# PostgreSQL and pgvector experiment results

Results recorded for review; this evaluation does not select an engine or authorize further execution. The [original scope](https://github.com/unset-sh/undercar/blob/d7d14dc821396c015bad879d2f43efc9775f5ce5/docs/evaluations/EVAL-001-postgres-pgvector.md) remains available at the merged revision.

[PR #24](https://github.com/unset-sh/undercar/pull/24) merged as `d7d14dc821396c015bad879d2f43efc9775f5ce5`. Runtime window: 2026-12-18 21:19:04–21:21:28 UTC, including preflight, image acquisition, checks and runtime cleanup (2 minutes 24 seconds, within the 45-minute ceiling). Report preparation followed cleanup. No model calls, production deployment or canonical-file edits were made.

## Setup

- Already running local Docker Desktop context desktop-linux, Unix socket, Docker 29.10.1, linux/arm64.
- Image pgvector/pgvector@sha256:e117f7e160d2bac88ced018d073944214a558c54e3ebf725fe7f33e232ea05f0, resolved from 0.8.1-pg17-bookworm and pulled by digest.
- Observed PostgreSQL 17.8 (Debian 17.8-1.pgdg12+1), pgvector 0.8.1.
- Network none, no published ports or host mounts, empty listen_addresses. One CPU, 768 MiB container memory, 128 PIDs; database tmpfs 384 MiB and socket tmpfs 16 MiB. Local disposable trust authentication only; no inherited application credentials.
- The [five-document corpus](../../docs/evaluations/basic-memory-retrieval-outline.md#fixed-corpus) at Undercar 54e160fb8123df7afec7051318d94b33c7967095, plus five synthetic records across two temporary Git repositories. Ten initial rows, nine after replacement. All vectors hand-assigned, three dimensions; no embeddings, approximate index or semantic ranking.
- Fixture A revisions: 64e13d4619307ad44cbbe2350e97d5c42e43bd48 → f7bbe9922f61d7ae4fd371566160da8c09abcf36. Fixture B: e38aecba7a9d5272740fc3338760781ad2ab76a3.

## Observations

All 21 harness assertions passed; these are assertions within one fixture, not 21 independent evaluations.

| Area | Observed result |
| --- | --- |
| Identity | Scoped A resolved correctly; same ID allowed in the other repo; duplicate within one repo rejected with SQLSTATE 23505 by the fixture constraint. |
| Text | Literal match returned B; explicit simple full-text configuration returned current cedar records A,B,D. |
| Vectors | Filtered exact L2 distances were A=1, B=1, D=5. Stable ID broke the tie; top two A,B excluded the closer superseded/other-repo rows. |
| Publication | Rename A retained identity; edit B changed text and vector distance to 2; D disappeared. |
| Failure | Injected division by zero after deletion and a partial insert aborted the replacement. A subsequent connection returned the entire previous snapshot unchanged. |
| Git | Agent-side Git checks verified all 10 initial and 9 updated document bodies, hashes and full-document line ranges. Manually inspected old/new Alpha and edited Beta targets. A deliberately wrong revision/path projected by SQL failed Git resolution, as intended. Old Alpha remained resolvable at its old revision before fixture cleanup. |
| Preservation | Canonical worktree file hashes and Git status unchanged. |

Expected vector distances were simple hand-calculated numbers; source expectations used native Git objects, not the database's reported hashes alone. Git verification was performed outside the database through script-assisted and manual inspection, not an implemented citation validator. It checks targets and bytes, not the truth of prose. Wrong provenance was a query control, not a test of ingestion-time rejection.

## Cleanup and limitations

Removed the named container with its storage; container listing returned no match. Removed both temporary Git repositories. No database listener or persistent service remains. The pulled image remains in Docker's shared cache; no shared pruning was performed. Local evidence (trial.py, fixture.sql, results.json, citations.json, versions.txt, cleanup.json and this report) remains in the trial-owned temporary directory and is not committed or guaranteed durable. This report is the maintained evidence summary, not a packaged reproducible harness. Synthetic Git commits are no longer locally resolvable after cleanup; their observed verification is recorded, not a retention guarantee.

This demonstrates a small SQL fixture using PostgreSQL/pgvector primitives, not Basic Memory PostgreSQL compatibility, an indexer, automatic provenance, concurrent snapshot publication, authentication, access enforcement, hybrid quality, scale or production readiness. Basic Memory was not run, and no competing parser/service/adapter was built. The [SQLite fit](../../docs/evaluations/basic-memory-fit-test.md), [stdio](../../docs/evaluations/basic-memory-stdio.md), [stable-ID](../../docs/evaluations/basic-memory-stable-id.md) and [native comparison](../../docs/evaluations/basic-memory-retrieval-results.md) findings retain their original limits. Basic Memory remains an unselected reuse candidate, not rejected for larger corpora; its PostgreSQL path was not tested here. The earlier no-retrieval failure remains unresolved. Stage 0 remains partial; native search/manual verification remain the pilot, and Claude testing remains deferred.

Smallest next step: review these results, then perform a bounded source review of Basic Memory's supported PostgreSQL interfaces against the required outcomes before choosing integration work. Start with the previously reviewed 1.1.0 source pin; distinguish later-version evidence explicitly. No runtime test, adapter or service follows automatically. Do not interpret the fixture's unique constraint or transaction as guarantees already supplied by Basic Memory.
