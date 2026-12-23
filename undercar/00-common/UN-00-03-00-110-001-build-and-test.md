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
- Git 2.45 or newer, which knows `--no-lazy-fetch`. With 2.43, `links`, `check`, `status` and `search` work, but the older search and `new` say that Git is too old, and many tests fail. Version 2.51 works.
- The full history. In a shallow clone, tests that read old commits fail, and `undercar new` could reuse the number of a deleted note.

## Procedure

Run these from the repository root. All of them must pass.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
```

- `tests/repository.rs` checks this repository's own notes against [the naming standard](UN-00-01-00-230-001-naming-standard.md). It reports duplicate codes, dead links and an old `undercar/CODES.md`.
- `cargo run -- check --since origin/main` lists citations that your change made out of date. After the merge, `cargo run -- repin` updates the ones whose text only moved. Before the merge they would point to a commit that a squash removes from `main`.
- After a change to `.undercar.toml` or to the types, run `cargo run -- codes --write`.
- `tests/calls.rs` compares the MCP server with the command line. It runs with the other tests.
- After a change to the installer, run `bun test scripts/install-bundle.test.ts`.

## In CI

[The workflow](../../.github/workflows/ci.yml) runs these commands, the installer test and `undercar check` on every pull request. Broken names and links fail it. Notes that the change made out of date bring up a warning and are listed in the run's summary. Run the commands yourself first, because that is faster.

## What the checks don't show

They don't show that a note is right, or that an agent finds what it needs.
