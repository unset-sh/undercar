---
id: 01a2c89e-5d2d-7219-a0f4-97e6ecd7c058
code: UN-04-02-01-010-006
title: "How does the log show that a runbook or skill was used?"
status: current
by: agent
files: ["src/procedures.rs"]
based_on: [UN-04-02-01-010-002]
---

# How does the log show that a runbook or skill was used?

The log has an event for each, `followed` and `skill`. They are the evidence for suggesting a new skill, and the owner approved both on 23 December 2026. They came with [pull request 174](https://github.com/unset-sh/undercar/pull/174). When the agent finishes, the client's own file of the session and those of its helpers are read once more.

- **A runbook counts as followed** only if a command ran a script that a shell example of this one runbook runs. Ordinary commands such as `cargo test` do not count, because agents run them anyway. So a runbook without a script of its own cannot be recognised. A script of the same name in another project counts by mistake.
- **A skill counts as loaded** when Claude Code says so, also after a person typed its name. Codex does not say it, but opening a `SKILL.md` is an `open` line for both clients. `undercar log` lists those apart.
- **Only the path is written down,** and only for a runbook or skill in this repository. Commands, a person's own skills and those of plugins are not written down at all.
