---
id: 01a2a007-9776-7351-99a3-8edd68f3c9d8
ata: UN-04-01-01-040-003
title: "What does an agent see without asking?"
status: current
scope: unset-sh/undercar
related: [UN-04-01-01-040-002, UN-04-02-01-040-001]
---

# What does an agent see without asking?

What an earlier agent left unfinished, the rules and requirements that its task names, and the rules, decisions and planned work about a file when it first opens that file. The agent calls nothing for this. Everything it sees is certain, because it cannot tell a guess from a fact. [This decision](UN-04-01-01-520-001-hook-show-so-little-nothing.md) gives the reasons.

## Approach

`undercar init` adds a hook to `.claude/settings.json` and `.codex/hooks.json`. It runs `undercar hook` at the moments below, which reads the client's JSON and answers in JSON.

| Moment | What the agent sees |
| --- | --- |
| A person gives the first task | Up to 2 open handoffs from the last 30 days, each with its first sentences and what `Did not work`. Then a line that says how many rules and decisions about files there are, and that they appear by themselves |
| A task names a file or a note | Up to 3 rules, decisions or tasks for each of up to 3 files, and up to 3 named notes. Last, what a named task (type 120) still has to meet, from its list under `**Done when:**` |
| Before a file is read or changed | Up to 3 notes that link to the file, rules first, each with its status, title and first sentences, and the options that a decision rejected (`**Instead of:**`). Then the newest change of the file that was taken back within 12 months. For code without any of this, one line that says so |
| After the client shortened its history | Up to 5 rules that the agent saw, first those for files that it changed, and what its task still has to meet |
| The agent finishes | Nothing, unless a test that names a touched rule did not pass |

- **Only what the code cannot show.** These are the types 120 (task), 210, 220 and 230 (rules), and 510 and 520 (decisions). `undercar links` lists the other notes about a file.
- **Each note once per session**, however many of its files are opened. Opening the note itself counts too. A subagent sees it again, because it did not see what its parent saw.
- **Silent without news.** Archived and superseded notes bring up nothing. A repository without notes brings up only changes that were taken back.
- **A task names a file or note only by its path, its name or its code.** A name that fits two files names none. Undercar does not guess from other words: in 400 past changes of four repositories, the first guess for the right file was right in 42% and the test for it in 27%.
- **If the cited code has changed,** only the title of a decision or task appears. A rule appears whole, because the change may be what breaks it.
- **"No revert" is said only if it is sure.** In a shallow clone, or if a change was taken back and returned, that part is missing.
- **A shell command counts too.** If it names a file that exists, such as `sed -n 1,20p src/lib.rs`, that file is being opened. Text after `<<` is data and is skipped.
- **It cannot block a tool call.** The answer never contains a permission decision. If `undercar` is not installed, the hook does nothing.
- **CI and `undercar check` report broken links and outdated notes**, not the hook.

## When an agent finishes

A test belongs to a rule (210, 220 or 230) when it names the rule's code, in a comment above it or inside it. The note itself stores nothing, so test and code always move together. [finish.rs](../../src/finish.rs) finds the rules that the session touched: a changed file links to the rule or the rule links to it, or the rule or its test changed. [named.rs](../../src/named.rs) runs only their tests, for Rust, pytest, vitest, jest and `node --test`.

- **It holds the agent back** if such a test fails, is skipped, did not run, or if no test names the rule any more. Each rule is said once per session, and never twice in a row. Then the agent may finish and explain.
- **It stays silent** if everything passes, if no test names a touched rule, if the files are the same as last time, or if Undercar cannot run the test. The log says which.
- **Two minutes at most.** A test that takes longer counts as one that Undercar could not run.

`undercar check --summary` does the same for a whole branch and prints one page for the review: rules, tests and files that were edited, skipped or deleted, then the touched rules with and without tests, then new tests. A list ends after 8 lines and says how many are missing. `undercar check --review` prints [a page for a second agent](UN-04-01-01-040-004-second-agent-review-change.md) instead.

A test that passes does not show that it would notice a broken rule. In a trial with 26 rules that were broken on purpose, the named test noticed 18.

## Handoffs

A handoff is a note of type 140, written with `undercar new COMPONENT handoff TITLE`. It is a file in the repository, so an agent sees it only in a checkout that has it. `undercar archive` closes it. Its age is shown, because an old one may describe work that somebody finished.

What the hook has said is kept outside the repository, in [the log](UN-04-02-01-040-002-someone-see-agents-use-undercar.md) in Undercar's own folder, for 90 days.

## Differences between the clients

| | Claude Code | Codex |
| --- | --- | --- |
| Reading a file | `Read`, `Bash` or Serena | `Bash` or Serena. It has no tool of its own for reading |
| Changing a file | `Edit`, `Write`, `Bash` or Serena | `apply_patch`, `Bash` or Serena |
| Before the hook runs | The folder has to be trusted. Version 2.1.356 also ignored it with `claude -p` in a folder nobody had trusted, although its documentation says otherwise | A person approves the hook once with `/hooks` |

This comes from [the documentation of Claude Code](https://code.claude.com/docs/en/hooks) and [the source of Codex](https://github.com/openai/codex/tree/acf9ff2/codex-rs/hooks), read on 22 December 2026.

## Tradeoffs

- Claude Code 2.1.356 and Codex 0.179.0 ran the hook and passed its text on, with a scripted stand-in for the model. `codex exec` skipped a hook that nobody had approved and gave no warning in the output that was checked. The Codex run used `--dangerously-bypass-hook-trust` in a throwaway copy.
- The first tool call of a session takes about 0.4 seconds in a debug build here, and a call that names no new file 0.03 seconds. With 13,000 files the first one takes about 2 seconds.
- A note appears only for a file that it names. A rule for many files has to link to each of them.
- After a client shortens a long conversation, decisions are not shown again.
- Claude Code 2.1.357 passed on the text for a task, a file and a shortened history, with a scripted stand-in for the model. In Codex these three were not tried.
- Only changes whose message says that they take something back count as such.
- Tests inside a Rust macro such as `proptest!`, and helpers of tests, are not compared. A test that a rule needs has to be an ordinary one.
- The check at the end was tried in Claude Code only as a separate trial script, and in Codex not at all.
- Notes in connected repositories are not shown. `links` lists them.
