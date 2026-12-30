---
id: 01a2a43b-13ba-7249-9797-46e082192604
code: UN-04-01-01-410-002
title: "Why must Undercar never print a command with an unchecked name?"
status: archived
archived: {from: current}
replaced_by: UN-00-04-00-220-011
by: "agent"
files: ["src/others.rs","src/hook.rs"]
---

# Why must Undercar never print a command with an unchecked name?

A branch name may contain `$(...)` and `;`, and an agent may run a command that it reads. Whoever can push a branch could then run code on the machine of another agent. So leave the command out if a name in it holds characters that a shell acts on, and show only the text.

A harmless-looking name can still change the command: one that begins with `-` is read as an option.

This holds for every name that comes from outside: branches, files, tags and the names of remotes.

**Seen with:** the line about changes on other branches, before it was merged. [others.rs](../../src/others.rs) leaves the command out in that case.

**Fix:** done there. Check each new line that shows a command.
