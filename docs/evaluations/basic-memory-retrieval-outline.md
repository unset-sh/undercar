# Basic Memory retrieval evaluation outline

## Status and question

Historical outline: the separately authorized [comparison has now run](basic-memory-retrieval-results.md). The procedure and expected answers below are retained as the pre-trial specification, not authorization for a rerun. Does Basic Memory help answer real Undercar questions more accurately or with less retrieval effort than native repository search? Keep manual/agent-assisted source verification as the pilot boundary. This is a small usefulness check, not an engine-adoption benchmark.

## Fixed corpus

Use only these five files from `unset-sh/undercar` commit `54e160fb8123df7afec7051318d94b33c7967095` (PR #8's merge):

- `docs/plan.md`
- `docs/evaluations/basic-memory-research.md`
- `docs/evaluations/basic-memory-fit-test.md`
- `docs/evaluations/basic-memory-stdio.md`
- `docs/evaluations/basic-memory-stable-id.md`

Both arms receive the same pinned source content and file manifest. Exclude this outline, its answer key, conversation history and future reports from the corpus and answering sessions. Links outside the manifest are not additional retrieval sources. Historical proposals must be interpreted against the later results and progress at this pin, not today's branch. Confirm the corpus is approved/public-safe before any later execution; a public repository label alone is not approval for external processing.

## Three questions and reviewer answer key

Give answering sessions only the question text, common instructions and corpus manifest. The expectations below belong to the reviewer, not the retrieval index or answering prompt. Equivalent wording and other supporting anchors within the pinned corpus are acceptable.

### 1. Current decision

**Question:** Has Undercar selected Basic Memory as its engine, and should we build a custom engine or adapter now?

**Expected answer:** Basic Memory remains a reuse candidate. Evaluate its supported interfaces before building a custom engine; the custom-engine design is conditional fallback, not current implementation work. The narrow trials do not authorize an adapter or services. Manual verification remains the pilot boundary.

**Git citations:** [Reuse recommendation](https://github.com/unset-sh/undercar/blob/54e160fb8123df7afec7051318d94b33c7967095/docs/evaluations/basic-memory-research.md#reuse-recommendation), [current progress](https://github.com/unset-sh/undercar/blob/54e160fb8123df7afec7051318d94b33c7967095/docs/plan.md#current-progress), [custom-engine fallback](https://github.com/unset-sh/undercar/blob/54e160fb8123df7afec7051318d94b33c7967095/docs/plan.md#custom-engine-fallback-file-and-interface-map).

**Material error:** claiming engine adoption, treating fallback scaffolding as the next authorized action, or implying automatic verification exists.

### 2. Supporting evidence

**Question:** What evidence shows Codex can search and read Basic Memory through stdio, and did the default configuration work?

**Expected answer:** One corrected Codex configuration completed a search/read task and a fresh-session repeat. The restart observer recorded text search and full read. Defaults failed: Basic Memory's update check attempted blocked DNS, then FastMCP's default cache access blocked the handshake. Supported settings disabled Basic Memory auto-update, placed `FASTMCP_HOME` in the trial directory and set `FASTMCP_CHECK_FOR_UPDATES=off`. This is one synthetic fixture/client/dependency set, not Claude/Cursor compatibility, complete write denial or shared HTTPS readiness.

**Git citations:** [Startup failures and corrections](https://github.com/unset-sh/undercar/blob/54e160fb8123df7afec7051318d94b33c7967095/docs/evaluations/basic-memory-stdio.md#startup-failures-and-configuration-corrections), [recorded results](https://github.com/unset-sh/undercar/blob/54e160fb8123df7afec7051318d94b33c7967095/docs/evaluations/basic-memory-stdio.md#recorded-results), [remaining work](https://github.com/unset-sh/undercar/blob/54e160fb8123df7afec7051318d94b33c7967095/docs/evaluations/basic-memory-stdio.md#cleanup-evidence-and-remaining-work).

**Material error:** saying defaults passed, reporting CLI-only work as the stdio evidence, or generalizing the result to every client or transport.

### 3. Verification boundary

**Question:** After a finding is renamed, can we trust Basic Memory to resolve its identity and issue a valid original Git citation automatically? What must still be checked?

**Expected answer:** No. Exact repository + finding-ID filters returned one current match across the fixture rename; the native permalink stayed while the generated external ID changed. Full reads preserved manually supplied provenance. Git checks resolved old and new document targets at their own commits and code evidence separately. Duplicate IDs returned two matches; incorrect provenance was returned unchanged and failed the Git check. Manually inspect candidates/full records and verify repository identity, document commit, path and heading against the approved snapshot. Leave ambiguity or invalid provenance unresolved. This does not prove automatic validation, historical database retrieval, atomic snapshots or authorization enforcement.

**Git citations:** [Observed results](https://github.com/unset-sh/undercar/blob/54e160fb8123df7afec7051318d94b33c7967095/docs/evaluations/basic-memory-stable-id.md#setup-and-observations), [pilot boundary and gaps](https://github.com/unset-sh/undercar/blob/54e160fb8123df7afec7051318d94b33c7967095/docs/evaluations/basic-memory-stable-id.md#pilot-boundary-and-remaining-gaps).

**Material error:** equating a permalink with an immutable Git citation, choosing the first duplicate, treating supplied provenance as validated, or describing local Git targets as tested live GitHub links.

## Comparison procedure — proposed, not executed

Use one client and the same exact model/settings for both arms. Record versions and configuration. Use fresh sessions without prior answers or the answer key for each question/arm (six answers total); alternate which arm goes first. This limits carryover but does not establish statistical significance.

| Arm | Retrieval allowed |
| --- | --- |
| Native baseline | `rg`, file listing and full reads over the five pinned source files |
| Basic Memory | Supported text search/metadata filters and full reads over derived copies of those same files; disposable SQLite, pinned Basic Memory 1.1.0, no embeddings |

Both arms get identical instructions: answer briefly as of the pinned revision, separate findings from proposals and unverified claims, cite original Git documents, and report unresolved evidence rather than guessing. Both may use native Git for final citation verification only; Basic Memory's arm must not silently fall back to native search to find answers. Record tool unavailability or any deviation instead.

For Basic Memory, manually attach the already-trialed source repository/commit/path metadata to derived copies; do not add canonical finding IDs to documents that have none, invent records or build an importer. Preserve original documents and keep derived files separate. Document this preparation time separately from retrieval effort. Reuse tested isolation/settings only if separately authorized; stop if a patch or adapter is required.

Proposed execution ceiling: 30 minutes total including setup and cleanup, with at most three minutes per answer in either arm. Any unfinished answer is incomplete, not a pass. Exact client/model, approved data handling and execution authorization must be settled before running; no paid model call is authorized here.

## Manual review and decision

For each answer, manually check the expected claims and material errors, then verify that each citation uses the approved repository/commit, resolves to the stated path/heading and supports the associated claim. A valid URL shape is insufficient. Record missing qualifications, unsupported assertions and unresolved targets. Do not let Basic Memory metadata or a model judge establish source authority.

Use one small results table: question, arm, correct/partial/incorrect, qualification errors, citation checks, elapsed answer time and retrieval calls. Record setup/indexing time separately; tokens/cost only if measured. Tool-call counts are supporting evidence, never the goal. A short answer missing a necessary qualification is not an efficiency win.

Basic Memory earns further evaluation only if all three answers have no material errors and their substantive claims have verified citations, with a concrete usefulness advantage over native search. If results tie or setup outweighs a small retrieval saving, retain native search as sufficient for this corpus; do not infer that Basic Memory is useless at larger scale. A failing answer narrows the next question rather than triggering an adapter. Three curated questions cannot establish general productivity, automatic validation or shared-service readiness.

After review, decide whether this bounded comparison is worth separately authorizing. No adapter, services or runtime trial in this documentation change.
