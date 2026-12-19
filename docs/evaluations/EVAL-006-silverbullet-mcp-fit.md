---
id: EVAL-006
kind: evaluation
title: SilverBullet MCP setup result and authentication preflight
status: proposed
scope: unset-sh/undercar
related: [EVAL-005, DSG-001]
---

# SilverBullet MCP setup result and authentication preflight

**Outcome: setup incomplete; MCP compatibility remains unverified.** The authorized attempt followed [PR #36](https://github.com/unset-sh/undercar/pull/36), merged as `06ebf12fa076f14a09f6165a80a4ebec8dcd9ca0`. Setup began December 19, 2026 at 00:53:24 UTC and stopped at 00:58:05 UTC, before its five-minute limit; cleanup followed within the overall budget. The original read/write scope below remains uncompleted. No new execution is authorized by this record.

## Setup-only observations

- SilverBullet's supported setup/account APIs returned 200 and provisioned a separate non-admin writer. Native MCP was enabled only on the disposable server, exposed at loopback port 16300; Runtime API, semantic search, shell, Git sync and update checks remained disabled. Reused the original SilverBullet 3.0.1 image pin below.
- Host Node 25.9.0 was unsupported by Inspector. Acquired native Node 26.12.1; archive SHA-256 `1901d539912c02afa10d1cc126943a8855a7eedebe830119463470db5e6c59e8` matched the publisher checksum list. Also acquired but did not run Node image `sha256:88e480776c6149ff1d098cd304f44bf18057fb5d284a3329b78162d29821e28c`.
- Inspector 2.20.0 installed in temporary storage, lifecycle scripts disabled, package integrity `sha512-W2RnkdpvZ+24DNKp8W2mR/pMSBhysDuy6XF/1WINLlnNtNmYow/81lrCPGQ2ACDUmxFvnI64XKQt5qR42OwO4g==`. Its web UI loaded with the fixture server **Disconnected**. Inspector API authentication stayed enabled, secret storage was explicitly memory-only and configuration paths were temporary.
- Corrected an unsupported combination of `--catalog` and an ad-hoc server URL by omitting `--catalog`. The resulting read-only session concerned the Inspector server list, not SilverBullet's writer permissions. Archive extraction, browser startup/debugging availability, an incorrect alternate browser path and UI-inspection script syntax also consumed setup time. Existing Chromium 148.0.7778.96 eventually loaded Inspector in a disposable profile.
- Writer OAuth consent was **not reached**. No authenticated MCP session, initialization, tool discovery, read/search, write/conflict case or new Git commit completed. These setup issues do not establish a SilverBullet authentication or engine defect. No fallback HTTP operation counted as an MCP result.

Before cleanup, independent native Git checks found HEAD `56680070ec2546f043cd2a13c96f8b131330fa65`, exactly one commit and clean status. Initial `alpha.md` bytes matched expected content; `beta.md` was absent. This verifies an unchanged fixture, not MCP correctness. The fixture has since been deleted, so this records checks performed before cleanup rather than a fresh re-verification.

Removed both containers/network, trial UI/controller processes and identified descendants, credentials, Git fixture, indexes, browser profile, temporary runtime/package/cache and Inspector state. Separate checks found no trial listeners on 16300, 16274, 16275, 16278 or 19222; known browser crash-report helpers exited. Shared Docker images were retained. Chromium referenced its standard host crash-report location; unrelated/shared files were not deleted. This was not a complete browser-metadata or network audit. No application patches, model calls or persistent services.

## Proposed supported authentication preflight

A separate **15-minute maximum**, including acquisition/setup and three minutes reserved for cleanup. One attempt with one pinned Inspector web session, one disposable SilverBullet server/space, one non-admin local writer and one committed synthetic note. No note read/search/write suite, engine extraction or model. This isolates the connection uncertainty instead of repeating EVAL-005. Execution requires separate authorization.

1. Reuse the server and Inspector pins from this record and a compatible pinned Node runtime. Record checksums before use. Use the supported ad-hoc server launch without `--catalog`, explicit temporary configuration paths and memory-only secret storage. Check the pinned documented connection action before launching; do not spend the run building another automation framework. Include package acquisition and browser readiness in the time limit.
2. Record the note's commit/path/expected bytes with native Git. Provision through supported APIs; enable only native MCP. Use loopback-only listeners and disposable browser state, with Inspector authentication on. Keep all model/runtime/shell/sync features off. If isolation or supported browser automation cannot be established, stop rather than changing a normal browser profile or exposing the service.
3. Use Inspector's supported Connect/OAuth flow, sign in as the writer and consent to this space only. Record where it stops: UI action, discovery, login, consent, callback/token exchange or MCP initialization. Capture sanitized status/error evidence without tokens, passwords or authorization codes. No direct token-store edits, borrowed admin session, custom OAuth implementation or authentication removal.
4. If connected, initialize and list tools; call only `help` if needed to confirm this space and runtime-disabled state. A loaded web page or HTTP 200 alone is not success. Do not run the deferred note operations. Check that Git HEAD/status and note bytes remain unchanged.
5. Revoke the disposable connection where supported, stop/remove trial processes, containers, network, listeners and all owned configuration/credentials/browser/fixture data. Verify cleanup. Report the exact reached stage and limits, even if connection never completes.

Pass means supported writer consent, authenticated initialization/discovery, unchanged Git fixture and cleanup within budget. This does not establish MCP note correctness, revocation semantics, broad authorization isolation or any coding client's compatibility. Stop for patches, adapters, model calls/downloads, privilege widening, unsupported auth, external service dependency or the deadline. A preflight pass only supports deciding whether to resume the already-scoped read/write cases under fresh authorization.

## Reuse and authentication alternatives

Do not infer that engine extraction is needed from this setup-only outcome. The pinned [workspace](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/Cargo.toml) separates search, common, space-tool and MCP crates. However, [server-search](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server-search/Cargo.toml) is `publish = false`, depends on a sibling crate and enables semantic features by default. This is a reuse candidate, not evidence of a supported standalone SDK or tested text-only extraction. Compare supported interfaces, upstream cooperation and lower-level crates before taking ownership of a fork; no extraction, rebuild or engine selection now.

A future local-only Undercar process could avoid separate login by using an appropriate supported stdio transport and local process permissions. That is a design option, not a claim that this SilverBullet server offers stdio or permission to disable its HTTP authentication. Preserve separate revocable credentials for the shared VM direction. Do not patch authentication out to make this preflight pass; any alternative transport needs its own supported-interface review.

Native search/manual Git verification remain the pilot, Stage 0 stays partial and the earlier no-retrieval failure unresolved. EVAL-005's HTTP pass remains fixture-specific, and uncommitted indexing remains a limitation. No services are started by this documentation update.

## Original uncompleted read/write scope

### Boundary

Twenty minutes total, including acquisition/setup and cleanup: at most five minutes to establish the connection, ten for checks, and reserve the final five for cleanup. One disposable SilverBullet server, one space, one local non-admin writer, one deterministic MCP Inspector session and two synthetic Markdown/YAML notes in a temporary Git repository. Stop and record an incomplete result if setup consumes its budget; do not expand the run.

Reuse EVAL-005's SilverBullet 3.0.1 image digest and source pin. Proposed client: `@modelcontextprotocol/inspector@2.20.0`, source `635d44578c626287ecc31344199f28aaa1372c36`, using its web interface for supported local OAuth consent and direct tool calls. This is a proposed compatible client, not a tested pairing. Record the actual package integrity and compatible Node runtime/image pin before execution; use a disposable install, no floating `latest`, host keychain or global client configuration. Package/image acquisition may occur only in the separately authorized setup; no model acquisition or inference.

References: pinned Inspector [README](https://github.com/modelcontextprotocol/inspector/blob/635d44578c626287ecc31344199f28aaa1372c36/README.md) and [secret-storage guidance](https://github.com/modelcontextprotocol/inspector/blob/635d44578c626287ecc31344199f28aaa1372c36/docs/secret-storage.md), plus pinned SilverBullet [MCP interface](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Integrations/MCP.md). Inspector supports direct tool testing; isolate its configuration, OAuth state and secret storage within the disposable environment using supported settings. Do not inherit normal client profiles or credentials.

Enable native MCP only on the disposable server, via supported configuration; keep Runtime API, semantic search, shell, remote Git sync and update checks disabled. Use unmanaged revisions and the same bounded, read-only container roots and writable fixture mount as EVAL-005. A temporary administrator only provisions the writer/space and enables MCP. Authenticate and consent as the writer for this one space; no admin MCP session, direct token-store edits or auth bypass.

Unlike the earlier HTTP-only trial, supported browser consent may require temporary loopback-only listeners for SilverBullet and Inspector. Explicitly bind them to 127.0.0.1, keep Inspector's own authentication enabled, use disposable browser state, and record the exact local topology. No LAN/public exposure, vendor service or external runtime connection. This browser is for local consent/Inspector only, not SilverBullet's disabled browser Runtime API. If supported OAuth cannot work within these isolation conditions, stop; no tunnel, new identity service or custom OAuth implementation.

### Small sequence

1. Commit the initial note with native Git; record its full commit, path and independent expected bytes. Confirm full-text/model-null configuration. Connect Inspector to `/.mcp`, complete supported writer consent, initialize, list tools and call `help`. Record protocol/client versions and the selected space. Do not load every advertised skill or call runtime tools.
2. Call plain `read` and words-mode `search` on a unique initial marker. Verify returned Markdown, authored metadata and search excerpt against the fixture and native `git show`. Retain the opaque content revision from plain `read`; it is not a Git commit. Use discovered schemas, not guessed argument names or parsed prose where structured results are available.
3. Through `write`, create the second note without `ifRevision`, then repeat creation with different bytes and require rejection. Replace the initial note using its returned `ifRevision`; attempt a different replacement with the stale revision and require rejection. Independently inspect disk bytes after each operation. Inspect MCP tool errors (`isError`/structured result) as well as transport success: HTTP 200 alone is not a successful write. Keep `edit`, rendered reads, Lua and screenshots outside this small scope.
4. Confirm HEAD is unchanged, only the two intended paths differ and the new draft marker is searchable. Record uncommitted visibility honestly. Pause API writes, inspect exact expected bytes/diff, stage only the two paths and make one explicit native-Git commit. Verify clean status, no unexpected extra commit and the original commit's unchanged bytes. Use no server shell, managed auto-commit or remote push.
5. Repeat plain MCP reads and text searches, comparing content/excerpts to the new commit manually. Preserve authored IDs, status and links. Do not infer commit-pinned indexing from search readiness or a content revision. EVAL-005 already covers HTTP history; this run need not repeat its history API suite or claim an MCP history tool exists.
6. Revoke the disposable connection where supported, stop all trial processes, remove containers/networks/listeners, and delete fixture Git data, indexes, browser state, credentials and Inspector config/OAuth/secrets. Confirm no trial process/listener remains; retain only sanitized pins, outcomes, Git comparisons, corrections and cleanup evidence. Do not prune shared images.

### Acceptance and stop conditions

A pass requires supported writer authentication, MCP discovery/plain reads/text search, exact create/replace behavior, duplicate/stale rejection with bytes preserved, unchanged precommit HEAD, one explicit Git commit, correct postcommit content and cleanup. Auth/setup, tool behavior and Git verification are separate outcomes; unmet or skipped cases remain explicit. No tool-call-count score.

Stop for patches, a custom adapter, undocumented auth manipulation, elevated writer permissions, model calls/downloads, vendor dependency, unexpected runtime enablement, non-loopback exposure or the time limit. A supported configuration correction can be recorded within budget; do not silently substitute the HTTP API for a failed MCP operation. No agent/client rollout, server implementation or persistent service.

Even a full fixture pass leaves uncommitted indexing intact. Manual Git verification remains the pilot boundary; Stage 0 stays partial and the earlier no-retrieval failure unresolved. No automatic Git approval, broad permission/concurrency assurance, cross-client compatibility, engine adoption or production readiness follows. Review results before choosing any next implementation or trial.
