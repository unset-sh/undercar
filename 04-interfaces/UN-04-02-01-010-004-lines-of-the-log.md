---
id: 01a2c89e-5b29-76d1-b267-4be29774777d
code: UN-04-02-01-010-004
title: "What do the lines of the log mean?"
status: current
by: agent
files: ["src/log.rs"]
based_on: [UN-04-02-01-010-002]
---

# What do the lines of the log mean?

| Event | Meaning |
| --- | --- |
| `start` | the first task or tool call of a session, with the client and Undercar's version. A build of `cloud-start.sh` also names its commit |
| `open`, `change` | a tool is about to read or change a file. `seen on disk` means that a file it knew had changed since, for example through a shell command, and that the agent itself wrote it |
| `function` | the agent was about to change the function in `detail` of this file. Only for files of which a note names a function |
| `renewed` | a file that it knew had changed, but the agent did not write it: a merge, a pull, a switch of the branch, a sync, or a build whose files Git ignores |
| `new` | a tool is about to create this file. One that a shell command creates is not noticed |
| `run` | a shell command, as the names of its installed programs |
| `shown` | the agent was shown a note, for which file, and whether the note was out of date. As tool it has `task`, `compact` or `since` if no tool call brought it up |
| `call` | the agent called Undercar, such as `links`, and whether the answer was good, bad or `incomplete` |
| `rule` | a test that names a touched rule ran when the agent finished, with its result. As tool it has a value that stands for everything whose change runs the test again |
| `finish` | the agent wanted to finish, and was `held back` or `let go` |
| `share` | the log was sent on |
| `elsewhere` | the agent heard that a file changed on another `branch` or on `main`, or that its commits `conflict` with the main branch there. `detail` names the branches, a quiet one as `quiet:COMMIT:NAME`. Shared logs leave the names out |
| `fetch` | the branches of others were fetched |
| `saved` | the agent saved this note, with a short hash of its words |
| `seen` | the newest commits of the main branch, the notes and the approved rules that the agent has been told about |
| `count` | how often something happened in the session so far, as [what cost an agent time](UN-04-02-01-010-005-lost-time.md) lists it. The newest line counts |
| `used` | the tokens of one model in the session so far. As agent it has `helpers` for all helpers together. The newest line counts |
| `told` | the hook gave the agent a text of its own, with the number of characters. After the client shortened its history, this line is written also without a text, with 0 |
| `branch` | the branch that was checked out at a push or at the end of a turn |
| `lesson` | the agent saved a person's correction in this guidance, which now holds that many |
| `followed` | a command ran a script that only this runbook says to run. Once per session |
| `skill` | Claude Code loaded this skill of the repository. Once per session |
| `unreviewed` | the agent was asked for a second look at its repairs, with the number of changed lines. Once per session. `uncommitted` as the result of an `open` line means that a helper opened a file before its change was committed |
| `hint` | the agent was shown the closest tests of this file, or what the note in `detail` says about this test. With `in work` in `detail`, it heard which tasks other branches have |
| `reminded` | the agent was reminded of this rule or list of situations when it committed |
| `unrecorded` | the agent was asked to write down the need behind this branch |
| `untested` | the agent heard that a command ran no test |
| `outdated` | the agent heard that this built file is older than its source |
| `asked` | the agent was asked to save the lesson of a review. Once per session |
| `failed` | Undercar could not do its work, and why |

Each line also has the time, session, repository, commit, subagent and how long Undercar took. So files can be joined, and each line stands for itself.

- **Left out:** code, prompts, questions, whole commands, output, and everything a person runs. A program is named only if it is installed, so another word of a command does not get in.
- **Kept for 90 days** in the folder `log` of Undercar's own folder, readable only by its owner. It also remembers what an agent was already told.
- **`undercar watch` ends without a terminal**, so an agent cannot get stuck in it.
