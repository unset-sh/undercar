# Basic Memory research-to-plan trial

## Scope and evidence

Historical source-only review. The later, separately authorized [SQLite CLI fit-test results](basic-memory-fit-test.md) supersede the pending execution status below only for their stated scope; broader runtime and client compatibility remain unverified.

Source/documentation review using [Investigation](https://github.com/unset-sh/undercar/blob/7265d725bdb446db41fb8a2c72a8ef731a8b3e92/skills/investigation/SKILL.md), followed by the existing planning guidance. No Basic Memory installation, model download, service, benchmark or upstream test execution occurred. Upstream tests below were read, not run.

Baseline: Basic Memory v1.1.0, commit `51036fbadc850dc1686dcb9c22df76885d153201`; the [latest release link](https://github.com/basicmachines-co/basic-memory/releases/latest) resolved to this version during the review. This extends the [earlier fit-gap review](https://github.com/unset-sh/agent-kit/blob/1bfdc5db5d9f016b7722f8c3acf327d7e972feb3/notes/undercar-foundation/reports/Basic%20Memory%20comparison.md), without treating its conclusions as runtime proof. Evidence is release-pinned; no conclusion is claimed for uninspected newer code.

## Reuse recommendation

Evaluate Basic Memory as the knowledge engine before building a custom one. It already offers Markdown/custom metadata, relationships, bounded context and text/vector retrieval. Reuse those through supported interfaces if the fit test succeeds; do not create a second editable graph or vector index. See [metadata](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/docs/metadata-search.md), [context](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/mcp/tools/context.py), and [vector backends](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/repository/semantic_vector_index_factory.py).

Undercar retains the working contract/router, research workflow, reviewed source selection, decision-state meaning, client adoption and evaluation. Git revisions, citation provenance, snapshot publication, access enforcement and source removal remain integration requirements to prove, not a mandate to implement a custom proxy now. Serena and OpenSpec retain their existing roles.

Prefer thin integration; consider a focused upstream contribution only for a reproduced general gap. A custom engine remains the fallback if integration requires unsupported internals, duplicate ownership or a large fork. No adoption or contribution agreement is made here.

## No-inference question

**Finding: supported search-only indexing exists; an end-to-end no-inference configuration remains unverified.** This narrows the earlier open question and avoids proposing an embedding-disable feature prematurely.

- `bm reindex --search` selects the search phase without the explicit embeddings phase. The CLI passes `embeddings=False` into project indexing, which supplies no vector-sync backend. See [CLI](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/cli/commands/db.py), [local project indexing](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/index/local_project.py), and the [search-only tests](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/tests/cli/test_db_reindex.py). These are source observations, not executed results.
- The normal reindex default runs both phases. [Semantic runtime](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/repository/semantic_runtime.py) describes semantic search as always enabled; PostgreSQL has no SQLite-style unavailable-extension fallback. Do not remove dependencies or simulate a broken runtime to obtain text-only behavior.
- [Configuration](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/config_models.py) documents `index_changes=false` for read-only readers to avoid their startup scan/watcher. That is separate from `read_only=true`, which limits exposed tools. Explicit text queries and disabled automatic indexing are candidate controls, not a global inference prohibition.
- Startup/reconciliation, provider construction, query defaults, reranking and model-download behavior still need observation. [Search reader construction](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/repository/search_repository.py) constructs semantic provider objects when the runtime is available; construction alone neither proves nor disproves inference or download. No clean-process lifecycle was run.

A later candidate is explicit search-only indexing plus non-indexing read-only readers restricted to text retrieval. Treat this as a fit-test hypothesis, not a ready-to-use deployment recipe. Verify the whole lifecycle before calling it no-inference.

## Git preservation question

**Finding: direct indexing of arbitrary canonical Markdown is not byte-preserving by configuration alone.**

[Configuration](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/src/basic_memory/config_models.py) explicitly says indexing can stamp permalink frontmatter. Disabling optional frontmatter does not disable canonical permalinks. The [mandatory-permalink integration test](https://github.com/basicmachines-co/basic-memory/blob/51036fbadc850dc1686dcb9c22df76885d153201/test-int/test_mandatory_permalinks_integration.py) expects a new permalink in a plain Markdown file even with optional frontmatter disabled; it also demonstrates that the legacy disable-permalinks setting is not an effective opt-out. The test was inspected, not executed.

Therefore evaluate isolated derived copies of approved Git revisions, with no writes or sync-back to canonical checkouts. Preserve an explicit mapping to repository, commit and original path/content identity. Basic Memory may normalize its derived copy; original citations and source bytes must remain independent of that normalization. This is an integration proposal, not an implemented adapter or proof of whole-snapshot consistency.

Read-only tools do not alone establish unchanged disk state. Disabling indexing on readers does not make the designated indexer's writes disappear. Do not treat a read-only filesystem mount as proof that indexing will succeed.

The [upstream history discussion](https://github.com/basicmachines-co/basic-memory/issues/1156) was closed as superseded by SPEC-84. Its closing comment explicitly says this was consolidation, not rejection or a shipped implementation. Reuse that research before proposing another history subsystem; do not equate note history with atomic Git-snapshot publication. The linked specification was not verified here.

## Next decision and bounded fit-test outline

Source research supports a narrow candidate, not immediate adoption. Before authorizing execution, agree whether the above search-only candidate is sufficient to test and confirm the test's local resources and data scope. Keep the text-only requirement unless a separately reviewed decision changes it.

If authorized later, use a tiny public corpus: ordinary Markdown without frontmatter, mixed decision/implementation/verification states, and two related findings with only one superseded. Compare with native search; do not build a custom engine for the comparison.

1. Verify fresh initialization, explicit indexing, reads and restart make no embedding/reranking calls or model downloads in the candidate mode. Observe attempted calls as well as successful ones; merely blocking network is not proof of no local inference.
2. Hash canonical files before/after indexing and reindexing; permit changes only in derived copies. Verify citations identify the original commit/path and statuses survive retrieval. A rename and second revision should expose mapping errors.
3. Report observed results and remaining gaps. Shared authentication, revocation, full-snapshot consistency and three-client acceptance remain later adoption gates; these small checks do not establish them.

A failure should lead to a specific supported-interface question or contribution proposal, not an automatic fork or broader adapter. No fit test is authorized or run by this report.

## Guidance trial outcome

One Codex research session used Investigation to review local context, inspect primary sources beyond the README, examine existing upstream work, and produce a reuse recommendation before implementation. The follow-up found a supported search-only indexing path and concrete source-mutation evidence. This avoided prematurely proposing an embedding-disable feature and narrowed the preservation approach to derived copies.

The original trial consulted Investigation, planning and the legacy comparison; the follow-up also loaded the local contract/router and documentation guidance. No new rule, skill or service was needed. This was a guided single-client exercise, not an automatic-discovery test or independent controlled evaluation. The exact Codex client/model version was not captured; no version-specific compatibility or performance claim is made. Claude/Cursor, runtime behavior and the overall Stage 0 exit remain unverified.
