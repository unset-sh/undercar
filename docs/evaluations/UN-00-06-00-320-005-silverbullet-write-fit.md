---
id: 01a28b57-15f0-76b4-9bde-c3f79811bf04
ata: UN-00-06-00-320-005
title: SilverBullet write/history trials and compatibility review
status: proposed
scope: unset-sh/undercar
related: [UN-00-06-00-320-004, UN-00-06-00-040-001]
---

# SilverBullet write/history trials and compatibility review

**Current outcome: corrected follow-up passed for the two-note fixture only; the initial trial remains blocked.** No general engine, client or production-readiness claim follows.

## Initial blocked trial

**Initial outcome: blocked, not a write/history pass.** The authorized trial began on December 18, 2026 at 22:56:38 UTC and stopped early within its 20-minute budget. The [original scope](https://github.com/unset-sh/undercar/blob/a68f6ba3901a6cefc57a7f4b05a377e07abc8c1c/docs/evaluations/EVAL-005-silverbullet-write-fit.md) was merged in PR #33. Results and the subsequent source-only review are below; the sequence at the end preserves the original acceptance boundary. No further execution is authorized by this record.

**Question:** Can a local write-capable account create/edit Markdown, reject stale writes and read exact Git history, with a small explicit commit step and manual verification?

### Initial observed results

Used SilverBullet 3.0.1, image `ghcr.io/silverbulletmd/silverbullet@sha256:c6604f0daef79a842bbee366abb843f88723c4b0504549078da56778a9d854b4`, with source revision `1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d`. The cached Python client image was pinned to `sha256:3f9c7f75b916e8279e24136d7a57769aba9e193715be52570417698c52d6eed0`. A separate local non-admin writer used one writable space; the temporary administrator only provisioned it. Internal networking, no published ports, read-only container roots, disabled semantic search/Runtime API/MCP/shell and Git sync preserved the trial boundary.

| Check | Observed result |
| --- | --- |
| Local writer login and initial Markdown read | Succeeded; exact expected bytes. |
| Create `beta.md`, then repeat with `If-None-Match: *` | Creation succeeded; repeat returned 412 and preserved expected bytes. |
| Edit `alpha.md` with the ETag just returned by GET | 412; one fresh GET/PUT confirmation also returned 412, with unchanged content. |
| Native Git and file verification before cleanup | HEAD remained `7edb9464d6f5b35bbbcc99743961dc4a65590c3e`; status was only `?? beta.md`. `alpha.md` matched the initial fixture, `beta.md` the intended new note. |
| Stale-edit rejection after a successful edit; draft search; explicit new commit; old/new history and negative controls | Not reached. No claims of success for these cases. |

The returned opaque ETag was `"sha256-typed:55fdb408cb27e6f8c409d915da4e47fb765c7e1d97d51636662488b044965c4c"`. The harness sent `X-Sync-Mode: true`, but did not request `Accept: application/octet-stream`. It neither changed the returned tag nor bypassed conditional writes. Initial harness lookup was corrected to treat response header names case-insensitively before the conditional-write failure. Setup's first dashboard login returned 307 during the router transition; a later supported login succeeded without repeating setup.

Containers and the network were removed and their absence checked. Disposable notes, Git repository, index data, credentials and cookies were deleted; cached images were retained. No model calls/downloads were requested, no application patches or adapters were made, and no persistent service or real repository was changed. This is not a complete inference/network trace. The review used retained sanitized results, including the Git checks performed before cleanup; the deleted fixture cannot now be re-verified. Source inspection below is separate evidence, not another runtime test.

## Bounded ETag source review

At the tested revision:

- [`handle_fs_get` and `representation_etag`](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server/src/handlers/fs.rs#L189) distinguish the response using `Accept`, independently of `X-Sync-Mode`. Normal typed GETs return `sha256-typed`; octet-stream GETs return the content-revision `sha256` ETag. Responses also expose `X-SilverBullet-Revision`.
- [`hash_from_etag`](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server-common/src/revision.rs#L23) accepts the `sha256:` prefix, not `sha256-typed:`. [Conditional writes](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server/src/handlers/fs.rs#L627) reject an unrecognized value with 412. This explains the observed result without evidence of a concurrent edit.
- The pinned [HTTP API documentation](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Integrations/HTTP%20API.md#L46) describes GET ETags as content hashes without this representation distinction. The trial exposed a request/documentation mismatch, not proof that all conditional editing is broken.

**Follow-up:** the separately authorized check below used an octet-stream GET and passed its opaque ETag unchanged to `If-Match`. It did not strip a prefix or patch SilverBullet. The alternative content-revision-header write path was not separately tested. The original blocked outcome remains intact; no upstream documentation issue was submitted.

## Corrected octet-stream follow-up

Ran after [PR #34](https://github.com/unset-sh/undercar/pull/34) merged as `78757218379eafb52f843010dab1550f16ebae27`. Runtime was December 18, 2026, 23:55:38.390–23:55:41.761 UTC (3.4 seconds; harness preparation preceded runtime), within the 20-minute budget. Reused the exact server/client image pins above in a fresh disposable two-note Git fixture, internal network and separate local non-admin writer. Runtime API, MCP, shell, Git sync, semantic search and update checks stayed disabled. Search reported `fulltext`, `model: null` and words/phrase support.

| Check | Observed result |
| --- | --- |
| GET with `Accept: application/octet-stream` | 200, exact initial bytes; returned `sha256` ETag matched `X-SilverBullet-Revision`. |
| Create `beta.md`, then duplicate create | 200 then 412; expected bytes preserved. |
| Edit `alpha.md` with unchanged returned ETag, then stale edit | 200 then 412; successful edit preserved exactly. |
| Draft search before commit | Found `ZirconDraftMarker` in uncommitted `beta.md`, with `partial: false`. |
| Explicit native Git commit | Initial HEAD unchanged before staging; only intended `alpha.md` edit and new `beta.md`. Expected bytes and diff checked; only those two paths staged, one commit made, clean worktree afterward. |
| Writer history list and old/new `alpha.md` | All 200; historical bytes matched native `git show` and independent expected fixture bytes exactly. |
| Missing path and nonexistent full commit | Both 404, not permission-denied 403. |
| Current read and search after commit | Read matched the new Git commit; search found the expected changed line with `partial: false`. Search did not supply or certify a Git commit. |

Initial commit: `85edd8318eceee229384161e90f155e307ee87f9`. Explicit new commit: `522920125558114130dc0d6dd5009881d77c2bd6`. Exactly two commits remained and final Git status was clean; no additional server commit was observed. Old/new `alpha.md` SHA-256 values were `55fdb408cb27e6f8c409d915da4e47fb765c7e1d97d51636662488b044965c4c` and `8be7e1769cdcec0cdba068c03f9038fef46d195dcb02c7fb73e464688efe5553`. Exact-byte checks preserved authored IDs, kinds, status and related links.

Native Git checks ran in the operator's disposable test controller independently of SilverBullet responses, with retained outputs reviewed afterward. This supports the manual Git-verification boundary; it is not a server-enforced approval or an Undercar commit service. **Uncommitted content is still indexed and searchable.** A successful history read does not turn current search results into committed or approved knowledge.

Both containers and the network were removed, and separate Docker listings confirmed their absence. Disposable Git files, indexes, credentials and cookies were deleted; cached images and sanitized evidence were retained. No application patches, model calls/downloads, global configuration changes or persistent services. No full network/inference trace or concurrent-agent, broad permission, MCP/client or production test. The deleted fixture cannot now be re-verified; this record summarizes the checks performed before cleanup. The initial failure, corrected pass and source-only integration review are distinct evidence.

## Retrieval integration compatibility

Source review only, December 18, 2026. Inspected downloaded source bytes were checked against Git blob IDs at the commits below (six files for SilverBullet, six for RAG, two for the AI bridge). This checks source provenance, not runtime compatibility or a complete implementation audit.

| Candidate | Reusable capability and fit | Boundary / recommendation |
| --- | --- | --- |
| Native SilverBullet MCP, tested server revision above | Built-in `/.mcp`, plain reads, writes/edits and full-text search. [Documentation](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Integrations/MCP.md) describes account/space consent and optional runtime-dependent tools. [Search implementation](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server-mcp/src/tools/search.rs) calls the existing search backend; [page tools](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/server-mcp/src/tools/pages.rs) expose content revisions for writes. | Smallest candidate for a later scoped evaluation following the fixture-specific HTTP write/history pass. Experimental and not exercised here; no client/auth or conflict-handling pass. Content revisions are not Git commit citations. Keep runtime and semantic features disabled in a future text-only scope. |
| SilverBullet AI Plug bridge, `justyns/silverbullet-ai` at `c7431bec4b8a9801fb5b3a1b0cae12f7bfe1ea15` | [Bridge source](https://github.com/justyns/silverbullet-ai/blob/c7431bec4b8a9801fb5b3a1b0cae12f7bfe1ea15/mcp-bridge/index.ts) calls `/.runtime/lua_script` to discover/invoke plug tools; Node 20+ and the plug are additional components. | Does not fit the current Runtime-API-off boundary. Token/plug compatibility with this server's local-account setup remains unverified. Defer; no reason yet to add it beside native MCP. Its MCP bridge is distinct from the plug's ability to call other MCP servers. |
| `mmenm/silverbullet-rag` at `6e211db1d35d1aa67b75cd06e7c0e9629227359c` | [README](https://github.com/mmenm/silverbullet-rag/blob/6e211db1d35d1aa67b75cd06e7c0e9629227359c/README.md) describes graph/BM25/hybrid retrieval and MCP, with embeddings optionally disabled. [Watcher](https://github.com/mmenm/silverbullet-rag/blob/6e211db1d35d1aa67b75cd06e7c0e9629227359c/internal/watcher/watcher.go) reads local files and indexes changes; [MCP implementation](https://github.com/mmenm/silverbullet-rag/blob/6e211db1d35d1aa67b75cd06e7c0e9629227359c/internal/server/mcp.go) reads pages from the mounted space and supports proposals. | Repository is archived; README targets SilverBullet v2. File-based ingestion may work for plain Markdown, but v3 parsing/library/proposal compatibility is unproven. Adds a Go service and LadybugDB index; watched working-tree content does not enforce Git approval. Keep as a reference, not an adopted dependency. |

None of these inspections establishes commit-pinned indexing, Git history access, automatic source verification or correctness across clients. Native MCP reuses the existing search index; it does not resolve the known uncommitted-indexing limitation. The corrected HTTP fixture now supports scoping a small native-MCP comparison; that is a later decision, not authorization to enable it or adopt another retrieval component. Basic Memory's recorded results and limitations remain unchanged. Native search/manual Git verification remain the pilot; Stage 0 stays partial and the earlier no-retrieval failure unresolved.

## Original trial scope (preserved)

### Boundary and isolation

Twenty minutes including preparation and cleanup; reserve the final five minutes for cleanup. One disposable server, one space, one HTTP client and one temporary Git repository. Start with one committed note, then create a second note and edit the first through HTTP. No semantic search, browser runtime, MCP/client rollout, custom adapter, database implementation or persistent service. Do not repeat the prior rename/delete suite or Basic Memory trial.

Use the UN-00-06-00-320-004 release image by its recorded immutable digest and a pinned cached client image; record actual versions. If acquisition is needed, it requires execution authorization; never download a model. Use an isolated internal network without published ports or external runtime access. Local temporary administrator performs setup only; a separate local non-admin writer has access to the fixture space. Anonymous access remains none. Unlike UN-00-06-00-320-004, the disposable notes mount is writable and the space permits writes; container roots remain read-only with bounded resources. No real repository, host credentials, Docker socket or global configuration is mounted or changed.

Keep unmanaged revisions, remote Git sync off, `SB_UPDATE_CHECK=0`, Runtime API/MCP off, no configured server model or populated model cache. No vendor account or service. Use supported setup/account/space configuration; do not directly edit application databases or token hashes. The immutable initial Git commit and independently recorded expected bytes provide the baseline while the working tree is intentionally writable.

### Small sequence

1. Record the initial note's full commit/path/hash and expected bytes using native Git. Confirm writer login, full-text/no-model status and access to the fixture. Read the initial note and retain its returned ETag as an opaque value; do not compute an ETag from a presumed hash format.
2. Create a second small Markdown/YAML note using the documented file API with `If-None-Match: *`. Repeat that create and expect rejection without overwriting its bytes. Edit the initial note using its current `If-Match` value. Then reuse the old ETag for a different edit and expect rejection with the successful edit preserved. Read back bytes independently after each operation. If conditional writes differ from the supported contract, record the failure; do not implement replacement conflict handling.
3. Verify both notes' authored IDs/states/links survive, Git HEAD remains the initial commit, and the working tree contains only the intended note changes. Confirm automatic search can find the new draft term before commit. Treat this as uncommitted evidence, not approved knowledge; do not attempt to hide the already-known indexing behavior.
4. Pause API writes. Inspect the exact diff and approve only these synthetic fixture changes against the expected content. Use native Git on the trial host to stage the two explicit paths and create one commit. Do not use `git add -A`, enable managed auto-commits, invoke a server shell or push anywhere. Record the new full commit/hash and verify a clean working tree. This operator/test-controller step proves a manual Git boundary only; it is not an implemented Undercar commit service or a requirement for human approval on every future routine note edit.
5. With the writer account, read history and fetch the first note at both full commits through the supported revision API. Compare each response byte-for-byte with native `git show`, including the old content after the edit. Request a missing path and an invalid commit as negative controls; distinguish permission denial from invalid-target rejection. Verify current search/read content against the new commit manually; a ready index still does not supply or certify that commit.
6. Stop and remove all trial containers/network, credentials, Git files, indexes and caches. Retain a sanitized result summary with pins, timestamps, HTTP outcomes, manual Git evidence, corrections and cleanup; do not prune shared images. Record observation limits rather than claiming a complete no-inference or network trace.

### Acceptance and stop conditions

A pass requires supported create/edit behavior, successful stale/create-only conflict rejection without data loss, verified old/new history with the non-admin writer, unchanged initial commit, one explicit new commit and clean cleanup. Note state/provenance is verified manually; do not claim server-enforced supersession, stable IDs, atomic index publication, concurrent-agent correctness or a full permission audit.

Stop if essential setup or an interface needs a patch, custom adapter, vendor service, model, browser runtime, external runtime access or exceeds the budget. Stop a dependent case if it would require silently widening the writer to an administrator. Supported configuration corrections are allowed within the same budget and must be recorded. On failure, preserve the outcome and clean up; no workaround framework.

The known uncommitted-indexing limitation remains even if every case passes. Keep draft and committed evidence distinct through explicit Git checks. Native search/manual verification remain the pilot, Stage 0 partial and the earlier no-retrieval failure unresolved. Engine adoption, production write permissions and automated commit/publication policy remain later decisions.
