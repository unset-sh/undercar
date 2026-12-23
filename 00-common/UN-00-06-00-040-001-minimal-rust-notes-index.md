---
id: 01a28b2a-2dd8-70c2-a04c-5cc73ed58ebb
code: UN-00-06-00-040-001
title: "Minimal Rust notes index versus Basic Memory"
status: archived
archived: {from: proposed, reason: "The index in PostgreSQL was dropped with the shared server"}
by: agent
---

# Minimal Rust notes index versus Basic Memory

Scope a small alternative, not a port of Basic Memory or a compatibility promise. Rust is selected for Undercar's own runtime; the knowledge engine is not selected. This document authorizes no implementation, dependency installation, model calls or deployment. Native search/manual Git verification remain the pilot, Stage 0 stays partial and the earlier no-retrieval failure remains unresolved.

The [central-notes direction](https://github.com/unset-sh/undercar/blob/22db1ecfaf52ccbeb38b42a954476f4821984a8b/docs/design.md#central-notes-and-automatic-indexing) compares Basic Memory with SilverBullet for shared indexing. [UN-02-00-00-040-001](../02-retrieval/UN-02-00-00-040-001-local-retrieval.md) takes precedence for the first offline comparison. This PostgreSQL alternative stays conditional.

## Smallest useful boundary

One local Rust CLI, one Cargo package, one explicit import at a time, and one disposable PostgreSQL database for a future evaluation. Git versions Markdown notes and YAML headers; PostgreSQL holds a rebuildable index, not Git itself. No daemon, watcher, MCP/HTTP server or managed client integration in this first candidate.

```text
Approved Git note revision → Rust import → PostgreSQL text index
Agent/native CLI → Rust search/read → candidate + Git citation → manual verification
```

| Capability | Minimal responsibility we would own |
| --- | --- |
| Source selection | Explicit repository, full commit and allowed note paths. Use native Git reads, exclude uncommitted/branch work unless separately approved, and set input/output size limits. Never write canonical notes. |
| Parse and preserve | Read ordinary Markdown with an optional small YAML header. Preserve unknown authored fields and raw source bytes; extract existing kind/status/ID/link fields without inventing states. Missing status remains unknown, not current. Reject malformed/ambiguous headers rather than silently changing their meaning. |
| Identity and provenance | Store repository, source commit/path/hash and citation line locations as derived metadata. Scope authored IDs to their repository; reject duplicate IDs within an import. Notes without IDs use their source path for lookup, with no stable-rename promise. Keep reviewed code references at their own revisions. |
| Index and update | Start with one indexed document per note; no semantic chunking. Import a small allowlisted batch in a database transaction, replacing changed notes and removing absent notes only within that same declared scope. Failure retains the prior committed data. This is not a new repository-wide activation service or proof of concurrent-reader behavior. |
| Retrieve | Exact ID/path lookup, PostgreSQL full-text search, explicit repository/status filters, bounded results and full-note fetch. Return the indexed revision and source citation; never relabel old content as current HEAD. Manual verification checks original Git targets and detects stale/conflicting evidence. |
| Explicit links | Preserve authored related/supersedes/batch references as metadata. Report unresolved or ambiguous targets; do not infer links or automatically retire findings. Graph traversal and one-hop expansion can wait. |

Use a small explicit import of the allowed notes initially, not a Git-diff incremental engine. Git history already retains old note revisions; do not maintain a second historical database. A changed source scope must be explicit so a partial scan cannot silently delete unrelated notes. Exact schema and signatures remain implementation decisions after engine selection.

## Reuse rather than recreate primitives

Reuse first: choose suitable, maintained crates and frameworks to minimize the code and ongoing maintenance Undercar owns. Prefer supported capabilities and established conventions over custom plumbing. Assess integration effort, dependency updates and operational burden as well as source-line count; fewer dependencies or a shorter binary implementation are not goals by themselves. Keep custom code focused on record conventions, Git provenance and connecting components. This principle also keeps supported Basic Memory reuse in consideration; assembling Rust crates is not automatically less work.

Use PostgreSQL's [full-text search](https://www.postgresql.org/docs/17/textsearch-intro.html), a maintained Rust PostgreSQL library and native [Git object reads](https://git-scm.com/docs/git-show). [SQLx](https://github.com/transact-rs/sqlx) is one PostgreSQL-library candidate; [pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark) is a Markdown-parser candidate if structured Markdown parsing proves necessary. These are discovery references, not selected or pinned dependencies. Plain full-note indexing may need only frontmatter parsing; do not add a Markdown AST just to store text. Evaluate a maintained YAML/frontmatter parser for duplicate-key handling, limits, supported syntax and licence before adopting it; do not write our own YAML parser.

Crate options to evaluate within this same boundary:

| Candidate | Possible use |
| --- | --- |
| [SQLx](https://docs.rs/sqlx/latest/sqlx/) | PostgreSQL access and transactions. |
| [clap](https://docs.rs/clap/latest/clap/) | Preferred CLI candidate for argument parsing and generated help; select and pin a version before implementation. |
| [gray_matter](https://docs.rs/gray_matter/latest/gray_matter/) | Frontmatter extraction; YAML behavior must meet the parser requirements above. |
| [sha2](https://docs.rs/sha2/latest/sha2/) | SHA-256 source-content hashes. |
| [tempfile](https://docs.rs/tempfile/latest/tempfile/) | Temporary directories for isolated filesystem fixtures. |

Clap is the preferred CLI candidate; the other options remain candidates to evaluate. No dependency has been vetted for this implementation, installed or version-pinned. Evaluate only what the small CLI needs, including maintenance, licence, compatibility and required behavior, before choosing dependency versions. Keep native Git reads and PostgreSQL full-text search; no additional Git library, search engine or Markdown AST is required by this shortlist. Crates do not remove our responsibility for identity, provenance, scoped updates or manual Git verification.

For a later, separately authorized service, [Axum](https://docs.rs/axum/latest/axum/) is an HTTP framework candidate and the official [Rust MCP SDK](https://github.com/modelcontextprotocol/rust-sdk) is a protocol integration candidate. Evaluate them only when those capabilities are needed; neither expands the current CLI scope or selects a dependency now.

No embeddings, model provider, semantic reranker or vector search in the minimal Rust candidate. A pgvector-capable database image may be reused for a future test, but this Rust text-only path need not initialize vector storage. This differs from the pinned Basic Memory default PostgreSQL initialization described in UN-00-06-00-320-002. Optional semantic work remains later and independently authorized.

## Build and maintenance comparison

| Responsibility | Reuse Basic Memory | Minimal Rust alternative |
| --- | --- | --- |
| Evidence now | Corrected PostgreSQL text-only CLI fixture passed in [UN-00-06-00-320-003](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/00-common/UN-00-06-00-320-003-basic-memory-postgres-fit.md); small corpus only. | No code or runtime evidence. [UN-00-06-00-320-001](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/00-common/UN-00-06-00-320-001-postgres-pgvector.md) proves database primitives only. |
| Notes and retrieval | Existing parser, indexer, search/read interfaces and native relationships. We map our records through supported interfaces and test their semantics. | We implement and maintain the six responsibilities above, including parser edge cases, filters, deletion and error handling. |
| Git authority | We own derived copies, approved source selection, provenance mapping and manual verification. Native metadata may change derived files. | We own approved source reads, provenance and verification; a read-only importer can avoid rewriting/exporting an editable note copy. That behavior still needs tests. |
| Links and identity | Custom metadata retention is tested; authored-ID uniqueness and canonical YAML link interpretation are not automatic guarantees. | Simpler explicit rules are possible, but enforcing them and preserving them across upgrades becomes our responsibility. No inference-based graph. |
| Dependencies and operations | Python runtime/dependencies plus PostgreSQL/pgvector, supported configuration and upstream migration behavior; a Rust component may still be needed for Undercar-owned functions. | Rust binary plus Git and PostgreSQL; Rust dependency/toolchain updates, database schema migrations and index rebuild/recovery are ours. Fewer runtimes do not prove lower total maintenance. |
| Upgrades and regressions | Monitor upstream changes and repeat focused compatibility checks. Prefer a small supported configuration or upstream contribution over a fork. | Own every retrieval regression, migration and fixture. Parser/driver upgrades, malformed inputs, stale citations and wrong-scope deletion need continued attention. |
| Deferred integration | MCP/client authentication, policy, rollout and operations remain unproven for our setup. | The same work remains, plus a future tool/API surface if native CLI proves useful. Do not count those costs as solved by Rust. |

Basic Memory requires less new engine code for the tested CLI path. Rust offers tighter control over a deliberately smaller contract and can avoid model-related runtime dependencies, but shifts engine maintenance to us. These are engineering judgments, not measured delivery-time, speed, token or cost estimates. Language preference alone does not invalidate the successful Basic Memory trial.

## Bounded implementation candidate, only if selected

1. Git input and parsing: the same three-note/two-revision fixture, optional-header handling and explicit provenance; no database or network exposure yet.
2. PostgreSQL import and native CLI search/read: exact filters, bounded output and transactional update/delete behavior using ordinary database primitives.
3. One fixture comparison with Basic Memory's documented outcomes and native search, followed by an adopt/defer decision. No repeated same-question model sessions or semantic benchmark.

Future acceptance must demonstrate source-byte preservation; correct authored metadata/unknown-state handling; rename/edit/delete and old Git citations; rejection of duplicate IDs and malformed input without partial publication; scope-limited deletion; accurate exact/text retrieval; explicit stale/invalid-citation handling; and cleanup/rebuild of the disposable index. Citation verification remains manual and must not be described as automatic trust. No Rust check has run and no stage is complete.

## Decision before implementation

Choose either supported Basic Memory integration or this bounded Rust candidate; do not implement both engines in parallel. For Rust, explicitly accept ongoing parser/index/schema ownership and the exclusions above. For Basic Memory, accept the separate Python component and keep unmet guarantees visible. Review the resulting source contract and dependency pins before code work. If neither offers enough benefit over native search, keep the current pilot. This proposal does not activate the broader custom-engine roadmap or authorize a Basic Memory fork/rewrite.
