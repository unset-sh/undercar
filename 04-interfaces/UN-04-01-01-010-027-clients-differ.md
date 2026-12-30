---
id: 01a2c89e-54ec-733e-b8a4-20378075997e
code: UN-04-01-01-010-027
title: "How do Claude Code and Codex run the hook?"
status: current
by: agent
files: ["src/setup.rs", "src/hook.rs#named"]
based_on: [UN-04-01-01-010-002]
---

# How do Claude Code and Codex run the hook?

| | Claude Code | Codex |
| --- | --- | --- |
| Reading a file | `Read`, `Bash` or Serena | `Bash` or Serena. It has no tool of its own for reading |
| Changing a file | `Edit`, `Write`, `Bash` or Serena | `apply_patch`, `Bash` or Serena |
| Before the hook runs | The folder has to be trusted. Version 2.1.356 also ignored it with `claude -p` in a folder nobody had trusted, although its documentation says otherwise | A person approves the hook once with `/hooks` |

This comes from [the documentation of Claude Code](https://code.claude.com/docs/en/hooks) and [the source of Codex](https://github.com/openai/codex/tree/acf9ff2/codex-rs/hooks), read on 22 December 2026.

## What was tried

- **Claude Code 2.1.356 and Codex 0.179.0** ran the hook and passed its text on, with a scripted stand-in for the model. `codex exec` skipped a hook that nobody had approved and gave no warning in the output that was checked. The Codex run used `--dangerously-bypass-hook-trust` in a throwaway copy.
- **Claude Code 2.1.357** also passed on the text for a task, a file and a shortened history. In Codex these three were not tried.
- **The check at the end** was tried in Claude Code only as a separate trial script, and in Codex not at all.
- **In a cloud session that added the repository after it had started,** the hook of the repository did not load. It loads if the session starts in the repository. This can be [tested without a model](UN-04-01-01-110-001-test-the-hook.md).
