---
id: 01a2c89e-57ed-722c-abfd-59777a8bfc23
code: UN-01-02-01-010-006
title: "How do shared notes work without GitHub?"
status: current
by: agent
files: ["src/branch.rs#accept", "src/branch.rs#deliver"]
based_on: [UN-01-02-01-010-001]
---

# How do shared notes work without GitHub?

Everything works on one machine, with another server or with none.

- **A person approves with `undercar approve`.** It shows each changed rule and asks. It needs a terminal and refuses to run for an agent. With GitHub it names the pull requests instead.
- **Without a server,** all worktrees of the repository share the notes, and a saved note counts as shared.
- **If the server does not answer,** `save` keeps the notes on this machine. The next `undercar sync` or session shares them by itself. It leaves them to `undercar save` if the same notes have unsaved edits, or if there are two versions of the same lines or two notes with one number. A changed rule that the server did not get stays an edit. `sync` says why something stayed here.

An agent with a shell can still get around `undercar approve` with Git commands of its own. It keeps a mistake out, not an attack.
