---
id: 01a2c89e-43dd-72ce-a469-e937cc9fb489
code: UN-04-01-01-010-012
title: "Which tests does an agent see at a file?"
status: current
by: agent
files: ["src/hook.rs#testing", "src/related.rs"]
based_on: [UN-04-01-01-010-002]
---

# Which tests does an agent see at a file?

`testing` in [hook.rs](../../src/hook.rs) says how to try a change of a code file, such as:

```text
Tests closest to src/log.rs: cargo test --lib --bins --test log --test hook --test branch
CODE says: cargo test --locked --test log      # tests/log.rs, seconds
```

- **It comes when the file is opened,** once per session, and not at the change. Three watched agents all changed files with a shell script that also ran the tests, so at the change it would have been too late.
- **The second line** is the line of the runbook that names one of these tests, for example with how long it takes. Each test brings one line, once. If the agent did not see the runbook yet, its title comes first.
- **With Bun, the import in a test chooses the program,** `bun:test` or `vitest`, and `bun` in [related.rs](../../src/related.rs) the folder: that of the package whose `test` script runs Bun's tests or Vitest, or that has settings for them. If the script loads a file, sets a variable or allows more time, the command goes through the script. If that is not safe, only the names appear.
- **The command never says what a test needs first,** such as a database or a build. An agent considered such a line and left it out, because it would be needless in most runs.
- **In a repository with several Cargo packages** the command names the manifest of one package, such as `cargo test --manifest-path crates/tank/Cargo.toml --test level`, so it runs from the root. It takes the package of the file, or else that of the closest test, and names the tests of other packages after it. Features that a test needs come with it. A helper such as `tests/common/mod.rs`, and a file with data, is not named as a test. A file that may hold tests, because of an unknown attribute or macro, comes after the sure ones.
- **A note that names more than 3 tests** does not decide which test is close.
- **Nothing appears** for a test, for a note, or if no test is known.
- **How good it is:** a right test was among the three for 93 of 112 past changes of this repository. No agent has been watched with it yet, so whether it saves time is not known.
