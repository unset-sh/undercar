---
id: 01a2a0bc-24e2-751a-9612-494c6ebba2fd
code: UN-00-06-00-520-004
title: "How can a person take over hooks from another repository?"
status: current
by: agent
files: [src/import.rs]
checked_by: [tests/import.rs]
based_on: [UN-00-06-00-520-003, UN-00-04-00-220-001]
tags: [security, network]
---

# How can a person take over hooks from another repository?

With `undercar import hooks REPOSITORY`, `import tools` or `import all`. **It shows each hook with the command that it runs, asks a person about each one, and adds only those with a yes.** The repository can be a folder, a connected repository or an address on a Git server. [import.rs](../../src/import.rs) does it.

A person asked for this on 23 December 2026, with the command name. The choices below were an agent's. A person accepted them with this note.

## Choices

- **Only a person can agree, at a terminal.** A hook is a command that will run on everyone's machine. An agent can be talked into adding one by text that it reads. So the command reads the answer from the terminal, stops when there is none or when an agent runs it, and has no option that says yes. An agent gets a list without a choice, and the line that a person can run.
- **The command of a hook comes from the repository that offers it**, at the version in use. Its settings often name only an `id`. This needs the network, so `import` is, after `connect` and `sync`, the third command that [may use it](UN-00-04-00-220-001-limits.md). For an agent it fetches nothing, and names what it left out. An agent decided this on 23 December 2026. A person can still object.
- **Each hook is pinned to an exact commit.** A version is a tag, and its owner can move it.
- **Only known settings come along.** Others are left out and named, such as `env`. Settings that apply to all hooks there, such as `exclude`, are named too, because here they would change hooks that were not imported.
- **A hook that runs a script of the other repository is named, not added.** Without the script it would fail.
- **What was imported belongs to the person.** It has no marks of Undercar, so `undercar hooks --remove` and `undercar remove` leave it.
- **`import tools` copies what agents are told**, such as which checks to run. Agents run those commands, so they need the same yes.
- **Rules that widen what an agent may do are never offered**, such as allowed commands and permission modes.
- **It is called `import all`, not `import *`**, because a shell replaces `*` with the names of files.

## Limits

- An agent that can run any command can still imitate a person at a terminal. The change then shows only in `git diff` and in the pull request.
- It shows the command, not the program behind it. A person who does not trust the repository that offers a hook has to read it.
- Settings of lefthook and Husky are not read.
- `import` is a single step. It does not follow later changes of the other repository.
