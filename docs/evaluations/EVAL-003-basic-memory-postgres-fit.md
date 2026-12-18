---
id: EVAL-003
kind: evaluation
title: Basic Memory PostgreSQL text-only fit-test outline
status: proposed
scope: unset-sh/undercar
related: [EVAL-001, EVAL-002]
---

# Basic Memory PostgreSQL text-only fit-test outline

Scoped, not executed. Test whether supported Basic Memory CLI indexing and text search/read work against disposable PostgreSQL while preserving Git-backed notes and avoiding inference. This document authorizes no execution, model calls or deployment.

## Boundary and pins

- **45 minutes total**, including preparation and cleanup; reserve the last 10 minutes for cleanup/reporting. One setup and one fixture sequence. Stop on a required package patch, adapter, unsupported internal-table access or broader infrastructure work.
- Basic Memory **1.1.0**, source baseline `51036fbadc850dc1686dcb9c22df76885d153201`. Use Python **3.12.13** and FastMCP **4.2.6** as the prior-trial candidates, not a promise of PostgreSQL compatibility. Before execution, pin the runner image by digest, record package artifact hashes and freeze the resolved dependency inventory. No silent version upgrades to make the test pass.
- Reuse [EVAL-001](EVAL-001-postgres-pgvector.md)'s PostgreSQL **17.8** / pgvector **0.8.1**, ARM64 image `pgvector/pgvector@sha256:e117f7e160d2bac88ced018d073944214a558c54e3ebf725fe7f33e232ea05f0`. Verify actual versions and local platform at preflight.
- Use an already running local container runtime. A temporary runner and database communicate only on a dedicated internal network, with no host ports, external runtime egress, host socket mounts or inherited application/model credentials. Verify isolation before importing Basic Memory. Use trial-only database credentials, explicit CPU/memory limits and owned ephemeral storage. Canonical Git sources are not mounted writable into either container.
- Package/image acquisition belongs to a separate preparation phase, within the time budget and explicitly authorized with execution. Acquire packages only; no model artifacts or inference. Then install from prepared artifacts offline in the disposable runner. If the isolated setup cannot be established within scope, report blocked rather than using the homelab or changing global configuration.
- No MCP client, endpoint, watcher, embeddings, vector query, synthetic-vector import, model judge, agent session, global configuration or production Compose implementation. pgvector remains a backend dependency even though semantic retrieval is deferred.

## Fixture and supported path

Use **three tiny Markdown notes** in one temporary Git repository: a current finding to rename, a current finding to edit and a superseded finding to delete. Record two commits and explicit expected text, IDs and states. Only derived copies are indexed. Their repository/commit/path/hash provenance is manually supplied from verified Git objects; no general importer or schema is introduced.

Reuse the constrained settings from the [SQLite](basic-memory-fit-test.md) and [stdio](basic-memory-stdio.md) trials: explicit text retrieval, non-watching/non-indexing readers, read-only tool configuration, disabled reranking/telemetry/update checks and temporary cache/config paths. Record exact settings rather than calling them a complete no-inference recipe. Select the PostgreSQL backend, trial database URL and pgvector backend explicitly.

Register the project using the supported `project add --no-wait --local` path, then explicitly use `reindex --search --project <fixture>`. The ordinary project-add/index defaults may embed; do not use them. Use native CLI text search, metadata filtering and full reads, with an explicit project on every operation. Inspect the actual CLI syntax at the pinned version before execution; do not substitute internal Python repository methods.

Before package startup, install trial-only fail-fast observation around known embedding/model/reranking entrypoints and inspect attempted network access and model-cache changes. This is an observation harness, not a package patch or replacement provider. Network denial alone cannot prevent local inference. Stop before an observed inference/download attempt; if startup needs an actual model to discover dimensions, record that blocker instead of supplying one. Do not claim a universal no-inference guarantee from selected hooks.

## Checks and stop conditions

| Check | Expected evidence |
| --- | --- |
| Fresh startup and search-only indexing | PostgreSQL schema/init and explicit indexing succeed through supported commands, with no observed inference/download attempt. Capture backend errors and failed-file counts, not just exit codes. |
| Text search and full read | Known terms find the intended notes; repository/ID and status filters return the expected candidates. Read full records to inspect metadata; a result is not proof of unique identity or citation authority. |
| Git verification | For every cited note, manually check repository identity, exact commit/path, body/hash and cited lines against Git. Original file hashes stay unchanged. A deliberately wrong provenance target is rejected by the verifier, not assumed rejected by Basic Memory. |
| Rename/edit/delete | Replace derived input with the second approved revision and reindex search-only. Confirm preserved authored ID at the renamed path, edited text and updated provenance, and removal of the deleted note from current results. Old citations resolve through Git during the trial. Do not assume native permalink identity equals Git identity. |
| Fresh reader and readiness | One fresh CLI process repeats one search/read against the existing index. Inspect file/relation readiness and failed work; pending embeddings do not alone fail a text-only test. Readiness is supporting evidence, not atomic snapshot proof. |
| Cleanup | Remove only owned containers, network, credentials, database storage, derived copies and temporary Git repositories. Verify removal and canonical hashes. Preserve a compact report; shared image caches may remain and must be disclosed. |

An inability to establish observation/isolation, an inference attempt, required model download, unsupported interface, canonical-file mutation, or the time ceiling stops the test. Do not patch dependencies, broaden privileges or add a provider stub to obtain a pass. Preserve failed/skipped checks and cleanup evidence.

## What this can decide

A pass supports only the tested PostgreSQL text-only CLI lifecycle and note-provenance handling. It does not prove semantic quality, automatic Git citations, duplicate-ID enforcement, access control, concurrent publication, three-client integration or production readiness. The earlier no-retrieval failure remains unresolved. Native search/manual verification remain the pilot; Stage 0 stays partial and Claude testing stays deferred.

Record exact versions/digests/artifacts/settings, expected versus observed results, observation coverage, manual Git checks, elapsed time and cleanup. Review that evidence before selecting integration work. No further runtime work follows automatically.

## Container packaging direction

The eventual Basic Memory/Undercar runtime can be packaged in a Docker container, with PostgreSQL as a separate service and state outside replaceable application containers. This fits the existing Compose foundation; it is not a requirement to put the application and database into one container. The disposable runner tests dependency/runtime feasibility only. Production images, persistent storage, authenticated access, backups and deployment remain later reviewed work.
