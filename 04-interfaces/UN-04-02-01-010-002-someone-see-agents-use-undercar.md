---
id: 01a2a43c-8d74-75f7-b8a3-c72713d72925
code: UN-04-02-01-010-002
title: "How can someone see how agents use Undercar?"
status: current
by: agent
based_on: [UN-04-01-01-010-002, UN-00-04-00-220-001]
tags: [security, network]
---

# How can someone see how agents use Undercar?

`undercar watch` shows what agents do as it happens, and `undercar log` counts it for an agent that improves the notes or Undercar. Both read one CSV file per session, which [the hook](UN-04-01-01-010-002-agent-see-without-asking.md) writes. Alex asked for this on 23 December 2026: to see what happens, as CSV, collected together. The other choices are an agent's.

## What is written down

| Event | Meaning |
| --- | --- |
| `start` | the first task or tool call of a session, with the client and Undercar's version |
| `open`, `change` | a tool is about to read or change a file. `seen on disk` means that a file it knew had changed since, for example through a shell command |
| `run` | a shell command, as the names of its installed programs |
| `shown` | the agent was shown a note, for which file, and whether the note was out of date. As tool it has `task` or `compact` if no tool call brought it up |
| `call` | the agent called Undercar, such as `links`, and whether the answer was good |
| `rule` | a test that names a touched rule ran when the agent finished, with its result |
| `finish` | the agent wanted to finish, and was `held back` or `let go` |
| `share` | the log was sent on |
| `elsewhere` | the agent heard that a file changed on another `branch` or on `main`, or that its commits `conflict` with the main branch there |
| `fetch` | the branches of others were fetched |
| `count` | how often something happened in the session so far, see below. The newest line counts |
| `failed` | Undercar could not do its work, and why |

Each line also has the time, session, repository, commit, subagent and how long Undercar took. So files can be joined, and each line stands for itself.

- **Left out:** code, prompts, questions, whole commands, output, and everything a person runs. A program is named only if it is installed, so another word of a command does not get in.
- **Kept for 90 days** in the folder `log` of Undercar's own folder, readable only by its owner. It also remembers what an agent was already told.
- **`undercar watch` ends without a terminal**, so an agent cannot get stuck in it.

## What cost the agent time

When the agent finishes, [client.rs](../../src/client.rs) reads the client's own file of the session and writes down numbers, never text:

- shell commands
- outputs of more than 10,000 characters, and how many of them came from a test or a build
- different errors that came back in 3 commands or more, with their numbers left out
- lookups in the code or documents of a library
- programs that the shell did not find. Their names stay on this machine

This decides whether Undercar should shorten output, step in when an agent is stuck, or bring up the documents of a library. In 48 sessions measured by hand, none of the three was worth building. The next look is planned after about 20 real sessions. Reading took 2 to 67 ms per session, for files of up to 4 MB, and files over 100 MB are left out.

## What an agent does with it

`undercar log` lists the notes that were shown and whether the file then changed, guidance from corrections and how often each correction came, rules that were never shown, files that several sessions changed without any rule, calls, failures and the hook's time. It says in how many sessions the hook did not run, because only the hook sees files and shows notes. These are counts, not causes. The agent then reads the sessions behind a number, and suggests a change as a pull request with that evidence. A person decides, because an agent that changes its own rules unseen could simply weaken them.

## Collecting logs

Off by default. With `share` under `[log]` in `.undercar.toml`, `undercar sync` adds this machine's files to the branch `undercar/logs` of that repository and fetches the others.

- **A place of its own is possible,** because one branch cannot be private in a public repository. For this repository, Alex chose the public branch on 23 December 2026. Anyone can see when agents worked, on which files and which rules they were shown.
- **The repository only suggests the place.** `undercar sync` asks a person once in each clone, keeps the answer, and sends only what happened in that checkout. Without a person it only fetches. For cloud agents, put `undercar sync logs --yes` in the setup script. In this repository, [cloud-start.sh](../../scripts/cloud-start.sh) does it for cloud containers. Otherwise a stranger's repository could collect what you do.
- **A person can look first and send less.** `undercar sync logs --dry-run` lists what would go where. `logs = "fetch"` or `"off"` under `[sync]` in `.undercar.toml` stops sending for everyone, and `git config undercar.sync.logs off` for one machine, also after a yes.
- **After a yes it also runs by itself,** at most every 10 minutes during a session and when an agent runs `git push`. The disk of a cloud agent is deleted without warning, and nobody should have to remember this. It runs in the background, so no agent waits.
- **Less leaves the machine than is written down.** Reasons of failures stay, because they can quote anything. So do names of files that the last local commit does not have.
- **Your branches, staged changes and files stay as they are.** It uses an index of its own and never forces a push.
- **A failure is shown in `undercar log`.**

## Tradeoffs

- A shown note may not have been read or followed. The log cannot tell.
- A change on disk may come from a person, a formatter or another branch. A change after the last tool call is missed.
- New files are missing until they exist. Reads through Claude Code's `Grep` are missing, because the hook does not run for it.
- Results of single commands are missing. The client's own session has them.
- The counts come from patterns, so they are estimates. A test that always fails on a machine counts as an error that came back. Helpers of an agent are not counted, because they have files of their own.
- The form of Codex's session files was written from memory and not tried on a real one. What cannot be read is skipped, so a changed form shows as missing counts.
- The name of Codex's variable, `CODEX_THREAD_ID`, was not tried.
- What a cloud agent did after its last sharing is lost.
- The name of a file in a local commit is shared before that commit is.
- Old files on the branch are not summed up yet.
