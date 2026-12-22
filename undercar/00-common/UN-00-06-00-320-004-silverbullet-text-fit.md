---
id: 01a28b43-e7c8-7972-835d-378f880796f8
ata: UN-00-06-00-320-004
title: SilverBullet text-only fit-test results
status: proposed
scope: unset-sh/undercar
related: [UN-00-06-00-320-002, UN-00-06-00-320-003, UN-00-06-00-040-001]
---

# SilverBullet text-only fit-test results

Partial fit recorded for review. The [authorized scope](https://github.com/unset-sh/undercar/blob/a7be551219daa94eb290ca0ed972e34b6407b9ba/docs/evaluations/EVAL-004-silverbullet-text-fit.md) was merged in PR #31 before execution. Local authentication, text-only search, full Markdown reads and automatic refresh passed the small fixture. Historical retrieval was blocked by the trial's read-only permissions. No application patch, adapter, model call/download or persistent deployment.

Ran 2026-12-18 22:32:18–22:37:59 UTC, about 5 minutes 42 seconds including artifact acquisition, preparation and cleanup, within the 30-minute ceiling. Native search/manual Git verification remain the pilot, Stage 0 stays partial and the earlier no-retrieval failure remains unresolved.

## Versions and isolation

- SilverBullet 3.0.1 image: `ghcr.io/silverbulletmd/silverbullet@sha256:c6604f0daef79a842bbee366abb843f88723c4b0504549078da56778a9d854b4`. Image source label matched reviewed commit `1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d`; not a reproducible-build audit. Server remains MIT licensed.
- Cached HTTP client image: `python@sha256:3f9c7f75b916e8279e24136d7a57769aba9e193715be52570417698c52d6eed0`; standard-library HTTP only, no packages installed.
- Docker desktop-linux 29.10.1; dedicated internal network, no published ports, host credentials or Docker socket mounts. Read-only container roots; server limited to 2 CPUs/1 GiB/128 PIDs, client 256 MiB/64 PIDs. Disposable space mounted read-only in server; only the host advanced its checkout. Canonical temporary Git fixture stayed separate.
- Temporary local administrator account, with space `readOnly=true` and anonymous access `none`. Unmanaged revisions, Git sync off. Server `runtimeApi=false`, MCP off, no model selected; space `semanticSearch=false`, `SB_UPDATE_CHECK=0`. No vendor account or external identity provider.
- Official image includes Chrome binaries, and discovery was logged. Runtime API stayed disabled; no browser runtime was requested or observed. Final process snapshot showed only SilverBullet.

## Results

Three Markdown/YAML notes represented two current findings and one superseded finding. Initial Git commit `3397b37405e2e3e8f6cc8e1be8df85a6a4e50c9d`; second commit `3a9b75e06addb278abb83033ed04f2ba05e930d1` renamed alpha, changed Maple to Birch and deleted the superseded note. These were new synthetic commits, not UN-00-06-00-320-003's temporary repository.

| Check | Observed result and limit |
| --- | --- |
| Independent operation | Local account setup/login and file/search requests succeeded on the isolated network. No vendor account or hosted service used; this proves only the exercised operations. |
| Text-only search | Status reported `fulltext`, `model=null`, words/phrase modes, related=false and ready=true. Observed result sets had partial=false. No atomic or mixed-revision reader test. |
| Source preservation | Five full-note reads matched native `git show` bytes/hashes, retaining IDs, states and links. Agent manually inspected initial and renamed Alpha and verified returned line 8/excerpt. Canonical and disposable Git checkouts were clean before cleanup. |
| Automatic refresh | Rename/edit/delete appeared without a custom indexer. Cedar followed the rename; Birch replaced Maple; deleted content disappeared and old paths returned 404. |
| Record semantics | Superseded Juniper remained searchable until deletion. Text indexing does not itself enforce current/superseded state, canonical links or authored-ID uniqueness. |
| History permissions | History list and valid historical content returned 403. Pinned router requires Write for history reads. Did not elevate access; historical retrieval remains untested under write-capable access. Invalid history controls also returned 403, so invalid-target rejection was not tested. Native Git supplied historical verification separately. |
| Access controls | Write negative control returned 403; anonymous search received no private results. This is not a comprehensive authorization review. |
| Uncommitted content | A disposable uncommitted marker became searchable, then disappeared after discard. Confirms live-disk indexing, not approved-commit ingestion. |
| ETags | Actual responses used `sha256-typed`, differing from the documented raw-body `sha256` form. Kept ETags opaque and verified bytes against Git independently; conditional-write behavior was not tested. |

## Corrections and observation limits

A data folder containing only pre-created `server.json` entered legacy migration mode; adding empty `spaces.json` while stopped selected supported local-account setup. An initial harness ETag assertion failed; header-name normalization did not resolve it because the actual validator format differed. Retained that discrepancy and corrected the harness to use independent Git verification. Neither correction patched SilverBullet.

No model calls/downloads were requested or observed; model storage was empty. Evidence includes supported configuration, source behavior, API status, logs, filesystem inspection and a final process snapshot. It is not continuous syscall/model instrumentation or a complete outbound-attempt trace. Docker internal-network settings were verified; blocked egress alone does not prove absence of local inference. Server-model selection must remain unset for this text-only boundary: per-space semantic opt-out alone does not prevent server-level prefetch.

## Sources and reuse comparison

Pinned sources: [local authentication](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Administration/Server/Authentication.md), [server configuration and update-check opt-out](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Administration/Server/Configuration.md), [HTTP API](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Integrations/HTTP%20API.md), [revisions](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Features/Revisions.md), [search behavior](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Features/Search.md), [configuration](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server/src/multi/server_config.rs), [engine/startup](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server/src/search.rs), [change events](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server/src/search/events.rs), [result types](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server-search/src/types.rs).

Additional pinned evidence: [history permission routing](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server/src/router.rs). The source review and fixture support reuse through service interfaces, not extraction of private workspace crates or a fork.

[UN-00-06-00-320-003](UN-00-06-00-320-003-basic-memory-postgres-fit.md) retains Basic Memory's narrow PostgreSQL CLI pass, metadata-filter evidence and manually supplied source provenance. SilverBullet now has a narrow HTTP text/indexing pass with a history-permission limitation. The fixtures and interfaces differ: this is not a performance, token or retrieval-quality benchmark. Both still need an approved-source boundary and manual verification; neither result proves automatic provenance or complete service readiness. Do not rerun Basic Memory or build both engines in parallel merely to equalize feature lists.

## Cleanup and next decision

Removed both containers, the dedicated network, temporary Git repositories, data/index/cache directories, credentials and session cookies. Confirmed no trial containers/network remained. Shared image caches were retained without pruning. Sanitized evidence remains in a trial-owned temporary directory; this record is the maintained summary, not a reproducible harness. The synthetic Git commits above no longer resolve locally after cleanup.

Alex clarified after the trial that agents need write-capable access for their knowledge workflows, not a permanently read-only integration. Treat note creation/editing and history access as intended capabilities; do not retroactively describe them as tested. Prefer a dedicated local account with supported access to the intended space. Permissions for a workflow do not automatically enable unrelated server administration, shell/browser execution, remote Git sync or model use; the current no-implementation/no-model boundary remains.

The proposed follow-up is now scoped in [UN-00-06-00-320-005](UN-00-06-00-320-005-silverbullet-write-fit.md): one local writer, supported create/edit and conditional writes, history reads and one explicit native-Git commit. It has not run. Unmanaged mode does not create commits, and editor auto-commits are not approval. Keep draft/uncommitted search results distinct from verified committed knowledge; changing account permissions does not solve live-disk indexing. Manual Git verification remains required. No new runtime test, engine adoption, implementation or persistent service is authorized by this results update.
