# Undercar

Local guidance for coding agents, with shared context and tools planned later.

Start at [AGENTS.md](AGENTS.md). The [working contract](guidance/contract.md) defines shared boundaries; the [router](guidance/router.md) selects Ponytail and on-demand guidance. Only Investigation and Resume/handoff are custom skills.

The guidance bundle works locally without the Rust CLI, services, a database or an MCP endpoint. A [local bundle installer](docs/local-installation.md) can copy pinned guidance into an explicit directory; it does not configure clients or migrate repositories. Claude has a thin [entrypoint](CLAUDE.md); other clients should read AGENTS.md through their supported repository-instruction mechanism. Actual discovery and behavior have not yet been verified across Codex, Claude Code and Cursor. No global client settings are changed.

The [design](docs/design.md) and [implementation plan](docs/plan.md) describe the next stages and current progress. They were transferred from agent-kit PR #63 with pinned source/evidence links. Local guidance is merged; services and cross-client acceptance remain future work.

Ponytail is vendored at a fixed revision with its MIT notice; see [provenance](vendor/ponytail/PROVENANCE.md). A repository-wide licence has not yet been selected. Third-party files retain their own licence.

## Search a local Git snapshot

From the repository root, use Git with `--no-lazy-fetch` support and the pinned Rust toolchain. The first build needs the locked crates. Search itself uses only local objects.

```sh
cargo run --locked -- --repo unset-sh/undercar \
  --commit 232d4f08ec2a4eeafec57627f67df5b9bf20974c \
  --path docs/local-installation.md \
  "What do I save from a bundle install so I can roll back after an upgrade?"
```

Repeat `--path` for each approved Markdown file. Supply more quoted questions to reuse the in-memory index. The caller supplies the repository label and approves the paths. Check that the label matches the checkout. The CLI reads the specified full commit, ignoring local edits. It rejects missing and non-regular inputs.

Each output line is JSON for one question. Hits contain verbatim text, a path and inclusive one-based lines. Check the cited revision manually, for example with `git show 232d4f08ec2a4eeafec57627f67df5b9bf20974c:docs/local-installation.md | cat -n`. The [development run](docs/plan.md#local-retrieval-and-evaluation-dataset) used all four dataset paths, so rankings can differ from this single-file example.

A standalone file path or note ID selects passages in source order. Questions mentioning an ID or path use Tantivy BM25. Only simple top-level `id` and `status` fields in a closed opening front matter block are supported. Unclosed blocks supply neither field. Treat results as candidates requiring review. An empty hits array indicates no matches. Oversized indivisible blocks are reported on stderr. The limit is three passages and 4,096 source bytes excluding line endings and JSON metadata.

For local checks run `cargo fmt --all -- --check`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`.
