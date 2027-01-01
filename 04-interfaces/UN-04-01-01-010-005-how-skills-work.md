---
id: 01a2a4e0-382b-7721-b4d7-f93fa37441ce
code: UN-04-01-01-010-005
title: "How does an agent find the few skills for its task?"
status: current
by: "agent"
files:
  - src/skills.rs
  - src/templates/kinds/bug.txt
  - src/templates/skills/diagnose-bug.txt
based_on: [UN-04-01-01-010-004, UN-01-02-01-010-001]
---

# How does an agent find the few skills for its task?

It names the kind of its task, reads what a good result is, and gets at most six skills to choose from. `undercar skill` alone lists the kinds and the skills of the repository or person. It only counts the general ones, which `undercar skill --all` names. Until 31 December 2026 it listed them all, and in a test on another repository seven of eight agents read that list. The owner asked for this on 23 December 2026: "how can we make it so agents or thread load only the skill they require for the task??"

**Example:** an agent gets a bug report. `undercar skill bug` says that the case must work, that a test must fail without the fix and that the cause must be named, then lists the skills for bugs. `undercar skill diagnose-bug src/pump.rs` prints one, followed by the rules, last changes and failures of that file.

- **The kinds of task** are texts of at most 50 words in `src/templates/kinds/`. Undercar cannot tell the kind from a request, so the agent names it. The hook lists the kinds in one line at the first task.
- **A skill** has the header that agents' clients share: `name` and `description`. What only Undercar reads stands under `metadata`, where that format allows it.
- **Both have the three layers of a guide:** the program, `undercar/skills/` of the repository with a person's yes, and `~/.config/undercar/skills/` for one person. A script beside a skill needs the yes too, because others run it.
- **What is true right now** comes from what Undercar knows already: rules, unfinished work, changes, findings, failures, what others change, and runbooks. `context` picks from these words. It can name no command, because a skill must not make Undercar run anything.
- **A rule is never left out silently.** Rules are looked up for up to 40 files, the rest for 3, and the answer says how many files were not looked at.
- **A script that begins with `#!`** can be started after every sync, because Git's flag for that is lost when Undercar writes an approved file.
- **The clients don't know these skills.** Claude Code and Codex list whatever lies in their own folders, all of it and in every session. So nothing is linked there by itself.

Nothing shows yet that agents use the command or work better with it. `undercar log` counts each call.

**Not this:** a guide, which is shorter, covers a whole field such as Git, and can appear by itself.
