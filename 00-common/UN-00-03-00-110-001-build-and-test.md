---
id: 01a29fac-8bd6-72be-a785-6ca2280dcb93
code: UN-00-03-00-110-001
title: "How do I build Undercar and prove that a change works?"
status: current
by: agent
files: [.github/workflows/ci.yml, rust-toolchain.toml]
based_on: [UN-00-01-00-230-001]
---

# How do I build Undercar and prove that a change works?

## Prerequisites

- Rust, in the version that `rust-toolchain.toml` names. `rustup` installs it.
- Git. In a partial clone it has to be 2.45 or newer, because an older one cannot be told to leave missing objects alone. Version 2.43 passes all Rust tests in a full clone.
- The full history. In a shallow clone, tests that read old commits fail, and `undercar new` could reuse the number of a deleted note.

## Procedure

Run these from the repository root. `undercar sync` brings the notes, which the tests read. All of them must pass.

```sh
undercar sync
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

- `tests/repository.rs` checks this repository's own notes against [the naming standard](UN-00-01-00-230-001-naming-standard.md). It reports duplicate codes, dead links and an old `undercar/CODES.md`.
- `cargo run -- check --since origin/main` lists citations that your change made out of date. After the merge, `cargo run -- repin` updates the ones whose text only moved. Before the merge they would point to a commit that a squash removes from `main`.
- After a change to `.undercar.toml` or to the types, run `cargo run -- codes --write`.
- To see whether tests notice a broken line, run [cargo-mutants](https://mutants.rs) with `--copy-vcs true`, because tests here read the Git history.

## If it fails or takes long

- **Many unrelated tests fail at once:** look at the free space first with `df -h .`. A full disk looks like broken tests, because each test writes a repository of its own. `cargo clean` frees the most.
- **`tests/branch.rs` takes minutes** in a debug build, 4 of them on 23 December 2026, because it starts Git very often. While you work, run only the tests of what you changed, such as `cargo test --locked --test hook`, and everything once at the end.

## In CI

[The workflow](../../.github/workflows/ci.yml) runs these commands and `undercar check` on every pull request. Broken names and links fail it. Notes that the change made out of date bring up a warning and are listed in the run's summary. Run the commands yourself first, because that is faster.

## What the checks don't show

They don't show that a note is right, or that an agent finds what it needs.
