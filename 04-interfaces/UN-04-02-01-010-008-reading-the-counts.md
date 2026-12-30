---
id: 01a2c89e-5f44-75f7-b70e-c041cde95396
code: UN-04-02-01-010-008
title: "What does an agent do with undercar log?"
status: current
by: agent
files: ["src/usage.rs"]
based_on: [UN-04-02-01-010-002]
---

# What does an agent do with undercar log?

`undercar log` lists the notes that were shown and whether the file then changed, guidance from corrections and how often each correction came, rules that were never shown, [marks that agents left on notes](../01-notes/UN-01-02-01-010-002-marks-on-notes.md), files that several sessions changed without any rule, calls, failures and the hook's time. It says in how many sessions the hook did not run, because only the hook sees files and shows notes. These are counts, not causes. The agent then reads the sessions behind a number, and suggests a change as a pull request with that evidence. A person decides, because an agent that changes its own rules unseen could simply weaken them.

`undercar log --last N` counts only the N sessions that started last, also with `--csv`, so that older ones don't hide what a change to Undercar did. The start decides and not the last event, because a session that began before the change and went on after it would mix both. The report says how many sessions there are in all. Corrections and marks are kept in the notes, so their lists still count every session. A session that is still running counts, also the one that asks. With `--csv` the line about what was left out goes to the error output, so that the table stays clean. Lines that nobody can read are counted over all sessions, because they don't say whose they are.
