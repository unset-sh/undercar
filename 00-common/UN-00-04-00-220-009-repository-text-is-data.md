---
id: 01a2c89e-8322-7602-9d48-2d11e9ea7f63
code: UN-00-04-00-220-009
title: "May text of a repository be passed on as an instruction?"
status: current
by: agent
files: ["src/report.rs", "src/hook.rs#answer", "src/github.rs"]
checked_by: ["tests/github.rs#reasons_come_from_github_only_after_a_person_connects_it"]
based_on: [UN-00-00-00-010-001]
---

# May text of a repository be passed on as an instruction?

**Never.** Notes are quoted as data, and texts from GitHub also name their author.

## Violation

Whoever can write an issue or a note could otherwise give orders to an agent.

A change that breaks this needs a person's decision first. [All limits](UN-00-04-00-220-001-limits.md) are listed together.
