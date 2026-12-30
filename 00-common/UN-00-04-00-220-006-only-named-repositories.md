---
id: 01a2c89e-7ffa-7679-b51b-726ec323e792
code: UN-00-04-00-220-006
title: "Which repositories may Undercar read?"
status: current
by: agent
files: ["src/connect.rs", "src/import.rs", "src/collect.rs"]
checked_by: ["tests/connect.rs#a_config_can_suggest_but_not_connect"]
based_on: [UN-00-00-00-010-001]
---

# Which repositories may Undercar read?

**Only the one that an agent works in, and those that a person connected or named.** A repository can suggest another one in `.undercar.toml`, and nothing more. When a person runs `undercar import hooks` at a terminal, it also reads the repositories that the hook settings of the named one list, to show what each hook runs.

## Violation

A stranger's repository could otherwise make an agent read private code and carry it into its answers.

A change that breaks this needs a person's decision first. [All limits](UN-00-04-00-220-001-limits.md) are listed together.
