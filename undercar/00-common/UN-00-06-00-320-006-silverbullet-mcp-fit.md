---
id: 01a28bc9-c938-7cf8-b73c-aebd3fb1554c
ata: UN-00-06-00-320-006
title: SilverBullet MCP authentication and text retrieval results
status: proposed
scope: unset-sh/undercar
related: [UN-00-06-00-320-005, UN-00-06-00-040-001]
---

# SilverBullet MCP authentication and text retrieval results

**Text retrieval passed on one disposable fixture with manual interpretation and Git verification.** Both searches returned the uncommitted draft first. Search order alone could not establish the accepted decision or whether the notes answered the question. Automated answer quality remains untested.

## Initial setup attempt

**Initial outcome: setup incomplete.** The authorized attempt followed [PR #36](https://github.com/unset-sh/undercar/pull/36), merged as `06ebf12fa076f14a09f6165a80a4ebec8dcd9ca0`. Setup began December 19, 2026 at 00:53:24 UTC and stopped at 00:58:05 UTC, before its five-minute limit; cleanup followed within the overall budget. The original read/write scope below remains uncompleted. No new execution is authorized by this record.

## Setup-only observations

- SilverBullet's supported setup/account APIs returned 200 and provisioned a separate non-admin writer. Native MCP was enabled only on the disposable server, configured with a requested loopback binding on port 16300 (host reachability was not verified in this attempt); Runtime API, semantic search, shell, Git sync and update checks remained disabled. Reused the original SilverBullet 3.0.1 image pin below.
- Host Node 25.9.0 was unsupported by Inspector. Acquired native Node 26.12.1; archive SHA-256 `1901d539912c02afa10d1cc126943a8855a7eedebe830119463470db5e6c59e8` matched the publisher checksum list. Also acquired but did not run Node image `sha256:88e480776c6149ff1d098cd304f44bf18057fb5d284a3329b78162d29821e28c`.
- Inspector 2.20.0 installed in temporary storage, lifecycle scripts disabled, package integrity `sha512-W2RnkdpvZ+24DNKp8W2mR/pMSBhysDuy6XF/1WINLlnNtNmYow/81lrCPGQ2ACDUmxFvnI64XKQt5qR42OwO4g==`. Its web UI loaded with the fixture server **Disconnected**. Inspector API authentication stayed enabled, secret storage was explicitly memory-only and configuration paths were temporary.
- Corrected an unsupported combination of `--catalog` and an ad-hoc server URL by omitting `--catalog`. The resulting read-only session concerned the Inspector server list, not SilverBullet's writer permissions. Archive extraction, browser startup/debugging availability, an incorrect alternate browser path and UI-inspection script syntax also consumed setup time. Existing Chromium 148.0.7778.96 eventually loaded Inspector in a disposable profile.
- Writer OAuth consent was **not reached**. No authenticated MCP session, initialization, tool discovery, read/search, write/conflict case or new Git commit completed. These setup issues do not establish a SilverBullet authentication or engine defect. No fallback HTTP operation counted as an MCP result.

Before cleanup, independent native Git checks found HEAD `56680070ec2546f043cd2a13c96f8b131330fa65`, exactly one commit and clean status. Initial `alpha.md` bytes matched expected content; `beta.md` was absent. This verifies an unchanged fixture, not MCP correctness. The fixture has since been deleted, so this records checks performed before cleanup rather than a fresh re-verification.

Removed both containers/network, trial UI/controller processes and identified descendants, credentials, Git fixture, indexes, browser profile, temporary runtime/package/cache and Inspector state. Separate checks found no trial listeners on 16300, 16274, 16275, 16278 or 19222; known browser crash-report helpers exited. Shared Docker images were retained. Chromium referenced its standard host crash-report location; unrelated/shared files were not deleted. This was not a complete browser-metadata or network audit. No application patches, model calls or persistent services.

## Supported authentication attempt: transport blocked

Ran after [PR #37](https://github.com/unset-sh/undercar/pull/37) merged as `1a3f9f9940530d4bc1011913a1f580fd675de13d`. Started December 19, 2026 at 01:05:47 UTC; stopped at 01:08:37 UTC, with cleanup immediately afterward within the 15-minute limit. Reused the SilverBullet, Inspector and native Node pins above with fresh disposable state and a separate non-admin writer. No note operations, application patches or model calls.

The pinned Inspector UI uses a checkbox/switch for Connect. The earlier inspection looked for buttons and missed it; this attempt activated the actual supported control. Inspector then reported `fetch failed` on its initial POST to `http://127.0.0.1:16300/.mcp`. This is a harness-navigation correction followed by an observed transport failure, not evidence of an upstream authentication defect.

| Evidence | Observation |
| --- | --- |
| Requested Docker port binding | `3000/tcp` → `127.0.0.1:16300` in HostConfig. |
| Active published port | `NetworkSettings.Ports` contained `"3000/tcp": []`. |
| Host HTTP probe | Could not connect; curl status `000`. |
| Internal-network diagnostic GET | Reached `http://sb:3000/.mcp`, returned 405. Reachability only, not MCP initialization/authentication. |
| OAuth/MCP progress | Writer consent, callback/token exchange, authenticated initialization, tool discovery and help were not reached. |

The requested binding did not establish a usable host endpoint in this exact Docker Desktop/internal-network setup. This corrects the earlier wording that implied verified loopback exposure. The precise publishing cause remains unverified; do not generalize this to all internal Docker networks. No relay, global Docker change, broader network, auth removal or HTTP note fallback was used. Removing application authentication would not fix the observed inability to reach the server.

Before deletion, native Git verified HEAD `e8f2d7e9f43738020d6a2e32a660937abaffe4c7`, one commit and clean status. Initial `alpha.md` bytes matched expected content; `beta.md` was absent. Removed both containers/network, identified trial processes, credentials, browser state, Git/index data, temporary packages/runtime/cache and Inspector state. Separate checks found no trial containers/network or listeners on 16300, 16274, 16275, 16278 or 19222. Shared images and sanitized evidence were retained. No complete outbound-network or host browser-metadata audit; no persistent services. The deleted fixture cannot now be re-verified.

## Standard-bridge transport result

Ran after [PR #38](https://github.com/unset-sh/undercar/pull/38) merged as `9fb5e784b419e94821878eb762f614c8eb8d334b`, with explicit user acceptance of outbound-network capability for the test. Three short attempts used the same topology on December 19, 2026, 01:17:54–01:18:27 UTC, within the original 10-minute budget. Harness preparation preceded runtime. The first stopped on a transient post-restart connection reset; readiness handling was corrected to retry that condition within a bounded loop. The second reached the endpoints but stopped at an unsupported assertion that the login response contained product branding. Verification was corrected to use pinned-container identity and actual port mapping. These were harness corrections, not application patches. The first two attempts were cleaned up and remain incomplete; their final Git verification was not reached.

**Final fixture pass:** Docker Engine 29.10.1 and Docker Desktop CLI plugin 4.102.0 (not an independently verified Desktop application build). Reused the pinned SilverBullet 3.0.1 image above. The running image ID matched the pinned image. A dedicated standard user-defined bridge reported `Internal=false`; requested and active publishing both showed only `127.0.0.1:64316 -> 3000/tcp`.

| Check | Observed result |
| --- | --- |
| Unauthenticated host GET `/.mcp` | 405, `Allow: POST`; expected route reachable. |
| Unauthenticated host GET `/notes/.auth` | 200; not evidence of login or consent. |
| Probe isolation | Fresh client without setup cookies, proxy use or redirect following; no credentials sent in transport probes. |
| Native Git | HEAD `96ce9a637003f36a84d2495376148735373931c5`, one initial commit, clean status, exact expected note bytes and matching native `git show`. |
| Cleanup | All three attempts removed trial containers/networks and owned data; independent checks found no listeners on 64242, 64270 or 64316. Shared images retained. |

No Inspector/browser, OAuth, MCP tools, note API operations or extra note commit ran. Setup APIs provisioned a separate non-admin writer only. Runtime API, semantic search, shell, remote sync and update checks stayed off. No application patches, model calls or persistent services. The deleted final fixture cannot now be re-verified; retained results document the independent Git checks performed before cleanup.

The standard bridge resolves host reachability for this fixture, not the precise cause of prior internal-network behavior. As explicitly accepted, **outbound traffic is possible**; loopback publishing limits inbound access, not egress. No full outbound trace or broad network-access audit was collected. This is not equivalent to the original internal network's egress restriction. [Docker bridge](https://docs.docker.com/engine/network/drivers/bridge/) and [port publishing](https://docs.docker.com/engine/network/port-publishing/) documentation describe the underlying supported configuration.

## Authentication retry result

The [retry scoped in PR #39](https://github.com/unset-sh/undercar/blob/002feae47ebcb839a99ccc3392b68b793a84438a/docs/evaluations/EVAL-006-silverbullet-mcp-fit.md#proposed-authentication-retry-on-the-proven-topology) ran on December 19, 2026 from 01:26:24 to 01:30:51 UTC, within 15 minutes. SilverBullet 3.0.1 used the accepted standard bridge with active publishing on `127.0.0.1:16300`. Outbound access remained possible. Inspector 2.20.0 used temporary state and memory-only secrets.

- A local non-admin writer granted access only to the Fixture space. Two form submissions failed before browser-native text entry succeeded with the same credentials. No application patches were needed.
- Inspector showed Connected over Streamable HTTP with MCP `2025-11-25`, successful `initialize`, the `notifications/initialized` notification and successful `tools/list`. No tools were invoked, including help or note operations. No model calls ran.
- Before cleanup, native Git showed one commit at unchanged HEAD `e5064ec5a656be72cc47cb9f61ccbfb3f32d4e82` and clean status. The bytes of `alpha.md` matched the fixture and `beta.md` was absent. The deleted fixture cannot be rechecked.
- After confirming revocation, the writer profile showed no connected apps. Token reuse was untested. Cleanup removed trial processes, containers, network, credentials, browser and runtime state, fixture and index. No trial listeners remained. Shared images were retained.

This pass applies only to Inspector and this fixture. Client compatibility, permission isolation and the original write suite remain open.

## Text retrieval result

The [test scoped in PR #40](https://github.com/unset-sh/undercar/blob/397e7ec8e93b0a149a2321f230ed019afc11e91d/docs/evaluations/EVAL-006-silverbullet-mcp-fit.md#proposed-text-retrieval-test) ran on December 19, 2026 from about 02:05 through cleanup at 02:09:08 UTC, within 20 minutes. It reused SilverBullet 3.0.1, Inspector 2.20.0, Node 26.12.1 and MCP 2025-11-25 with a non-admin writer scoped to Fixture. The standard bridge allowed outbound traffic with loopback publishing. Setup required explicit HTTP transport and corrections to browser control selection.

Both native MCP searches returned the same three pages in order — `draft`, `old`, `current`. Each search reported complete results. The excerpts showed expiry values without decision status. Full MCP reads captured before Git verification supplied the statuses and supersession link.

| Search | Manually assessed answer | Evidence |
| --- | --- | --- |
| `chat exports` | The accepted expiry is **30 days**. | The accepted note explicitly supersedes the 90-day decision. The 7-day proposal was untracked. |
| `chat export size limit` | **Unsupported by these notes.** | Inspector confirmed the query. All three pages discussed expiry. None specified a size limit. |

Manual `git show` checks matched the complete committed reads at fixture revision `7201ec8782895066fe09273b43ee4b6cf5714c51`. At that revision, `current.md#L2-L6` records acceptance, 30 days and the link to the old note. `old.md#L2-L5` marks 90 days superseded. The tree excluded `draft.md`. HEAD, status (only `?? draft.md`) and all note bytes stayed unchanged. These citations record checks made before fixture deletion and cannot be reopened in Undercar.

The writer profile showed no connected apps after revocation. Token reuse was untested. Cleanup removed trial processes, containers, network, temporary state, credentials, Git fixture and index. Docker and listener checks were clear. Shared images remained. No MCP writes, HTTP note fallback, patches, adapters, model calls or persistent services.

The pass covers retrieval and manual interpretation on this fixture only. Automatic authority filtering, citation enforcement, generated answers and client compatibility remain unverified. The original write suite remains deferred.

## Manual authority check

Use the existing [reviewed source facts](../../docs/design.md#central-notes-and-automatic-indexing) and native Git. For each claim, start with what the question asks.

1. **Check relevance.** Read the full candidate in the requested project and scope. Require a passage that answers the specific question. Rank, matching words and recency only help find candidates.
2. **Check authority.** Verify the passage, explicit status and applicable supersession links at the approved Git revision. Cite the full commit, path and line range. A commit alone cannot establish approval. Use superseded decisions only for history and label drafts as proposals. For actual behavior, check the relevant code or test evidence separately from accepted intent.
3. **Report the boundary.** If the checked notes lack support, say so. If retrieval failed, the revision or scope cannot be verified, or applicable decisions conflict without a clear successor, report the uncertainty. Never silently substitute Git for a missing retrieval result.

### Manual review results

After [PR #41](https://github.com/unset-sh/undercar/pull/41), both cases passed in a desk review of the saved searches and full reads. We reversed page order for both queries, then removed the accepted page and all its excerpts.

| Pages available in order | Accepted expiry | Size limit |
| --- | --- | --- |
| current, old, draft | 30 days | Unsupported by these notes |
| old, draft | Unresolved | Unsupported by the remaining notes |

Reordering preserved the answer. With the accepted hit missing, the superseded 90-day rule and untracked 7-day proposal could establish no current expiry. We excluded the earlier answer from that case. Neither set of notes supported a size limit.

The saved lines matched the [original manual Git checks](#text-retrieval-result). The fixture had been deleted, so fresh Git verification was unavailable. This result covers manual interpretation only. No model or service ran. Automated enforcement and generation remain untested.

## Reuse and authentication alternatives

Do not infer that engine extraction is needed from these connection trials. The pinned [workspace](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/Cargo.toml) separates search, common, space-tool and MCP crates. However, [server-search](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server-search/Cargo.toml) is `publish = false`, depends on a sibling crate and enables semantic features by default. This is a reuse candidate, not evidence of a supported standalone SDK or tested text-only extraction. Compare supported interfaces, upstream cooperation and lower-level crates before taking ownership of a fork; no extraction, rebuild or engine selection now.

A future local-only Undercar process could avoid separate login by using an appropriate supported stdio transport and local process permissions. That is a design option, not a claim that this SilverBullet server offers stdio or permission to disable its HTTP authentication. Preserve separate revocable credentials for the shared VM direction. Do not patch authentication out to make this preflight pass; any alternative transport needs its own supported-interface review.

Native search/manual Git verification remain the pilot, Stage 0 stays partial and the earlier no-retrieval failure unresolved. UN-00-06-00-320-005's HTTP pass remains fixture-specific, and uncommitted indexing remains a limitation. No services are started by this documentation update.

## Original uncompleted read/write scope

### Boundary

Twenty minutes total, including acquisition/setup and cleanup: at most five minutes to establish the connection, ten for checks, and reserve the final five for cleanup. One disposable SilverBullet server, one space, one local non-admin writer, one deterministic MCP Inspector session and two synthetic Markdown/YAML notes in a temporary Git repository. Stop and record an incomplete result if setup consumes its budget; do not expand the run.

Reuse UN-00-06-00-320-005's SilverBullet 3.0.1 image digest and source pin. Proposed client: `@modelcontextprotocol/inspector@2.20.0`, source `635d44578c626287ecc31344199f28aaa1372c36`, using its web interface for supported local OAuth consent and direct tool calls. This is a proposed compatible client, not a tested pairing. Record the actual package integrity and compatible Node runtime/image pin before execution; use a disposable install, no floating `latest`, host keychain or global client configuration. Package/image acquisition may occur only in the separately authorized setup; no model acquisition or inference.

References: pinned Inspector [README](https://github.com/modelcontextprotocol/inspector/blob/635d44578c626287ecc31344199f28aaa1372c36/README.md) and [secret-storage guidance](https://github.com/modelcontextprotocol/inspector/blob/635d44578c626287ecc31344199f28aaa1372c36/docs/secret-storage.md), plus pinned SilverBullet [MCP interface](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Integrations/MCP.md). Inspector supports direct tool testing; isolate its configuration, OAuth state and secret storage within the disposable environment using supported settings. Do not inherit normal client profiles or credentials.

Enable native MCP only on the disposable server, via supported configuration; keep Runtime API, semantic search, shell, remote Git sync and update checks disabled. Use unmanaged revisions and the same bounded, read-only container roots and writable fixture mount as UN-00-06-00-320-005. A temporary administrator only provisions the writer/space and enables MCP. Authenticate and consent as the writer for this one space; no admin MCP session, direct token-store edits or auth bypass.

Unlike the earlier HTTP-only trial, supported browser consent may require temporary loopback-only listeners for SilverBullet and Inspector. Explicitly bind them to 127.0.0.1, keep Inspector's own authentication enabled, use disposable browser state, and record the exact local topology. No LAN/public exposure, vendor service or external runtime connection. This browser is for local consent/Inspector only, not SilverBullet's disabled browser Runtime API. If supported OAuth cannot work within these isolation conditions, stop; no tunnel, new identity service or custom OAuth implementation.

### Small sequence

1. Commit the initial note with native Git; record its full commit, path and independent expected bytes. Confirm full-text/model-null configuration. Connect Inspector to `/.mcp`, complete supported writer consent, initialize, list tools and call `help`. Record protocol/client versions and the selected space. Do not load every advertised skill or call runtime tools.
2. Call plain `read` and words-mode `search` on a unique initial marker. Verify returned Markdown, authored metadata and search excerpt against the fixture and native `git show`. Retain the opaque content revision from plain `read`; it is not a Git commit. Use discovered schemas, not guessed argument names or parsed prose where structured results are available.
3. Through `write`, create the second note without `ifRevision`, then repeat creation with different bytes and require rejection. Replace the initial note using its returned `ifRevision`; attempt a different replacement with the stale revision and require rejection. Independently inspect disk bytes after each operation. Inspect MCP tool errors (`isError`/structured result) as well as transport success: HTTP 200 alone is not a successful write. Keep `edit`, rendered reads, Lua and screenshots outside this small scope.
4. Confirm HEAD is unchanged, only the two intended paths differ and the new draft marker is searchable. Record uncommitted visibility honestly. Pause API writes, inspect exact expected bytes/diff, stage only the two paths and make one explicit native-Git commit. Verify clean status, no unexpected extra commit and the original commit's unchanged bytes. Use no server shell, managed auto-commit or remote push.
5. Repeat plain MCP reads and text searches, comparing content/excerpts to the new commit manually. Preserve authored IDs, status and links. Do not infer commit-pinned indexing from search readiness or a content revision. UN-00-06-00-320-005 already covers HTTP history; this run need not repeat its history API suite or claim an MCP history tool exists.
6. Revoke the disposable connection where supported, stop all trial processes, remove containers/networks/listeners, and delete fixture Git data, indexes, browser state, credentials and Inspector config/OAuth/secrets. Confirm no trial process/listener remains; retain only sanitized pins, outcomes, Git comparisons, corrections and cleanup evidence. Do not prune shared images.

### Acceptance and stop conditions

A pass requires supported writer authentication, MCP discovery/plain reads/text search, exact create/replace behavior, duplicate/stale rejection with bytes preserved, unchanged precommit HEAD, one explicit Git commit, correct postcommit content and cleanup. Auth/setup, tool behavior and Git verification are separate outcomes; unmet or skipped cases remain explicit. No tool-call-count score.

Stop for patches, a custom adapter, undocumented auth manipulation, elevated writer permissions, model calls/downloads, vendor dependency, unexpected runtime enablement, non-loopback exposure or the time limit. A supported configuration correction can be recorded within budget; do not silently substitute the HTTP API for a failed MCP operation. No agent/client rollout, server implementation or persistent service.

Even a full fixture pass leaves uncommitted indexing intact. Manual Git verification remains the pilot boundary; Stage 0 stays partial and the earlier no-retrieval failure unresolved. No automatic Git approval, broad permission/concurrency assurance, cross-client compatibility, engine adoption or production readiness follows. Review results before choosing any next implementation or trial.
