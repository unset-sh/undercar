---
id: 01a28b16-8e68-7c14-93c1-b39476ae1726
ata: UN-00-06-00-320-002
title: Basic Memory PostgreSQL source review
status: proposed
scope: unset-sh/undercar
related: [UN-00-06-00-320-001]
---

# Basic Memory PostgreSQL source review

Source-only findings recorded for review. Baseline: Basic Memory 1.1.0, commit `51036fbadc850dc1686dcb9c22df76885d153201`, matching the [earlier research](../../docs/evaluations/basic-memory-research.md). Inspected the pinned source archive; no package installation, upstream tests, Basic Memory process, database, model calls or deployment. No conclusions about newer releases.

## Simple ownership and flow

**Git versions the notes; Basic Memory handles indexing and retrieval; PostgreSQL stores the derived index.** This is the candidate integration, not an adoption or runtime-readiness claim. Embedding generation and semantic retrieval are deferred; backend dependencies still apply. At the pinned revision, the default PostgreSQL backend initializes pgvector storage even for a text-only integration. [Initialization source](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/repository/postgres_search_repository.py#L160-L171).

```text
Markdown notes and YAML in Git
  → derived copies of approved note revisions
  → Basic Memory indexing
  → PostgreSQL index (pgvector backend dependency retained)

Agent → Basic Memory search/read → verify note against its Git source
```

Git repositories stay outside PostgreSQL. The index can store note text, metadata, links and source commit/path/hash; it does not need to store the Git repository or reproduce Git's history machinery. Git diffs can identify changed notes, while original bytes and past citations come from Git. This is an integration proposal: automatic provenance extraction and validation are not implemented.

Keep derived copies because Basic Memory may add native metadata; do not let indexing rewrite canonical notes. Preserve authored IDs, states and links. Search candidates and full reads remain separate from manual Git verification. An indexed note must identify its actual source revision, never silently claim current HEAD. Missing, stale, conflicting or ambiguous evidence remains explicit; fall back to native search when needed.

## What can be reused

| Area | Inspected support | Limit against UN-00-06-00-320-001 |
| --- | --- | --- |
| PostgreSQL configuration | [Explicit `database_backend=postgres`, `database_url` and pgvector configuration.](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/config_models.py) | Config support is not a runtime compatibility test. |
| Text and metadata retrieval | [PostgreSQL text search and metadata filtering; source tests cover native search paths.](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/repository/postgres_search_repository.py) [Tests inspected, not run.](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/tests/repository/test_postgres_search_repository.py) | Reuse supported search/read interfaces; do not write internal tables. Custom YAML IDs are not automatically unique or authoritative. |
| Vector retrieval | [Native pgvector implementation uses cosine distance and project/filter scoping.](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/repository/pgvector_index.py) | UN-00-06-00-320-001 tested exact L2 with synthetic vectors. That does not verify Basic Memory's cosine/chunk/filter behavior or semantic usefulness. |
| Search-only indexing | [`bm reindex --search` passes `embeddings=False` for project indexing.](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/cli/commands/db.py) | The explicit path skips embedding work; an end-to-end PostgreSQL no-inference lifecycle remains untested. |
| Updates | [Local indexing commits moves, deletions and file batches incrementally.](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/index/local_project.py#L951-L1015) | UN-00-06-00-320-001's single transaction does not establish atomic whole-project publication through Basic Memory. |

The [SQLite fit](../../docs/evaluations/basic-memory-fit-test.md), [stdio](../../docs/evaluations/basic-memory-stdio.md), [stable-ID](../../docs/evaluations/basic-memory-stable-id.md) and [comparison](../../docs/evaluations/basic-memory-retrieval-results.md) retain their original limits. Basic Memory was not used in [UN-00-06-00-320-001](UN-00-06-00-320-001-postgres-pgvector.md); its fixture constraints and rollback guarantees cannot be attributed to Basic Memory. Native search/manual verification remain the pilot, Stage 0 stays partial and the earlier no-retrieval failure remains unresolved.

## Reader switching: findings, not a new requirement

The bounded inspection also checked project registration, status and selection. Registration supports `--no-wait`; the ordinary project-add/index path can include embeddings, so it is not the default for a future no-model test. A separate explicit `reindex --search` path is the candidate. [Project CLI source.](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/cli/commands/project.py)

Status reports file, relation and embedding readiness separately. Overall idle requires all stages; a text-only index may have pending embeddings. The counts are unlocked observations, and “indexed” can mean any indexed content exists. Neither a nonempty result nor overall project existence proves that all intended notes are indexed. [Readiness service](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/services/project_readiness.py); [status route](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/api/v2/routers/project_router.py).

An explicit project parameter and `BASIC_MEMORY_MCP_PROJECT` constraint exist; the environment constraint wins over explicit/default selection. Default and active-project resolution can be cached. Changing a default therefore is not evidence that existing readers switched together. [Project resolution source.](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/mcp/project_context.py#L138-L190)

No atomic Git-revision activation interface was found in these inspected paths. If a future task needs coordinated revision visibility, a separately evaluated candidate is to stage a distinct project, finish and verify the relevant indexing stages and source manifest, then start a fresh reader pinned to it while retaining the old project for rollback. Project selection is not an authorization boundary; unrestricted cross-project reads would need separate handling. This is untested and not a reason to build a router/adapter now.

For the current notes-only flow, use per-note provenance and explicit freshness checks. Whole-repository cutover is not required for this documentation step or the native pilot. Existing future service snapshot-consistency acceptance criteria remain unfulfilled; do not silently claim that per-note verification satisfies them.

## Next decision

Review this ownership boundary and the supported-interface gaps before authorizing further integration. If a later runtime test is selected, keep it to supported text-only indexing/read paths and note provenance; separately resolve PostgreSQL startup/no-inference behavior. No synthetic-vector import API, internal-table writes, custom adapter, automatic switch or new runtime test is authorized here. Claude testing remains deferred.
