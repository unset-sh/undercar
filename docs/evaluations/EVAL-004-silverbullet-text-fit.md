---
id: EVAL-004
kind: evaluation
title: SilverBullet source review and proposed text-only fit test
status: proposed
scope: unset-sh/undercar
related: [EVAL-002, EVAL-003, DSG-001]
---

# SilverBullet source review and proposed text-only fit test

Source findings only; the fit test below has not run and requires separate authorization. No implementation, package installation, model call/download or deployment. Native search/manual Git verification remain the pilot, Stage 0 stays partial and the earlier no-retrieval failure remains unresolved.

## Reviewed source and findings

SilverBullet 3.0.1, commit `1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d`. Reviewed selected release documentation and Rust source; no upstream tests were executed. The server is [MIT licensed](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/LICENSE.md). Prefer supported service interfaces, not extracting unpublished workspace crates or maintaining a fork.

| Area | Source evidence | Limit |
| --- | --- | --- |
| Markdown access | File HTTP API reads full content; content-hash ETags and conditional writes are documented. | Current disk content is not necessarily committed content; YAML/byte preservation still needs a fixture. |
| Git history | Unmanaged revisions read an existing repository without committing. Historical file reads accept a full 40-character commit hash. | Managed automatic commits/sync are not our approval mechanism. Do not enable them for the trial. |
| Text search | Server HTTP status/query endpoints support words/phrase modes without the browser Runtime API. Results include page, line, heading and excerpt. | No indexed Git commit is returned. Search response positions alone cannot prove revision provenance. |
| Automatic refresh | Full-text indexing starts/catches up in the background and follows filesystem events; the event bridge requests a rescan after missed events. | Follows live disk state, including uncommitted changes. This is not approved-commit ingestion or an atomic revision switch. |
| Readiness | Status reports ready/progress; query responses can report partial results. X-Await-Index requests catch-up and returns an index-status header. | Neither readiness nor catch-up certifies a Git revision; inspect actual response status and verify sources manually. |
| Text-only configuration | Server SearchConfig defaults to no model; startup creates/prefetches a semantic service only when a model is selected. The full-text backend is available without that service. | Build-time semantic support is enabled by default, but that is not runtime activation. Per-space semantic opt-out alone does not prevent server-level model prefetch. No runtime no-inference guarantee has been tested. |
| Independent hosting | Local accounts are supported; the server can run on our own infrastructure. The optional outbound update check defaults on and supports `SB_UPDATE_CHECK=0`. | Require no vendor account, hosted service or external identity provider for this fixture. Runtime independence still needs testing. |
| Coverage | Released search documentation limits indexed Markdown pages to 1 MiB and excludes attachments/bundled library pages. | A ready index is not evidence that every input was indexed; keep fixture notes comfortably within supported limits. |

Pinned sources: [local authentication](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Administration/Server/Authentication.md), [server configuration and update-check opt-out](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Administration/Server/Configuration.md), [HTTP API](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Integrations/HTTP%20API.md), [revisions](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Features/Revisions.md), [search behavior](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Features/Search.md), [configuration](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server/src/multi/server_config.rs), [engine/startup](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server/src/search.rs), [change events](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server/src/search/events.rs), [result types](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server-search/src/types.rs).

## Comparison with Basic Memory

[EVAL-003](EVAL-003-basic-memory-postgres-fit.md) demonstrated Basic Memory 1.1.0's small PostgreSQL text-only CLI lifecycle, including metadata filters, revision changes and manually supplied provenance in derived copies. SilverBullet has source evidence only. Its Rust server, native Git-history reads and full-text HTTP interface may reduce integration work, but do not establish superior performance, retrieval quality or lower total maintenance.

Both need an approved-source boundary and manual provenance verification. Basic Memory may add metadata to derived copies; SilverBullet searches the live space rather than a selected commit. Neither inspected interface proves automatic authored-ID uniqueness, canonical supersession semantics or atomic publication. Keep Basic Memory's existing evidence as the baseline; do not rerun it or build a competing Rust index for this comparison.

## Proposed bounded fit test

**Question:** Can supported SilverBullet interfaces index a disposable Git-backed space automatically, provide useful text results and exact historical Markdown, without modifying canonical notes or activating models?

**Budget:** 30 minutes from preparation through cleanup; reserve the final five minutes for cleanup. One pinned SilverBullet server, one synthetic space, one HTTP client and two approved fixture commits. No AI client/model sessions, browser runtime, PostgreSQL, MCP rollout or persistent service. Identify a matching release artifact and immutable digest before startup; if unavailable, stop rather than build or patch upstream. A later execution authorization must cover package/image acquisition; model acquisition remains excluded.

**Isolation:** use temporary Git notes, a separate disposable checkout/space, separate data/index/cache folders and temporary credentials. No real repositories, production configuration, host credentials or global config changes. Keep the canonical fixture separate; record hashes and Git status before/after. Runtime stays in an isolated network with no external egress or published ports; use a trial-owned client in that network. Use local server accounts with temporary credentials and supported read-only access for retrieval; require no vendor account, hosted service or external identity provider. Set `SB_UPDATE_CHECK=0` explicitly. Use unmanaged revisions and no remote Git sync. Keep the server model unset, no existing model cache and no Chrome/browser runtime. Record configuration and observation limitations; blocked egress alone does not prove no local inference.

1. Prepare three small Markdown/YAML notes: two current findings and one superseded finding, with explicit IDs, related/supersedes references and distinctive search terms. Record full commit/path/hash and expected text independently with native Git. Use the same logical cases as EVAL-003; do not claim new fixture commits match its removed temporary repository.
2. Register the disposable Git space through supported configuration. Confirm local authentication and the file/history/search operations work with external egress blocked; record any attempted external connections and their observation limits. Capture startup status, model selection and readiness, then words/phrase queries and full Markdown reads. Verify authored fields/links and source bytes manually; search must not be assumed to filter current/superseded YAML states automatically.
3. With writes paused, compare each result to its declared Git source, including line location. Fetch one historical note through the revision API and compare it byte-for-byte with Git. Request an invalid commit/path as a negative control. Search results themselves do not supply the Git commit; record that limitation.
4. Move the disposable checkout to the second approved fixture commit, which renames one note, edits another and deletes the superseded note. Observe automatic catch-up without a custom indexer. Capture partial/ready states and repeat the relevant queries/reads; old terms and deleted notes must disappear when complete. Do not claim readers saw an atomic switch during checkout/indexing.
5. Optionally, within the same budget, introduce one distinctive uncommitted marker only in the disposable space. Check whether it enters results, then discard it and await catch-up. This diagnoses the known disk-versus-commit boundary; finding the marker is not an index failure or permission to ingest uncommitted project work.
6. Stop the server and remove trial runtime, credentials, notes, indexes and caches; retain only a sanitized result summary and bounded evidence. Do not prune shared images. Record duration, artifact/configuration pins and cleanup outcome.

**Stop conditions:** setup needs a patch, custom adapter, private/internal database writes, browser runtime, a model/download, a vendor account/service, external runtime access, or exceeds the budget. Supported configuration corrections are allowed only within the proposed budget and must be recorded. Do not silently broaden scope to finish.

**Decision:** a pass supports only this small HTTP text/history fixture. Manual Git verification and a separately controlled committed checkout remain necessary; multi-agent writes, automatic provenance, continuous approved-commit publication, auth/client compatibility, semantic quality and production operation remain unproven. If supported interfaces suffice, consider thin integration or an upstream contribution next; if not, record the gap before deciding whether any custom code is justified. No engine adoption or implementation follows automatically.
