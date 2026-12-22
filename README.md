<h1 align="center">
  <picture>
    <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/readme/undercar-mobile-dark.png">
    <source media="(max-width: 600px)" srcset="docs/readme/undercar-mobile-light.png">
    <source media="(prefers-color-scheme: dark)" srcset="docs/readme/undercar-dark.png">
    <img src="docs/readme/undercar-light.png" width="100%" alt="undercar">
  </picture>
</h1>

<p align="center"><strong>Search a local Git revision and trace each result to a file and line range.</strong></p>
<p align="center">
  <a href="#search-a-local-git-snapshot">Rust example</a> ·
  <a href="#use-local-mcp-over-stdio">Local MCP</a> ·
  <a href="#agent-guidance">Agent guidance</a> ·
  <a href="docs/local-installation.md">Install the bundle</a>
</p>

Give undercar a commit, the files it may read and a question. The Rust CLI returns passages you can check
against that revision. You can also use the [guidance bundle](#agent-guidance) on its own.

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

A standalone file path or note ID selects passages in source order. Questions mentioning an ID or path use Tantivy BM25. In this mode only simple top-level `id` and `status` fields in a closed opening front matter block are supported. Unclosed blocks supply neither field. Treat results as candidates requiring review. An empty hits array indicates no matches. The CLI groups Markdown blocks up to 4,096 bytes. Larger indivisible blocks can stand alone up to the response limit. Blocks exceeding it are reported on stderr. The limit is three passages and 8,192 source bytes excluding line endings and JSON metadata.

To rerun the [development question batch](docs/plan.md#development-task-batches) offline and refresh its CSV results, run `python3 scripts/evaluate-development.py` after the initial build. Verify the evidence manually against Git.

For local checks run `cargo fmt --all -- --check`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`.

### Search documents and notes together

Use `--unified` with explicitly approved Markdown at one reviewed commit. For example, from the repository root:

```sh
cargo run --locked --offline -- --unified --repo unset-sh/undercar \
  --commit 2637712f3f14702cee3eef8cb8a09c552bec8bb8 \
  --path README.md --path docs/evaluations/EVAL-015-development-retrieval.md \
  -- "What did the first development batch establish?"
```

Headerless documents must be approved in full. An opening line containing only `---` requires a valid structured note. A longer Markdown divider such as `----` is ordinary document content. Invalid headers fail the request. The CLI checks note visibility before ranking. Use `--structured` for a notes-only scope where missing headers must fail.

One BM25 ranking mixes document passages with eligible notes. At the first ranked note, try its whole text and direct links in order. Skip other note candidates and continue through matching document passages. Hits carry `source_type` (`document` or `note`). All share three slots and 8,192 source bytes. A skipped hit due to either limit sets `incomplete`. Check support manually even when it is false. Embedded code references remain text and never trigger extra reads.

Run `python3 scripts/evaluate-development.py EVAL-016` to refresh the [mixed development batch](docs/evaluations/EVAL-016-development-retrieval.md).

### Assemble development context

Use `--task` for a development decision. Supply at least one approved Markdown path. Omit `--code` for document-only selection. Add it once per separately approved Rust, Python or TypeScript file when implementation evidence is allowed.

```sh
cargo run --locked --offline -- --task --repo unset-sh/undercar \
  --commit 2637712f3f14702cee3eef8cb8a09c552bec8bb8 \
  --path README.md --code src/notes.rs --code tests/retrieval.rs \
  -- "Which tests cover the exact UTF-8 byte limit?"
```

The selector preserves the leading BM25 pair and prefers complementary terms for the third candidate. Rationale questions favor matching evaluation, research and decision notes there. Location or test cues enable lexical search of approved Git blobs at the same revision. Up to one code range (two for tests) comes first. Each uses at most 64 lines and may contain part of a function. Check the inclusive lines manually. Code, notes and passages share three hits, 8,192 source bytes and one note hop. No recursive source discovery or execution occurs.

Run `python3 scripts/evaluate-development.py EVAL-017` for the [three-way comparison](docs/evaluations/EVAL-017-task-context.md). Existing evaluation commands retain their original modes.

### Follow code references in either direction

From the repository root, approve the notes and one code file at their own full Git commits. This [TEST-007](docs/notes/TEST-007-code-annotations.md) example finds notes about the missing-path check.

```sh
cargo run --locked --offline -- --repo unset-sh/undercar \
  --commit 978eaabc54196d975757da15f97b1c5de2a2c0ed \
  --path docs/notes/GRAPH-002-code-search.md \
  --path docs/notes/REF-001-code-eligibility.md \
  --path docs/notes/REF-002-code-loading.md \
  --code-commit 55c94e27d72300284ac708f77f64c910f7f69903 \
  --code src/main.rs --refs-at 52-55
```

- `--refs-at START-END` returns each overlapping note body once without YAML. Both references match here. Choose the notes that support your question.
- Replace `--refs-at 52-55` with `--refs-from REF-001` to read the cited code at lines 40–64.

The JSON field `note` cites the returned body or the header declaring the code span at `commit`. Each `code_ranges` pair cites matching lines in `code_path` at `code_commit`. All ranges are one-based and inclusive. Verify the repository label, permissions and cited text manually against Git.

Only visible current notes and exact repository, revision and path matches qualify. Include related notes for visibility checks. The lookup follows one code reference hop and never expands related notes. These CLI modes share an 8,192-byte source limit per request, excluding line endings. They skip whole hits that cannot fit and set `incomplete`. Ordinary search and note reads keep their three-hit cap.

### Preview a single REF note

Use retrieval first to identify the owner. Resolve ambiguous matches before choosing `new` or a specific REF ID. Preview reads Markdown from stdin and prints a unified diff for review. It leaves the worktree and Git unchanged. Errors produce no patch.

For a new note, provide a `# Title`, a body and one approved code range. This [TEST-009](docs/notes/TEST-009-single-note-authoring.md) example uses the same revision for notes and code.

```sh
pin=b4f47188de01d8a74d99f9d2a443fe09a3a924aa
cargo run --locked --offline -- --repo unset-sh/undercar --commit "$pin" \
  --notes-dir docs/notes --preview-ref new \
  --code src/main.rs --code-commit "$pin" --lines 27-40 <<'EOF'
# How does Undercar keep Git object reads local?

The Git helper disables lazy fetching and replacement objects [S1].
EOF
```

For a new draft, optionally add `--tag code-search`, `--related REF-001` or both before the heredoc. Each option is allowed once. Choose a nonblank single-line tag and a current note visible in the approved directory, including its linked notes. Omitted fields stay absent. The CLI writes the link only into the proposed diff.

For an edit, use `--preview-ref REF-001`, omit `--lines`, `--tag` and `--related`, and supply the **entire replacement body** after the YAML delimiter, including the heading. Keep the notes pin above and use `--code src/main.rs --code-commit 55c94e27d72300284ac708f77f64c910f7f69903` for this note. The original path and header stay byte-for-byte intact. Only current or proposed REFs with all code citations in one approved file at one commit qualify.

Approve the entire flat directory before use. Preview checks direct `.md` files at the notes commit for duplicate IDs and derives the next REF number there. Include linked notes required for visibility. IDs are provisional. Check other directories, local changes and newer revisions for conflicts before applying a patch. Review tags, links, readership and decisions manually. Verify claims against the exact Git lines.

### Use local MCP over stdio

Build with the optional `mcp` feature. Have the client launch the binary in the checkout with a reviewed commit and explicit paths. For example, the [TEST-003](docs/notes/TEST-003-local-mcp.md) fixture uses the following commands.

```sh
cargo build --locked --features mcp
target/debug/undercar --mcp --repo unset-sh/undercar \
  --commit 1ec0ce4861c6dbd825f2558d4824324f1c5d29be \
  --path docs/notes/GRAPH-002-code-search.md \
  --path docs/notes/REF-001-code-eligibility.md \
  --path docs/notes/REF-002-code-loading.md \
  --path README.md --code src/main.rs
```

`search(question)` runs task search. `read(id)` looks up a current note and its direct links. Each returns CLI JSON as structured output with up to three hits, 8,192 source bytes and one hop. Clients cannot change the scope or include other statuses. Verify citations against Git and check `incomplete` before answering.

By default only these two tools are available. To enable [code references](docs/notes/TEST-008-mcp-code-refs.md), launch with structured note paths and both `--refs-code FILE` and `--code-commit SHA`. This approves one file for annotations. Search independently requires `--code` to read code at the note commit.

```sh
target/debug/undercar --mcp --repo unset-sh/undercar \
  --commit 978eaabc54196d975757da15f97b1c5de2a2c0ed \
  --path docs/notes/GRAPH-002-code-search.md \
  --path docs/notes/REF-001-code-eligibility.md \
  --path docs/notes/REF-002-code-loading.md \
  --refs-code src/main.rs --code-commit 55c94e27d72300284ac708f77f64c910f7f69903
```

- `refs_from(id)` returns the code spans cited by a visible current note.
- `refs_at(start, end)` returns each overlapping note body once with all matching ranges. Lines are one-based and inclusive.

Both use the [CLI citation format and limits](#follow-code-references-in-either-direction) with one hop, 8,192 source bytes and no fixed hit count. A different code commit cannot move a citation to new lines. Verify both pins manually against Git.

The process exits when the client closes stdin. Run `python3 scripts/check-mcp.py` after building with the fixture commits available locally to reproduce both offline comparisons.

### Look up a structured note

Use `--note ID` instead of a question. For example, in a checkout with three approved [structured notes](docs/note-templates/README.md#shared-header) and a proposed map, run this after reviewing the commit and paths.

```sh
undercar --repo unset-sh/undercar --commit "$(git rev-parse HEAD)" \
  --path a.md --path b.md --path map.md --note SPEC-001 --include-status proposed
```

The first hit is the complete note. Direct `related` targets follow once each in header order. A linked hit’s `relation` is its declared label or null. Starting at a map can return its members. Starting at a member never traverses through the map. All hits share the same three-hit and 8,192-byte limit, including YAML. Check every returned range against Git.

Only exact repository scope and `current` status qualify by default. Repeat `--include-status` to allow proposed, historical or superseded records. Known prefixes must match their [document kinds](docs/design.md#document-categories-and-repository-routing). Custom prefixes remain valid. `STRUCT` is reserved for derived graphs. Duplicate IDs, invalid required fields and invalid relationship labels fail the lookup.

Before returning raw headers, the CLI checks visibility along declared `related` links, including links beyond the first hop. A missing or ineligible target anywhere along those links withholds the entire result so a referring header cannot reveal a withheld ID. Only direct links contribute hits. An unavailable or oversized starting note returns no hits. Check `incomplete` for omissions.

The caller must verify freshness and approve the entire raw content of every path for the reader, including prose, tags and citations. The local CLI checks declared links within this snapshot. It cannot detect sensitive text or remote revocations. It never fetches sources or code references.

### Search structured notes by question

With the same approved files, use `--structured` when you know the question but not the ID.

```sh
undercar --repo unset-sh/undercar --commit "$(git rev-parse HEAD)" \
  --path a.md --path b.md --path map.md --structured --include-status proposed \
  "How does rollback work?"
```

The CLI checks visibility before indexing, ranks eligible passages with BM25 and uses the best match’s parsed note ID for whole-note lookup. The JSON preserves the original question. Only the winning note and its direct links share the three-hit, 8,192-byte budget. An empty result with `incomplete: false` means no eligible passage matched. Structured search ranks even indivisible blocks above 8,192 bytes. If the winning note exceeds the budget, the result is empty with `incomplete: true`. The CLI never substitutes a lower-ranked note. Verify the cited Git lines manually.

See the [proposed retrieval-to-answer workflow](docs/plan.md#answer-from-structured-retrieval) for the agent prompt, citation checks and how to handle missing evidence.

## Inspect one Clippy warning

Build the optional importer in Undercar. Run the following example from the repository root with the pinned toolchain and cached crates. Use a private temporary directory outside the checkout. Only run Clippy on trusted sources because Cargo can execute build scripts.

```bash
set -eo pipefail
cargo build --locked --offline --features evidence --bin undercar-evidence
tmp=$(mktemp -d)
pin=eaebfa40773e8960ff223022414c2eb7bfd50790
git archive "$pin" Cargo.toml Cargo.lock rust-toolchain.toml src tests/retrieval.rs | tar -x -C "$tmp"
args=(--db "$tmp/evidence.db" --project UN --repo unset-sh/undercar
      --commit "$pin" --at src/notes/refs/preview.rs:11)
(cd "$tmp" && cargo clippy --locked --offline --message-format=json -- -W clippy::unwrap_used) |
  target/debug/undercar-evidence ingest "${args[@]}" --component 01-01-01 \
    --test tests/retrieval.rs:889 --clippy "$(cargo clippy -V | cut -d' ' -f2)"
target/debug/undercar-evidence context "${args[@]}"
```

Use a fresh database path. The optional feature builds the [v1 schema](proto/undercar/knowledge/v1/record.proto) with a bundled Protobuf compiler. The CLI refuses older unmarked, unknown or incompatible stores, including earlier v1 drafts without ATA reservations. Keep the previous binary and database together if you need to read old results.

Expect `UN-01-01-01-420-001` for this first observation. The registered components are Atomic Notes (`01-01-01`, including REF preview) and BM25 (`02-02-01`). Choose the affected component. A Clippy observation always carries evidence code `420`.

Check both citations with `git show "$pin:src/notes/refs/preview.rs"` and `git show "$pin:tests/retrieval.rs"`. The [record](docs/notes/DSG-011-local-evidence.md) includes the caller's repository label, paths and declared relationships. Use non-sensitive labels and a trusted database. Keep the directory for another read or discard it after review.

## Agent guidance

Start at [AGENTS.md](AGENTS.md). The [working contract](guidance/contract.md) defines shared boundaries; the [router](guidance/router.md) selects Ponytail and on-demand guidance. Only Investigation and Resume/handoff are custom skills.

The guidance bundle works locally without the Rust CLI, services, a database or an MCP endpoint. A [local bundle installer](docs/local-installation.md) can copy pinned guidance into an explicit directory; it does not configure clients or migrate repositories. Claude has a thin [entrypoint](CLAUDE.md); other clients should read AGENTS.md through their supported repository-instruction mechanism. Actual discovery and behavior have not yet been verified across Codex, Claude Code and Cursor. No global client settings are changed.

The [design](docs/design.md) and [implementation plan](docs/plan.md) describe the next stages and current progress. They were transferred from agent-kit PR #63 with pinned source/evidence links. Local guidance is merged; services and cross-client acceptance remain future work.

Ponytail is vendored at a fixed revision with its MIT notice; see [provenance](vendor/ponytail/PROVENANCE.md). A repository-wide licence has not yet been selected. Third-party files retain their own licence.
