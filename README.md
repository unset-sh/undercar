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
  <a href="#ask-from-an-agent">Use it from an agent</a> ·
  <a href="#agent-guidance">Agent guidance</a> ·
  <a href="docs/local-installation.md">Install the bundle</a>
</p>

Give undercar a commit, the files it may read and a question. The Rust CLI returns passages you can check
against that revision. You can also use the [guidance bundle](#agent-guidance) on its own.

## Set up a repository

```sh
cargo install --locked --path .    # once, from this repository
undercar install tools             # once: ripgrep, ast-grep, gh, jq and prek, where they are missing
undercar init                      # in your repository: shows the changes and asks. It commits nothing
undercar status                    # whether everything works
undercar upgrade                   # after a new version of Undercar: shows what changes and asks
undercar tools                     # checks and code search, for agents to use
undercar hooks                     # what runs by itself, such as before a commit
undercar import hooks REPOSITORY   # hooks of another repository, each with your yes
undercar remove                    # shows what takes it out again, and asks. The notes stay
```

At a terminal, a command that changes your setup shows the changes and asks once. In a script, add `--yes`. Without it, nothing changes. `import` always needs a person.

[This note](https://github.com/unset-sh/undercar/blob/undercar/notes/04-interfaces/UN-04-02-01-010-001-undercar-set-up-repository-taken.md) lists what each one changes. `undercar archive CODE` retires a single note without deleting it. [Another](https://github.com/unset-sh/undercar/blob/undercar/rules/00-common/UN-00-06-00-520-001-undercar-offer-existing-tools-agents.md) explains the tools, and [a third](https://github.com/unset-sh/undercar/blob/undercar/rules/00-common/UN-00-06-00-520-003-hooks-undercar-set-up-runs.md) the hooks. [A fourth](https://github.com/unset-sh/undercar/blob/undercar/rules/00-common/UN-00-06-00-520-004-person-take-over-hooks-another.md) explains `import`, and [a fifth](https://github.com/unset-sh/undercar/blob/undercar/rules/00-common/UN-00-06-00-520-005-programs-agents-need-get-onto.md) `install`.

## Ask from an agent

An agent runs these as commands. `undercar init` tells it about `search`, `links` and `check`:

```sh
undercar overview                                  # the topics, and what is out of date
undercar search "why is a note left out?"          # notes, documents and code
undercar read UN-00-04-00-220-001                  # or a path, lines, function or PATH@COMMIT
undercar links src/find.rs                         # what is known about a file
undercar check --since origin/main                 # what your change made out of date
```

They need no setup or path list, and they include uncommitted files. [The design](https://github.com/unset-sh/undercar/blob/undercar/notes/04-interfaces/UN-04-01-01-010-001-agents-ask-undercar.md) explains what an answer promises.

An agent rarely has to call anything. A hook that `undercar init` adds shows unfinished work and the rules for a task when an agent starts, and the rules, decisions and planned work about a file when it first opens that file. It also says when another branch changed the same file. [This note](https://github.com/unset-sh/undercar/blob/undercar/notes/04-interfaces/UN-04-01-01-010-002-agent-see-without-asking.md) says when it stays silent.

## See what agents do, and improve it

```sh
undercar watch                                     # what agents do here, as it happens
undercar log                                       # which notes they were shown, what they lacked, what failed
undercar log --csv                                 # every event, for a spreadsheet or another program
undercar sync                                      # also collects the logs of other machines, once that is on
```

The hook writes one CSV file per session, on your machine. It names files, notes and programs, and leaves out code, prompts, whole commands and output. To collect the logs of several machines and of agents in the cloud, add this to `.undercar.toml`. It is off by default:

```toml
[log]
share = "github.com/OWNER/PRIVATE-REPOSITORY"      # or "origin", which everyone can read if this repository is public
```

They go to the branch `undercar/logs` there, after `undercar sync` ran once on that machine. [This note](https://github.com/unset-sh/undercar/blob/undercar/rules/04-interfaces/UN-04-02-01-040-002-someone-see-agents-use-undercar.md) says exactly what is in them.

## See what a file is linked to

From any folder of a Git repository, with no setup:

```sh
cargo run --locked -- links src/task.rs            # or PATH:START-END, PATH#function, a note's code
cargo run --locked -- check --since origin/main    # broken links and outdated citations
cargo run --locked -- repin                        # follow cited text that only moved
```

`links` shows what cites a file and what it cites, with uncommitted files included. A citation pinned to a commit is labeled exact, moved, changed, gone or unverified. [This note](https://github.com/unset-sh/undercar/blob/undercar/notes/03-collection/UN-03-02-01-010-002-local-link-index.md) explains the labels. `check` exits with 1 only for broken names and links. `repin` edits notes and never commits. It leaves tests, results and old notes alone unless you name the file. Add `--at COMMIT` to `links` or `check` to read a commit instead of the checkout.

`links` ends with facts from Git and from reports that your tools wrote: how often the code changed, whether tests run it, what fails there, and what a security or lint tool found. Undercar finds `coverage.lcov`, `coverage.json`, `junit.xml`, `results.sarif` and [a few more](src/reports.rs). Name others in `.undercar.toml`, such as `reports = ["build/coverage.lcov"]`. [This note](https://github.com/unset-sh/undercar/blob/undercar/rules/03-collection/UN-03-03-01-040-002-facts-about-code-reach-agent.md) explains the facts. It also names the closest tests of a file, and the command that runs them.

```sh
undercar links src/task.rs --dot                   # a small graph around it, with calls
undercar links src/main.rs --to src/task.rs        # how one place reaches another
undercar links src/task.rs --tag cites,outdated    # only some links
undercar links --dot | dot -Tsvg > links.svg       # the whole repository, with Graphviz
```

[This note](https://github.com/unset-sh/undercar/blob/undercar/rules/03-collection/UN-03-04-01-040-001-links-form-graph.md) explains the graph and its tags.

### Connect other repositories

Undercar reads only this repository until a person connects another one:

```sh
undercar connect ../agent-kit                    # a clone you already have
undercar connect github.com/unset-sh/agent-kit   # or a copy that Undercar keeps
undercar connect github                          # issues and pull requests of this repository, through gh
undercar status                                  # what is connected, and how old it is
undercar sync                                    # fetch all of them
```

`links` and `check` then follow citations into them. `sync` never changes a branch or a file. [The design](https://github.com/unset-sh/undercar/blob/undercar/notes/03-collection/UN-03-05-01-010-001-agents-read-other-repositories.md) explains the limits.

## Search a local Git snapshot

From the repository root, use the pinned Rust toolchain. A partial clone needs Git 2.45 or newer. The first build needs the locked crates. Search itself uses only local objects.

```sh
cargo run --locked -- --repo unset-sh/undercar \
  --commit 232d4f08ec2a4eeafec57627f67df5b9bf20974c \
  --path docs/local-installation.md \
  "What do I save from a bundle install so I can roll back after an upgrade?"
```

Repeat `--path` for each approved Markdown file. Supply more quoted questions to reuse the in-memory index. The caller supplies the repository label and approves the paths. Check that the label matches the checkout. The CLI reads the specified full commit, ignoring local edits. It rejects missing and non-regular inputs.

Each output line is JSON for one question. Hits contain verbatim text, a path and inclusive one-based lines. Check the cited revision manually, for example with `git show 232d4f08ec2a4eeafec57627f67df5b9bf20974c:docs/local-installation.md | cat -n`. The [development run](docs/plan.md#local-retrieval-and-evaluation-dataset) used all four dataset paths, so rankings can differ from this single-file example.

A standalone file path or note code selects passages in source order. Questions mentioning an ID or path use Tantivy BM25. In this mode only simple top-level `ata` and `status` fields in a closed opening front matter block are supported. Unclosed blocks supply neither field. Treat results as candidates requiring review. An empty hits array indicates no matches. The CLI groups Markdown blocks up to 4,096 bytes. Larger indivisible blocks can stand alone up to the response limit. Blocks exceeding it are reported on stderr. The limit is three passages and 8,192 source bytes excluding line endings and JSON metadata.

To rerun the [development question batch](docs/plan.md#development-task-batches) offline and refresh its CSV results, check out `4dba147`, the last commit with the earlier note format, and run `python3 scripts/evaluate-development.py` after the initial build. Verify the evidence manually against Git.

For local checks run `cargo fmt --all -- --check`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`.

### Search documents and notes together

Use `--unified` with explicitly approved Markdown at one reviewed commit. For example, from the repository root:

```sh
cargo run --locked --offline -- --unified --repo unset-sh/undercar \
  --commit "$(git rev-parse HEAD)" \
  --path README.md --path undercar/02-retrieval/UN-02-00-00-520-001-search-methods-were-tried-bm25.md \
  -- "Which search methods were tried, and why does BM25 stay?"
```

Headerless documents must be approved in full. An opening line containing only `---` requires a valid structured note. A longer Markdown divider such as `----` is ordinary document content. Invalid headers fail the request. The CLI checks note visibility before ranking. Use `--structured` for a notes-only scope where missing headers must fail.

One BM25 ranking mixes document passages with eligible notes. At the first ranked note, try its whole text and direct links in order. Skip other note candidates and continue through matching document passages. Hits carry `source_type` (`document` or `note`). All share three slots and 8,192 source bytes. A skipped hit due to either limit sets `incomplete`. Check support manually even when it is false. Embedded code references remain text and never trigger extra reads.

At `4dba147`, run `python3 scripts/evaluate-development.py EVAL-016` to refresh the [mixed development batch](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-00-00-320-006-development-retrieval.md).

### Assemble development context

Use `--task` for a development decision. Supply at least one approved Markdown path. Omit `--code` for document-only selection. Add it once per separately approved Rust, Python or TypeScript file when implementation evidence is allowed.

```sh
cargo run --locked --offline -- --task --repo unset-sh/undercar \
  --commit "$(git rev-parse HEAD)" \
  --path README.md --code src/notes.rs --code tests/retrieval.rs \
  -- "Which tests cover the exact UTF-8 byte limit?"
```

The selector preserves the leading BM25 pair and prefers complementary terms for the third candidate. Rationale questions favor matching evaluation, research and decision notes there. Location or test cues enable lexical search of approved Git blobs at the same revision. Up to one code range (two for tests) comes first. Each uses at most 64 lines and may contain part of a function. Check the inclusive lines manually. Code, notes and passages share three hits, 8,192 source bytes and one note hop. No recursive source discovery or execution occurs.

At `4dba147`, run `python3 scripts/evaluate-development.py EVAL-017` for the [three-way comparison](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/02-retrieval/UN-02-03-01-320-001-task-context.md). Existing evaluation commands retain their original modes.

### Follow code references in either direction

From the repository root, approve the notes and one code file at their own full Git commits. These notes are archived now, so the example names a commit where they were current. This [UN-01-03-01-310-001](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/01-notes/UN-01-03-01-310-001-code-annotations.md) example finds notes about the missing-path check.

```sh
cargo run --locked --offline -- --repo unset-sh/undercar \
  --commit 85a866aec4dba7a5638afba5c38fc345aaf15f9a \
  --path undercar/02-retrieval/UN-02-03-01-020-001-code-search.md \
  --path undercar/02-retrieval/UN-02-03-01-030-001-code-eligibility.md \
  --path undercar/02-retrieval/UN-02-03-01-030-002-code-loading.md \
  --code-commit 4dba147eedc59431905e892733faa046d8339215 \
  --code src/lib.rs --refs-at 32-35
```

- `--refs-at START-END` returns each overlapping note body once without YAML. Both references match here. Choose the notes that support your question.
- Replace `--refs-at 32-35` with `--refs-from UN-02-03-01-030-001` to read the cited code at lines 20–44.

The JSON field `note` cites the returned body or the header declaring the code span at `commit`. Each `code_ranges` pair cites matching lines in `code_path` at `code_commit`. All ranges are one-based and inclusive. Verify the repository label, permissions and cited text manually against Git.

Only visible current notes and exact repository, revision and path matches qualify. Include related notes for visibility checks. The lookup follows one code reference hop and never expands related notes. These CLI modes share an 8,192-byte source limit per request, excluding line endings. They skip whole hits that cannot fit and set `incomplete`. Ordinary search and note reads keep their three-hit cap.

### Create and move notes

`undercar codes` lists the components and types, and [the naming standard](https://github.com/unset-sh/undercar/blob/undercar/rules/00-common/UN-00-01-00-230-001-naming-standard.md) explains the names. Search first. If a note already answers the question, update it.

```sh
undercar new 02-03-01 design "How should code search rank test files?" \
  --based-on UN-02-00-00-040-001 --file src/task.rs
undercar move UN-02-03-01-040-001 02-00-00
undercar codes --write
```

- `new` creates a note with the next free number from the template of its type in [undercar/templates](https://github.com/unset-sh/undercar/tree/undercar/rules/templates), which you can change. `--file` names what the note is about: a path, a folder, a pattern or `PATH#NAME`. `--based-on` needs the code of an existing note. `--by` names who decided, if not whoever runs the command.
- `move` gives a note a new code, renames its files and updates every mention. Links to old commits and recorded CSV or JSON data stay as they are, and the command lists what it left.
- `list` prints the notes, and `list --tag security` or `--type 220` only some of them. A new tag needs one line under `[tags]` in `.undercar.toml`.
- `codes` prints the list of components, types and tags. Use `--write` after changing `.undercar.toml`.

The commands edit files in the checkout, print what they changed and never commit. Review the result with `git diff`. `cargo test` checks every note against the rules that stop a merge.

### Give the notes a branch of their own

This keeps the history of the code free of notes. It is off by default. This repository uses it.

```sh
undercar branch                          # moves the folder to undercar/notes and undercar/rules, on this machine only
undercar save "Why the note changed"     # shares notes, and puts a changed rule on a branch for a person's yes
undercar approve                         # shows changed rules and asks you, where there is no GitHub pull request
undercar read CODE --history             # every version of a note, with its reason
```

`undercar branch` prints what to push and which protection to set on the server. After that, `undercar sync` or the first tool call of an agent creates the folder in a fresh clone. [This note](https://github.com/unset-sh/undercar/blob/undercar/rules/01-notes/UN-01-02-01-040-003-notes-live-branch-their-own.md) explains how this works without GitHub or without a server, which notes need a person's yes, and what the move does not solve.

### Look up a structured note

Use `--note CODE` instead of a question. For example, in a checkout with three approved [structured notes](https://github.com/unset-sh/undercar/blob/undercar/rules/00-common/UN-00-01-00-230-001-naming-standard.md#the-header) and a proposed map, run this after reviewing the commit and paths.

```sh
undercar --repo unset-sh/undercar --commit "$(git rev-parse HEAD)" \
  --path a.md --path b.md --path map.md --note UN-02-04-01-210-001 --include-status proposed
```

The first hit is the complete note. Direct `based_on` targets follow once each in header order. A linked hit’s `relation` is its declared label or null. Starting at a map can return its members. Starting at a member never traverses through the map. All hits share the same three-hit and 8,192-byte limit, including YAML. Check every returned range against Git.

Only `current` status qualify by default. Repeat `--include-status` to allow proposed or archived records. The type comes from the code, as `undercar codes` lists it. Duplicate codes, invalid required fields and invalid relationship labels fail the lookup.

Before returning raw headers, the CLI checks visibility along declared `based_on` links, including links beyond the first hop. A missing or ineligible target anywhere along those links withholds the entire result so a referring header cannot reveal a withheld ID. Only direct links contribute hits. An unavailable or oversized starting note returns no hits. Check `incomplete` for omissions.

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

Expect `UN-01-01-01-410-001` for this first observation. The registered components are Atomic Notes (`01-01-01`, including REF preview) and BM25 (`02-02-01`). Choose the affected component. A Clippy observation always carries evidence code `420`.

Check both citations with `git show "$pin:src/notes/refs/preview.rs"` and `git show "$pin:tests/retrieval.rs"`. The [record](https://github.com/unset-sh/undercar/blob/undercar/notes/03-collection/UN-03-03-01-010-001-local-evidence.md) includes the caller's repository label, paths and declared relationships. Use non-sensitive labels and a trusted database. Keep the directory for another read or discard it after review.

## Agent guidance

Start at [AGENTS.md](AGENTS.md). The [working contract](guidance/contract.md) defines shared boundaries; the [router](guidance/router.md) selects Ponytail and on-demand guidance. Only Investigation and Resume/handoff are custom skills.

The guidance bundle works locally without the Rust CLI, services, or a database. A [local bundle installer](docs/local-installation.md) can copy pinned guidance into an explicit directory; it does not configure clients or migrate repositories. Claude has a thin [entrypoint](CLAUDE.md); other clients should read AGENTS.md through their supported repository-instruction mechanism. Actual discovery and behavior have not yet been verified across Codex, Claude Code and Cursor. No global client settings are changed.

The [design](docs/design.md) and [implementation plan](docs/plan.md) describe the next stages and current progress. They were transferred from agent-kit PR #63 with pinned source/evidence links. Local guidance is merged; services and cross-client acceptance remain future work.

Ponytail is vendored at a fixed revision with its MIT notice; see [provenance](vendor/ponytail/PROVENANCE.md). A repository-wide licence has not yet been selected. Third-party files retain their own licence.
