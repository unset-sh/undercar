---
id: 01a29fac-8bd6-72be-a785-6ca2280dcb93
ata: UN-00-03-00-110-001
title: "How do I build Undercar and prove that a change works?"
status: current
scope: unset-sh/undercar
related: [UN-00-01-00-230-001, UN-00-02-00-110-001]
---

# How do I build Undercar and prove that a change works?

## Prerequisites

- Rust, in the version that `rust-toolchain.toml` names. `rustup` installs it.
- A Git that knows `--no-lazy-fetch`. Version 2.43 doesn't, and every command then fails with `unknown option: --no-lazy-fetch`. Version 2.51 works.
- The full history. In a shallow clone, tests that read old commits fail, and `undercar new` could reuse the number of a deleted note.

## Procedure

Run these from the repository root. All of them must pass.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
```

- `tests/repository.rs` checks this repository's own notes against [the naming standard](UN-00-01-00-230-001-naming-standard.md). It reports duplicate codes, dead links and an old `docs/CODES.md`.
- `cargo run -- check --since origin/main` lists citations that your change made out of date. After the merge, `cargo run -- repin` updates the ones whose text only moved. Before the merge they would point to a commit that a squash removes from `main`.
- After a change to `.undercar.toml` or to the types, run `cargo run -- codes --write`.
- After a change to the MCP server, build with `--features mcp` and run `python3 scripts/check-mcp.py`.
- After a change to the installer, run `bun test scripts/install-bundle.test.ts`.

## What the checks don't show

There is no CI, so run them yourself and say in the pull request what you ran. They don't show that a note is right, or that an agent finds what it needs. Evaluations in `docs/evaluations` cover the second question.
