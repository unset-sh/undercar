---
id: 01a2a43b-12b9-72ff-abb9-7203ec6c8aff
code: UN-04-01-01-410-001
title: "Why can the hook not trust the exit status of a command?"
status: current
by: "agent"
files: ["src/finish.rs","src/hook.rs","src/log.rs"]
---

# Why can the hook not trust the exit status of a command?

Agents shorten test output with `tail` or `grep`, and the shell then reports the status of the last program. Of 45 failing runs in 48 sessions, the client reported 1 as failed. So the hook has to run a test itself to know its result.

In the same way, an edit tool does not show every change. In 11 of 13 sessions, files changed only through the shell. So changes have to come from Git and not from the name of a tool.

**Seen with:** Claude Code, in 41 test sessions and 7 working sessions on 22 and 23 December 2026. Codex gives its hooks no exit status for a shell command, according to its source.

**Fix:** none needed. The check at the end runs the tests itself.
