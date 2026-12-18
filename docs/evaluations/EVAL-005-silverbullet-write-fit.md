---
id: EVAL-005
kind: evaluation
title: Proposed SilverBullet write and history fit test
status: proposed
scope: unset-sh/undercar
related: [EVAL-004, DSG-001]
---

# Proposed SilverBullet write and history fit test

Scope only; no runtime test or implementation has started. Execution requires separate authorization. Reuse SilverBullet 3.0.1 and the supported interfaces reviewed in [EVAL-004](EVAL-004-silverbullet-text-fit.md); preserve that trial's results rather than relabelling its read-only history denial as a pass.

**Question:** Can a local write-capable account create/edit Markdown, reject stale writes and read exact Git history, with a small explicit commit step and manual verification?

## Boundary and isolation

Twenty minutes including preparation and cleanup; reserve the final five minutes for cleanup. One disposable server, one space, one HTTP client and one temporary Git repository. Start with one committed note, then create a second note and edit the first through HTTP. No semantic search, browser runtime, MCP/client rollout, custom adapter, database implementation or persistent service. Do not repeat the prior rename/delete suite or Basic Memory trial.

Use the EVAL-004 release image by its recorded immutable digest and a pinned cached client image; record actual versions. If acquisition is needed, it requires execution authorization; never download a model. Use an isolated internal network without published ports or external runtime access. Local temporary administrator performs setup only; a separate local non-admin writer has access to the fixture space. Anonymous access remains none. Unlike EVAL-004, the disposable notes mount is writable and the space permits writes; container roots remain read-only with bounded resources. No real repository, host credentials, Docker socket or global configuration is mounted or changed.

Keep unmanaged revisions, remote Git sync off, `SB_UPDATE_CHECK=0`, Runtime API/MCP off, no configured server model or populated model cache. No vendor account or service. Use supported setup/account/space configuration; do not directly edit application databases or token hashes. The immutable initial Git commit and independently recorded expected bytes provide the baseline while the working tree is intentionally writable.

## Small sequence

1. Record the initial note's full commit/path/hash and expected bytes using native Git. Confirm writer login, full-text/no-model status and access to the fixture. Read the initial note and retain its returned ETag as an opaque value; do not compute an ETag from a presumed hash format.
2. Create a second small Markdown/YAML note using the documented file API with `If-None-Match: *`. Repeat that create and expect rejection without overwriting its bytes. Edit the initial note using its current `If-Match` value. Then reuse the old ETag for a different edit and expect rejection with the successful edit preserved. Read back bytes independently after each operation. If conditional writes differ from the supported contract, record the failure; do not implement replacement conflict handling.
3. Verify both notes' authored IDs/states/links survive, Git HEAD remains the initial commit, and the working tree contains only the intended note changes. Confirm automatic search can find the new draft term before commit. Treat this as uncommitted evidence, not approved knowledge; do not attempt to hide the already-known indexing behavior.
4. Pause API writes. Inspect the exact diff and approve only these synthetic fixture changes against the expected content. Use native Git on the trial host to stage the two explicit paths and create one commit. Do not use `git add -A`, enable managed auto-commits, invoke a server shell or push anywhere. Record the new full commit/hash and verify a clean working tree. This operator/test-controller step proves a manual Git boundary only; it is not an implemented Undercar commit service or a requirement for human approval on every future routine note edit.
5. With the writer account, read history and fetch the first note at both full commits through the supported revision API. Compare each response byte-for-byte with native `git show`, including the old content after the edit. Request a missing path and an invalid commit as negative controls; distinguish permission denial from invalid-target rejection. Verify current search/read content against the new commit manually; a ready index still does not supply or certify that commit.
6. Stop and remove all trial containers/network, credentials, Git files, indexes and caches. Retain a sanitized result summary with pins, timestamps, HTTP outcomes, manual Git evidence, corrections and cleanup; do not prune shared images. Record observation limits rather than claiming a complete no-inference or network trace.

## Acceptance and stop conditions

A pass requires supported create/edit behavior, successful stale/create-only conflict rejection without data loss, verified old/new history with the non-admin writer, unchanged initial commit, one explicit new commit and clean cleanup. Note state/provenance is verified manually; do not claim server-enforced supersession, stable IDs, atomic index publication, concurrent-agent correctness or a full permission audit.

Stop if essential setup or an interface needs a patch, custom adapter, vendor service, model, browser runtime, external runtime access or exceeds the budget. Stop a dependent case if it would require silently widening the writer to an administrator. Supported configuration corrections are allowed within the same budget and must be recorded. On failure, preserve the outcome and clean up; no workaround framework.

The known uncommitted-indexing limitation remains even if every case passes. Keep draft and committed evidence distinct through explicit Git checks. Native search/manual verification remain the pilot, Stage 0 partial and the earlier no-retrieval failure unresolved. Engine adoption, production write permissions and automated commit/publication policy remain later decisions.
