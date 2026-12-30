---
id: 01a2c89e-8519-7040-98f9-2bb3d0c93a89
code: UN-00-04-00-220-011
title: "May Undercar print a command with a name from outside?"
status: current
by: agent
files: ["src/others.rs", "src/hook.rs", "src/related.rs#argument", "src/tasks.rs", "src/branch/later.rs"]
checked_by: ["tests/others.rs#a_branch_name_never_becomes_a_command"]
based_on: [UN-00-00-00-010-001]
---

# May Undercar print a command with a name from outside?

**Only after it checked the name.** A branch name may contain `$(...)` and `;`, and an agent may run a command that it reads. So leave the command out if a name in it holds characters that a shell acts on, and show only the text.

- **A name that begins with `-`** is read as an option, and changes the command too.
- **This holds for every name that comes from outside:** branches, files, tags and the names of remotes.

[others.rs](../../src/others.rs) does it for the line about changes on other branches. Check each new line that shows a command.

## Violation

Whoever can push a branch could run code on the machine of another agent.

A change that breaks this needs a person's decision first. [All limits](UN-00-04-00-220-001-limits.md) are listed together.
