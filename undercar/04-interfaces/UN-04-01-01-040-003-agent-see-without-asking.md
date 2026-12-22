---
id: 01a2a007-9776-7351-99a3-8edd68f3c9d8
ata: UN-04-01-01-040-003
title: "What does an agent see without asking?"
status: current
scope: unset-sh/undercar
related: [UN-04-01-01-040-002, UN-04-02-01-040-001]
---

# What does an agent see without asking?

What an earlier agent left unfinished, the notes about a file when it first opens that file, and at the end what its change left behind. The agent calls nothing for this, and most of the time it sees nothing.

## Approach

`undercar init` adds two hooks to `.claude/settings.json` and `.codex/hooks.json`. Both run `undercar hook`, which reads the client's JSON and answers in JSON.

| Event | What the agent sees |
| --- | --- |
| The first `PreToolUse` of a session | Up to 2 open handoffs from the last 30 days, each with its first sentences |
| `PreToolUse`, before a file is read or changed | Up to 3 notes that cite the file, each with its status, title and first sentences |
| `Stop`, when the agent wants to finish | Names and links that broke in this session, notes that cite code it changed, and files that usually change with the ones it changed |

- **Once per file and session.** A subagent sees them again, because it did not see what its parent saw.
- **Silent without news.** Files without notes, notes themselves, tests, results and archived notes bring up nothing.
- **A shell command counts too.** If it names a file that exists, such as `sed -n 1,20p src/lib.rs`, that file is being opened. Text after `<<` is data and is skipped.
- **Only what this session made wrong.** The first call records what was already wrong. An agent is not asked to clean up after others.
- **Said once.** An agent may decide that a note still holds, and then it can stop. A note that it edited counts as handled, because a citation can only be renewed after a commit.
- **It cannot block a tool call.** The answer never contains a permission decision. If `undercar` is not installed, the hook does nothing.

## Files that change together

At the end, a line such as "`CHANGELOG.md` changed in 16 of the 18 commits that changed `SKILL.md`" names a file that may have been forgotten. It comes from the last 1,000 commits. Nobody has to write or maintain it.

It appears only if the two files changed together at least 5 times, and in at least 80% of the commits that changed the first one. Commits with more than 15 files don't count, and neither do merges or files that only moved.

Those limits are strict because most of such warnings are wrong. A replay of five repositories by another agent found that at 80% the line names a missing file 1 to 14% of the time, and appears after 2 to 9% of complete changes. At 60% it found more, but appeared after 8 to 28% of complete changes. So it is one line at the end, and never appears when a file is opened.

## Handoffs

A handoff is a note of type 140, written with `undercar new COMPONENT handoff TITLE`. It is a file in the repository, so an agent sees it only in a checkout that has it. `undercar archive` closes it. Its age is shown, because an old one may describe work that somebody finished.

What it has said is kept outside the repository, under `sessions` in Undercar's own folder, for 14 days.

## Differences between the clients

| | Claude Code | Codex |
| --- | --- | --- |
| Reading a file | `Read`, `Bash` or Serena | `Bash` or Serena. It has no tool of its own for reading |
| Changing a file | `Edit`, `Write`, `Bash` or Serena | `apply_patch`, `Bash` or Serena |
| Before the hooks run | The folder has to be trusted. Version 2.1.356 also ignored them with `claude -p` in a folder nobody had trusted, although its documentation says otherwise | A person approves each hook once with `/hooks` |

This comes from [the documentation of Claude Code](https://code.claude.com/docs/en/hooks) and [the source of Codex](https://github.com/openai/codex/tree/acf9ff2/codex-rs/hooks), read on 22 December 2026.

## Tradeoffs

- [Eight sessions with agents](../05-evaluation/UN-05-01-01-320-002-did-8-agent-sessions-hook.md) did not show that this helps. Notes came up again for each file that they cite, and the only warning at the end was wrong.
- Claude Code 2.1.356 and Codex 0.179.0 ran both hooks and passed their text on, with a scripted stand-in for the model. `codex exec` skipped hooks that nobody had approved and gave no warning in the output that was checked. The Codex run used `--dangerously-bypass-hook-trust` in a throwaway copy.
- The first tool call of a session takes about 0.4 seconds in a debug build here, and a call that names no new file 0.03 seconds. With 13,000 files the first one takes about 2 seconds.
- A note appears only for a file that it names. A rule for many files has to link to each of them.
- After a client shortens a long conversation, the notes are not shown again.
- Notes in connected repositories are not shown. `links` lists them.
