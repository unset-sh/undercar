---
id: 01a2c89e-78cb-7357-8c23-22a7de6a47f0
code: UN-01-02-01-520-001
title: "Why do notes live on two branches, and rules on one that needs a yes?"
status: current
by: [owner, agent]
files: ["src/branch.rs"]
checked_by: ["tests/branch.rs"]
---

# Why do notes live on two branches, and rules on one that needs a yes?

**Notes that only inform are shared at once, and a changed rule counts only after a person merged its pull request.** The owner asked for both on 23 December 2026, for a clean history of the code and a version history of the notes. The rest is an agent's choice:

- **Two branches, because a server protects whole branches.** On a shared branch, any agent that may save a note could also change a rule.
- **Approval is a place, not a field.** A rule counts as approved only if its text is on `undercar/rules`. An agent can write any header, but not that. A rule that someone pushes to `undercar/notes` is ignored.
- **A template needs a yes too,** because it shapes every note that comes after it.
- **Undercar decides by type, not the agent.** `approve = ["220", "230"]` in `.undercar.toml` changes the list. That file is code, so a pull request shows it.

It is made to keep mistakes out, not attacks. [The overview](UN-01-02-01-010-001-notes-branches.md) says how it works.
