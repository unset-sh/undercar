---
id: 01a2a047-fb32-7083-8ba1-6036a255a916
code: UN-00-06-00-520-001
title: "How does Undercar offer existing tools to agents?"
status: current
by: agent
files: [src/tools.rs, src/written.rs, src/rules.rs]
checked_by: [tests/rules.rs, tests/setup.rs]
based_on: [UN-04-02-01-010-001]
---

# How does Undercar offer existing tools to agents?

`undercar tools` lists the tools that fit a repository, and `undercar tools NAME` tells agents about them. **Undercar does not run these tools.** [Another command](UN-00-06-00-520-005-install-programs.md) installs the ones that every repository needs. It writes a line in `AGENTS.md`. It offers checks and ast-grep. A debugger and a trace of failing tests [were tried and taken out](../04-interfaces/UN-04-01-01-520-002-no-mcp-or-debugger.md).

A person asked on 23 December 2026 to bring existing tools in without rebuilding them. The choices below were an agent's. A person accepted them with this note.

## Choices

- **A tool is one entry in [tools.rs](../../src/tools.rs)**: how to see that it fits, what an agent is told and which program it needs. Bug finders, library documentation, logs and issue history can follow in the same form. One that needs its own MCP server needs an addition.
- **`.undercar.toml` holds the result**, under `[tools]`. A person changes a command there and runs `undercar upgrade`. Setting a tool up again keeps that change.
- **Nothing is on by default.** `undercar init` only mentions the command, because each line in `AGENTS.md` costs every agent something.
- **Checks run once, when a change is complete.** In the middle of a change they report what the agent already knows.
- **The project's own commands come first, with their options.** [written.rs](../../src/written.rs) takes them from CI and the scripts it starts, then from code blocks and lists in `AGENTS.md`, `CLAUDE.md` and `CONTRIBUTING.md`, then from `Makefile` and `justfile`. A guess from a manifest leaves out what only they say, such as `--all-features` or that a warning is an error. It takes a command only if it knows every option in it, because an unknown one could check less or change files. That loses some good commands, and an agent then gets a guess. A command in the middle of a sentence is no source, since the sentence can warn against it. What no file gives is still a guess, and `undercar tools` says which file gives a command.
- **The script `check` replaces the guesses about JavaScript,** if it also runs tests.
- **Clippy is suggested only where the repository already runs it.** In a repository without it, ripgrep, it printed 271 lines of old warnings, and an agent cannot tell those from its own.
- **ast-grep is offered beside text search and not in its place.** It finds calls and handlers that span lines, which text search in single lines misses. In Django, ast-grep found 28 calls of `warnings.warn` with a `category=`, and a search for both words on one line found 6. For calls on one line, text search is enough. A wrong pattern looks like no match, and in Rust it does not see into macros, so agents are told both.
- **A rule in ast-grep names the note that it enforces.** The note says why, and the rule finds the code that breaks it. The code of the note goes in the `message` or `note` of the rule, which ast-grep prints at each finding. `undercar links CODE` then lists the rules of a note, and `undercar check` fails when a rule names a note that does not exist or no longer holds. A person or an agent writes the rule, because no program can derive it from text. [rules.rs](../../src/rules.rs) reads the folders under `ruleDirs` in `sgconfig.yml`, and [the commit hook](UN-00-06-00-520-003-git-hooks.md) runs the rules.
- **What Undercar writes has to survive a formatter.** `undercar init` says to run the repository's own format script once, and `undercar remove` still finds its hooks afterwards.
- **Affected tests come from the test runner**, such as `vitest related`, `jest --findRelatedTests`, `cargo test -p` and Go's own cache. `cargo-affected` would be more exact for Rust, but [its author](https://github.com/max-sixty/cargo-affected) advises others against using it yet.

## Limits

- **No test shows yet that agents do better with this.**
- Claude Code's language plugins show compiler errors after each edit, but not in cloud sessions. In a trial, `rust-analyzer-lsp` found an error in another file at once. It also repeated that error once after it was fixed. `undercar tools checks` therefore names the plugin and leaves it to a person.
- Undercar doesn't run the commands to see whether they work. Someone has to run them once before agents rely on them.
