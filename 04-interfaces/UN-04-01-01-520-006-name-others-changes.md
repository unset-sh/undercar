---
id: 01a2c89e-653b-7375-aea6-6d2d23837943
code: UN-04-01-01-520-006
title: "Why does the hook say what others changed, and not warn of loops or long output?"
status: current
by: [owner, agent]
files: ["src/others.rs"]
checked_by: ["tests/others.rs"]
---

# Why does the hook say what others changed, and not warn of loops or long output?

**The hook says what others changed at the same time,** when a file is opened and, for conflicts with the main branch, at the end. 7 of the first 20 merges here had conflicts, mostly in the hook and in `src/setup.rs`. The owner agreed on 23 December 2026.

**Instead of:**

- **A warning about loops:** in 48 sessions no command failed more than twice in a row.
- **Shorter output of commands:** agents had already shortened the output of 102 of 103 build and test commands.

[UN-04-01-01-010-019](../04-interfaces/UN-04-01-01-010-019-others-changes.md) says how it works. Whether agents act on the lines is not known.
