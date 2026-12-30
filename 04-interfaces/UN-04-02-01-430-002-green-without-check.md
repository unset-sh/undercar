---
id: 01a2c446-9e97-70f4-bb63-899a46385547
code: UN-04-02-01-430-002
was: [UN-04-02-01-410-002]
title: "Did you try your check with nothing to check, and with a result that cannot be read?"
status: current
by: "agent"
files: ["src/named.rs","src/sync.rs"]
---

# Did you try your check with nothing to check, and with a result that cannot be read?

Checks here were green when nothing had been checked. Before you call a check done, try these states, because each one passed once:

- the thing it needs is missing: no notes, no approved rules, no `pytest`
- its input can't be read: not UTF-8, a link that leads nowhere, invalid TOML
- a name is misspelled, in a file and in the Git settings
- the program ends early after a good answer, with status 0 too, or a quiet option hides which program answered
- the output is cut at the start

A test that returns early because a program is missing looks passed. Six did that in CI. Let it fail where `CI` is set.

**Seen with:** pull request 268, 29 December 2026. The first repair of the crashed test program brought the same fault back when Cargo ran with `-q`.

**Fix:** done there. What stays is the list to try.
