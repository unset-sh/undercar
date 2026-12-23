---
id: 01a2a047-fb32-7083-8ba1-6036a255a916
ata: UN-00-06-00-520-001
title: "How does Undercar offer existing tools to agents?"
status: proposed
scope: unset-sh/undercar
related: [UN-04-02-01-040-001]
---

# How does Undercar offer existing tools to agents?

`undercar tools` lists the tools that fit a repository, and `undercar tools NAME --write` tells agents about them. **Undercar does not run these tools.** [Another command](UN-00-06-00-520-005-programs-agents-need-get-onto.md) installs the ones that every repository needs. It writes a line in `AGENTS.md`, and for some tools a file for each client. It offers checks, ast-grep, a debugger and its own `undercar trace`, [the one exception](UN-00-06-00-520-002-undercar-trace-run-test.md).

A person asked on 23 December 2026 to bring existing tools in without rebuilding them. The choices below are an agent's, and a person has not reviewed them.

## Choices

- **A tool is one entry in [tools.rs](../../src/tools.rs)**: how to see that it fits, what an agent is told, which program it needs, and optionally the instructions of a separate agent. Bug finders, library documentation, logs and issue history can follow in the same form. One that needs its own MCP server needs an addition.
- **`.undercar.toml` holds the result**, under `[tools]`. A person changes a command there and runs `undercar upgrade`. Setting a tool up again keeps that change.
- **Nothing is on by default.** `undercar init` only mentions the command, because each line in `AGENTS.md` costs every agent something.
- **Checks run once, when a change is complete.** In the middle of a change they report what the agent already knows. Commands that the repository names elsewhere come first.
- **Clippy is suggested only where the repository already runs it.** In a repository without it, ripgrep, it printed 271 lines of old warnings, and an agent cannot tell those from its own.
- **ast-grep is offered beside text search and not in its place.** It finds calls and handlers that span lines, which text search in single lines misses. In Django, ast-grep found 28 calls of `warnings.warn` with a `category=`, and a search for both words on one line found 6. For calls on one line, text search is enough. A wrong pattern looks like no match, and in Rust it does not see into macros, so agents are told both.
- **A rule in ast-grep names the note that it enforces.** The note says why, and the rule finds the code that breaks it. The code of the note goes in the `message` or `note` of the rule, which ast-grep prints at each finding. `undercar links CODE` then lists the rules of a note, and `undercar check` fails when a rule names a note that does not exist or no longer holds. A person or an agent writes the rule, because no program can derive it from text. [rules.rs](../../src/rules.rs) reads the folders under `ruleDirs` in `sgconfig.yml`, and [the commit hook](UN-00-06-00-520-003-hooks-undercar-set-up-runs.md) runs the rules.
- **The debugger is a separate agent with one question.** In [Debug2Fix](https://arxiv.org/abs/2602.18571), a debugging agent helped all three models. Giving the main agent the debugger's own tools helped none of them clearly and made one worse. [A second study](https://arxiv.org/abs/2611.08666) found a shell alone better than a debugger alone.
- **It uses the debuggers that languages already have**, each in one command that ends by itself. `gdb`, `lldb`, `pdb` and `dlv` all stopped at a line and printed the values that way, so a debugger server adds nothing yet. JavaScript has no such command and is left out.
- **Affected tests come from the test runner**, such as `vitest related`, `jest --findRelatedTests`, `cargo test -p` and Go's own cache. `cargo-affected` would be more exact for Rust, but [its author](https://github.com/max-sixty/cargo-affected) advises others against using it yet.

## Limits

- **No test shows yet that agents do better with this.** Both clients list the debugging agent, and Claude Code starts it with these instructions. No model has used it.
- Debug2Fix gained most when edits were blocked until the debugger had run. Undercar does not block edits.
- The debugging agent has no edit tool in Claude Code, but its shell can still change files. In Codex it has the same rights as the main agent.
- Claude Code's language plugins show compiler errors after each edit, but not in cloud sessions. In a trial, `rust-analyzer-lsp` found an error in another file at once. It also repeated that error once after it was fixed. `undercar tools checks` therefore names the plugin and leaves it to a person.
- The commands are guesses from project files. Someone has to run them once before agents rely on them.
