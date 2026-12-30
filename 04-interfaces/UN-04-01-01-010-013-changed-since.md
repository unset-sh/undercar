---
id: 01a2c89e-44e0-7560-b72f-dca8554c1cb9
code: UN-04-01-01-010-013
title: "What does an agent hear about changes since it last looked?"
status: current
by: agent
files: ["src/since.rs"]
based_on: [UN-04-01-01-010-002]
---

# What does an agent hear about changes since it last looked?

An agent that goes on after a break works from what it read before. [since.rs](../../src/since.rs) remembers in the log which commits of the main branch, the notes and the approved rules the agent has seen. When a person writes and one of them has moved, the agent hears once, and only about what it saw:

- that the main branch took in the commits of its own branch
- up to 3 files that it opened and that the main branch changed since, without what its own branch has too
- up to 3 notes that it saw and that others changed or archived, new ones about files that it opened, and new doubts about a note that it saw. What it saved itself is no news until someone else changes it, but a person's yes to its rule is

If the last line of the log is more than 10 minutes old, the hook first fetches the notes and the branches at the same time. It waits at most 10 seconds for the notes and 5 for the branches. Otherwise it uses what is there, and the check takes 0.06 seconds. After a pause it took 1.4 seconds in a copy of this repository with the server on the same machine. A squash merge of its own branch is not recognised. Helpers hear nothing, because they start fresh. No agent has used this in real work yet.
