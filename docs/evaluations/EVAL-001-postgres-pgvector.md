---
id: EVAL-001
kind: evaluation
title: PostgreSQL and pgvector experiment
status: proposed
scope: unset-sh/undercar
---

# PostgreSQL and pgvector experiment outline

Status: scoped, not executed. This is a disposable storage experiment, not engine selection or service implementation. Execution requires a separate request.

## Question and existing evidence

Can PostgreSQL store a small Git-backed document snapshot, retrieve filtered text/vector candidates and replace that snapshot without losing source provenance? Test database mechanics before considering an integration.

| Existing evidence | What this experiment adds or leaves open |
| --- | --- |
| [Basic Memory research](basic-memory-research.md) identified reuse candidates and supported search-only paths at version 1.1.0. | PostgreSQL primitives only; no Basic Memory PostgreSQL compatibility claim or new version evaluation. |
| [SQLite fit](basic-memory-fit-test.md) and [stdio](basic-memory-stdio.md) trials preserved canonical Git sources using derived copies and constrained configuration. | Preserve that source boundary. No client, MCP, Basic Memory rerun or shared runtime here. |
| [Stable-ID trial](basic-memory-stable-id.md) preserved metadata across a rename, but duplicate IDs and false provenance required manual checks. | Exercise scoped uniqueness in the fixture and manually verify Git citations. This does not add those guarantees to Basic Memory. |
| [Retrieval comparison](basic-memory-retrieval-results.md) supported native search for the small local pilot, with incomplete/deviating Basic Memory runs. | No head-to-head comparison or semantic quality claim. Native search and manual verification remain the pilot. |

Basic Memory remains an unselected reuse candidate. A passing SQL fixture cannot justify building a competing parser, retrieval service or adapter. Before integration, decide whether supported Basic Memory interfaces meet the required outcomes; retain or contribute missing capabilities where practical.

## Disposable boundary

- Propose **45 minutes total**, including setup and cleanup; reserve the last 10 minutes for cleanup/reporting. Stop rather than extending scope to make it pass.
- At execution preflight, record a compatible PostgreSQL/pgvector pair, exact container image digest and platform. Verify actual server/extension versions after startup. No floating tags; pins remain undecided until that preflight.
- Use an already available local container runtime and a uniquely named container with bounded memory/CPU, ephemeral owned storage, no published host port and no runtime network. Verify the selected context is local. Do not start a daemon, change global configuration or use the homelab to unblock setup.
- Image acquisition, if needed, is explicit in execution scope; use no inherited application credentials, host socket mount or production configuration. Feed fixture bytes through the container's local command interface; do not mount the canonical repository writable.
- Only small SQL/fixture files in an owned temporary directory. No persistent services, API/MCP endpoint, adapter, general ingestion framework, watcher, model call, embedding download or production migration.
- Remove only experiment-owned containers/storage/files, including on failure. Record cleanup verification and any residue; never prune shared images, volumes or caches.

## Sources and fixture

Reuse the five public documents at Undercar commit `54e160fb8123df7afec7051318d94b33c7967095`, listed in the [comparison outline](basic-memory-retrieval-outline.md). Extract exact Git bytes read-only and record their hashes. This old snapshot is a test corpus, not current project status.

Add a tiny temporary Git repository with two committed revisions: a renamed finding with a stable ID, an edited finding and a deleted finding. Include current/superseded fixtures and a second repository scope. Keep expected results explicit; do not add synthetic headers to canonical Undercar files. Record Git repository identity, full commit, path, content hash and inclusive citation lines; verify targets manually using Git. A checksum proves bytes, not the truth of a finding.

Use manually assigned three-dimensional vectors with known distances. They represent test numbers, not document meaning. A small fixture table may hold source identity, optional record ID/status, document text and vector; this is not a production schema or new record format. Carry explicit reviewed status from fixtures, never infer it from similarity. Record IDs are unique within a repository and published snapshot; history may contain prior versions.

## Checks and expected outcomes

| Check | Expected evidence |
| --- | --- |
| Source preservation and citations | Canonical hashes unchanged; every returned citation resolves to the exact Git bytes/lines. Deliberately wrong provenance is detected by manual verification, not silently trusted. |
| Exact identity and filters | Lookup returns the intended repository-scoped ID; another repo may reuse it. A duplicate within the same snapshot is rejected. Explicit current-only queries exclude superseded fixtures. Filters are correctness checks, not proof of an authorization system. |
| Text search | Known literal lookup and full-text queries return the declared fixture matches. Keep literal identity separate from linguistic matching; pin the text-search configuration. |
| Vector search | Exact L2 distances and top-k order match hand-calculated results, including repository/status filters and deterministic ID tie-breaking. Include a nearest excluded row to catch filtering after LIMIT. |
| Revision replacement | Renamed ID resolves to its new path, edited bytes/citation update and deleted content disappears from the current snapshot. Old citations remain manually resolvable in Git. |
| Failed publication | Force a failure inside the replacement transaction: rollback leaves the previous complete fixture snapshot queryable. This tests the transaction, not a production indexer or concurrent-reader guarantee. |

PostgreSQL supplies linguistic full-text matching through its text-search facilities; it is distinct from literal matching. See [PostgreSQL text-search documentation](https://www.postgresql.org/docs/current/textsearch-intro.html). pgvector supports exact nearest-neighbor queries and L2 distance with `<->`; start there without HNSW or IVFFlat. See [pgvector documentation](https://github.com/pgvector/pgvector). Recheck documentation against the chosen runtime pins before execution.

Keep text and vector results separate. Hybrid ranking, real embeddings, semantic usefulness, performance tuning, access enforcement, cross-client behavior and Basic Memory PostgreSQL support remain untested.

## Stop and report

Stop if setup exceeds the budget, requires patches/adapters, new infrastructure, model access or changes to canonical files. A blocked preflight is a valid result. Do not bypass a failed citation or isolation check to claim success.

Record exact versions/digest, Git pins, fixture SQL and expected/observed results, failed or skipped checks, elapsed time and cleanup evidence in one compact report. Keep reusable evidence in Git, never database dumps or generated vectors as new project records. A pass permits proposing the next integration question only; it does not complete milestones 2–3 or replace the local pilot. Stage 0 stays partial, Claude testing stays deferred and the earlier no-retrieval failure stays unresolved.
