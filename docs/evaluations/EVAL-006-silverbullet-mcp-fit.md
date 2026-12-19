---
id: EVAL-006
kind: evaluation
title: Proposed native SilverBullet MCP text-only fit test
status: proposed
scope: unset-sh/undercar
related: [EVAL-005, DSG-001]
---

# Proposed native SilverBullet MCP text-only fit test

Scope only; nothing installed, enabled or executed. Separate execution authorization is required. [EVAL-005](EVAL-005-silverbullet-write-fit.md) passed corrected HTTP writes/history for a two-note fixture; this asks whether native MCP can expose the same small text workflow without a model or another retrieval component. It is not a Codex, Claude or Cursor acceptance test.

## Boundary

Twenty minutes total, including acquisition/setup and cleanup: at most five minutes to establish the connection, ten for checks, and reserve the final five for cleanup. One disposable SilverBullet server, one space, one local non-admin writer, one deterministic MCP Inspector session and two synthetic Markdown/YAML notes in a temporary Git repository. Stop and record an incomplete result if setup consumes its budget; do not expand the run.

Reuse EVAL-005's SilverBullet 3.0.1 image digest and source pin. Proposed client: `@modelcontextprotocol/inspector@2.20.0`, source `635d44578c626287ecc31344199f28aaa1372c36`, using its web interface for supported local OAuth consent and direct tool calls. This is a proposed compatible client, not a tested pairing. Record the actual package integrity and compatible Node runtime/image pin before execution; use a disposable install, no floating `latest`, host keychain or global client configuration. Package/image acquisition may occur only in the separately authorized setup; no model acquisition or inference.

References: pinned Inspector [README](https://github.com/modelcontextprotocol/inspector/blob/635d44578c626287ecc31344199f28aaa1372c36/README.md) and [secret-storage guidance](https://github.com/modelcontextprotocol/inspector/blob/635d44578c626287ecc31344199f28aaa1372c36/docs/secret-storage.md), plus pinned SilverBullet [MCP interface](https://github.com/silverbulletmd/silverbullet/blob/1a4e3ad61b2ae696cdb33790a7282b5a30a5e63d/docs/Integrations/MCP.md). Inspector supports direct tool testing; isolate its configuration, OAuth state and secret storage within the disposable environment using supported settings. Do not inherit normal client profiles or credentials.

Enable native MCP only on the disposable server, via supported configuration; keep Runtime API, semantic search, shell, remote Git sync and update checks disabled. Use unmanaged revisions and the same bounded, read-only container roots and writable fixture mount as EVAL-005. A temporary administrator only provisions the writer/space and enables MCP. Authenticate and consent as the writer for this one space; no admin MCP session, direct token-store edits or auth bypass.

Unlike the earlier HTTP-only trial, supported browser consent may require temporary loopback-only listeners for SilverBullet and Inspector. Explicitly bind them to 127.0.0.1, keep Inspector's own authentication enabled, use disposable browser state, and record the exact local topology. No LAN/public exposure, vendor service or external runtime connection. This browser is for local consent/Inspector only, not SilverBullet's disabled browser Runtime API. If supported OAuth cannot work within these isolation conditions, stop; no tunnel, new identity service or custom OAuth implementation.

## Small sequence

1. Commit the initial note with native Git; record its full commit, path and independent expected bytes. Confirm full-text/model-null configuration. Connect Inspector to `/.mcp`, complete supported writer consent, initialize, list tools and call `help`. Record protocol/client versions and the selected space. Do not load every advertised skill or call runtime tools.
2. Call plain `read` and words-mode `search` on a unique initial marker. Verify returned Markdown, authored metadata and search excerpt against the fixture and native `git show`. Retain the opaque content revision from plain `read`; it is not a Git commit. Use discovered schemas, not guessed argument names or parsed prose where structured results are available.
3. Through `write`, create the second note without `ifRevision`, then repeat creation with different bytes and require rejection. Replace the initial note using its returned `ifRevision`; attempt a different replacement with the stale revision and require rejection. Independently inspect disk bytes after each operation. Inspect MCP tool errors (`isError`/structured result) as well as transport success: HTTP 200 alone is not a successful write. Keep `edit`, rendered reads, Lua and screenshots outside this small scope.
4. Confirm HEAD is unchanged, only the two intended paths differ and the new draft marker is searchable. Record uncommitted visibility honestly. Pause API writes, inspect exact expected bytes/diff, stage only the two paths and make one explicit native-Git commit. Verify clean status, no unexpected extra commit and the original commit's unchanged bytes. Use no server shell, managed auto-commit or remote push.
5. Repeat plain MCP reads and text searches, comparing content/excerpts to the new commit manually. Preserve authored IDs, status and links. Do not infer commit-pinned indexing from search readiness or a content revision. EVAL-005 already covers HTTP history; this run need not repeat its history API suite or claim an MCP history tool exists.
6. Revoke the disposable connection where supported, stop all trial processes, remove containers/networks/listeners, and delete fixture Git data, indexes, browser state, credentials and Inspector config/OAuth/secrets. Confirm no trial process/listener remains; retain only sanitized pins, outcomes, Git comparisons, corrections and cleanup evidence. Do not prune shared images.

## Acceptance and stop conditions

A pass requires supported writer authentication, MCP discovery/plain reads/text search, exact create/replace behavior, duplicate/stale rejection with bytes preserved, unchanged precommit HEAD, one explicit Git commit, correct postcommit content and cleanup. Auth/setup, tool behavior and Git verification are separate outcomes; unmet or skipped cases remain explicit. No tool-call-count score.

Stop for patches, a custom adapter, undocumented auth manipulation, elevated writer permissions, model calls/downloads, vendor dependency, unexpected runtime enablement, non-loopback exposure or the time limit. A supported configuration correction can be recorded within budget; do not silently substitute the HTTP API for a failed MCP operation. No agent/client rollout, server implementation or persistent service.

Even a full fixture pass leaves uncommitted indexing intact. Manual Git verification remains the pilot boundary; Stage 0 stays partial and the earlier no-retrieval failure unresolved. No automatic Git approval, broad permission/concurrency assurance, cross-client compatibility, engine adoption or production readiness follows. Review results before choosing any next implementation or trial.
