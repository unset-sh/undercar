---
id: 01a29fac-8bd6-72be-a785-6ca2280dcb93
code: UN-00-03-00-110-001
title: "How do I build Undercar and test a change without waiting for all tests?"
status: current
by: agent
files: [src, .github/workflows/ci.yml, rust-toolchain.toml]
based_on: [UN-00-01-00-230-001]
---

# How do I build Undercar and test a change without waiting for all tests?

While you work, run only the test files that `undercar links FILE` names for the code you changed. Run everything once, at the end, because it takes about 3 minutes in a cloud container.

```sh
cargo test --locked --test log      # tests/log.rs, seconds
cargo test --locked --lib           # tests inside src/
```

- **Two files take nearly all the time:** `tests/branch.rs` 90 seconds and `tests/feedback.rs` 30, on 24 December 2026. They start Git very often. All others together take about one minute. So leave these two for the end, unless you changed what they test.
- **Run a new test alone first.** A mistake in it would otherwise cost a whole run.
- **Let the last run work in the background** while you write the commit or the pull request.

## Prerequisites

- Rust, in the version that `rust-toolchain.toml` names. `rustup` installs it.
- Git. In a partial clone it has to be 2.45 or newer, because an older one cannot be told to leave missing objects alone. Version 2.43 passes all Rust tests in a full clone.
- pytest and Node, for the tests that try Undercar on other languages. Without them these tests are left out here, and fail in CI.
- The full history. In a shallow clone, tests that read old commits fail, and `undercar new` could reuse the number of a deleted note.

## Procedure

Before a pull request, run these once from the repository root. `undercar sync` brings the notes, which the tests read. All of them must pass.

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

## If it fails

- **Many unrelated tests fail at once:** look at the free space first with `df -h .`. A full disk looks like broken tests, because each test writes a repository of its own. `cargo clean` frees the most.

- **Only `the_measured_commit_gives_the_measured_labels` fails:** your change is not the cause. It fails in every copy whose `origin` is a local folder or missing, because it compares links with the address of this repository. In a throwaway copy with the full history, `git remote set-url origin https://github.com/unset-sh/undercar.git` makes it pass. Otherwise leave it and say so. Agents worked this out again in 11 recorded sessions.

- **A test about the output of `undercar init` fails only in CI:** no `undercar` is on the PATH there, so the output has one more message. Start the built test with `PATH=/usr/bin:/bin` to see the same here.

## In CI

[The workflow](../../.github/workflows/ci.yml) runs these commands and `undercar check` on every pull request. Broken names and links fail it. Notes that the change made out of date bring up a warning and are listed in the run's summary. Run the commands yourself first, because that is faster.

## What the checks don't show

They don't show that a note is right, or that an agent finds what it needs.
