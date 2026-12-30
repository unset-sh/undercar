---
id: 01a2a007-9776-7351-99a3-8edd68f3c9d8
code: UN-04-01-01-010-002
was: [UN-04-01-01-040-003]
title: "What does an agent see without asking?"
status: current
by: agent
files: [src/hook.rs]
based_on: [UN-04-01-01-010-001, UN-04-02-01-010-001, UN-01-02-01-010-002]
---

# What does an agent see without asking?

What an earlier agent left unfinished, the rules that its task names, and the rules, decisions and planned work about a file when it opens that file. The agent calls nothing for this. Everything it sees is certain, because it cannot tell a guess from a fact. [This decision](UN-04-01-01-520-001-hook-stays-quiet.md) gives the reasons.

`undercar init` adds a hook to `.claude/settings.json` and `.codex/hooks.json`. It runs `undercar hook` at the moments below, which reads the client's JSON and answers in JSON.

| Moment | What the agent sees |
| --- | --- |
| The first task | [Handoffs](UN-04-01-01-010-026-find-handoffs.md), a line that rules appear by themselves, and [open tasks](UN-04-01-01-010-009-open-tasks.md) |
| A task names a file or note | The notes about it, for at most 3 files and 3 notes, and what a named task still has to meet |
| A person writes again | [What changed since](UN-04-01-01-010-013-changed-since.md) |
| The first task or tool on a branch | [The need behind the branch](UN-04-01-01-010-023-branch-need.md) |
| Once in each project | [How the person wants agents to work](UN-04-01-01-010-021-persons-way.md) |
| A file is read or changed | [Its rules, decisions and tasks](UN-04-01-01-010-010-notes-of-a-file.md), [its runbook and what explains it](UN-04-01-01-010-011-runbook-line.md), [its closest tests](UN-04-01-01-010-012-closest-tests.md), and [what others changed](UN-04-01-01-010-019-others-changes.md), with at most 2 other branches |
| A command that a guide names, such as `git add` | [The guide](UN-04-01-01-010-004-task-guides.md), once. Guides that no command or file brings up are named with the first task |
| `git commit` | [Untested rules and situations](UN-04-01-01-010-016-before-a-commit.md), [the lesson of a review](UN-04-01-01-010-014-lesson-after-review.md) and [a second look at repairs](UN-04-01-01-010-015-second-look.md) |
| The computer is overloaded | [One line](UN-04-01-01-010-020-overloaded-computer.md) |
| After a command | That it [proves nothing](UN-04-01-01-010-022-empty-check.md) |
| The client shortened its history | Up to 5 rules that the agent saw, first those for files that it changed, what its task still has to meet, the need behind its branch, and the names of the guides that it had |
| `.undercar.toml` cannot be read | One warning, because no note appears until it is repaired |
| The agent finishes | Nothing, unless [a touched rule is broken](UN-04-01-01-010-017-at-the-end.md) or its commits conflict with the main branch |

- **It cannot block a tool call.** The answer never contains a permission decision. If `undercar` is not installed, the hook does nothing.
- **CI and `undercar check` report broken links and outdated notes,** not the hook.
- **What it has said is kept outside the repository,** for 90 days in [the log](UN-04-02-01-010-002-usage-log.md).
- **After a shortened history, decisions are not shown again.**
- **It takes** about 0.4 seconds at the first tool call of a session in a debug build here, and 0.03 for one that names no new file. With 13,000 files the first one takes about 2 seconds.
