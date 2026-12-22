---
id: 01a2a007-9776-7351-99a3-8edd68f3c9d8
ata: UN-04-01-01-040-003
title: "What does an agent see without asking?"
status: current
scope: unset-sh/undercar
related: [UN-04-01-01-040-002, UN-04-02-01-040-001]
---

# What does an agent see without asking?

The notes about a file when it first opens that file, and at the end the notes that its change made out of date. The agent calls nothing for this, and most of the time it sees nothing.

## Approach

`undercar init` adds two hooks to `.claude/settings.json` and `.codex/hooks.json`. Both run `undercar hook`, which reads the client's JSON and answers in JSON.

| Event | What the agent sees |
| --- | --- |
| `PreToolUse`, before a file is read or changed | Up to 3 notes that cite the file, each with its status, title and first sentences |
| `Stop`, when the agent wants to finish | Names and links that broke in this session, and notes that cite code it changed |

- **Once per file and session.** A subagent sees them again, because it did not see what its parent saw.
- **Silent without news.** Files without notes, notes themselves, tests, results and archived notes bring up nothing.
- **A shell command counts too.** If it names a file that exists, such as `sed -n 1,20p src/lib.rs`, that file is being opened. Text after `<<` is data and is skipped.
- **Only what this session made wrong.** The first call records what was already wrong. An agent is not asked to clean up after others.
- **Said once.** An agent may decide that a note still holds, and then it can stop. A note that it edited counts as handled, because a citation can only be renewed after a commit.
- **It cannot block a tool call.** The answer never contains a permission decision. If `undercar` is not installed, the hook does nothing.

What it has said is kept outside the repository, under `sessions` in Undercar's own folder, for 14 days.

## Differences between the clients

| | Claude Code | Codex |
| --- | --- | --- |
| Reading a file | `Read`, `Bash` or Serena | `Bash` or Serena. It has no tool of its own for reading |
| Changing a file | `Edit`, `Write`, `Bash` or Serena | `apply_patch`, `Bash` or Serena |
| Before the hooks run | The folder has to be trusted | A person approves each hook once with `/hooks` |

This comes from [the documentation of Claude Code](https://code.claude.com/docs/en/hooks) and [the source of Codex](https://github.com/openai/codex/tree/acf9ff2/codex-rs/hooks), read on 22 December 2026.

## Tradeoffs

- The tests send the JSON that both clients document. No real client has run the hook yet, so whether agents use what it shows is unknown.
- The first tool call of a session takes about 0.4 seconds in a debug build here, and a call that names no new file 0.03 seconds. With 13,000 files the first one takes about 2 seconds.
- After a client shortens a long conversation, the notes are not shown again.
- Notes in connected repositories are not shown. `links` lists them.
