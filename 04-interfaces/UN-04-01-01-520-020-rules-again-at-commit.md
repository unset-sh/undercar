---
id: 01a2c89e-74a3-73a3-9cbb-849ef896412a
code: UN-04-01-01-520-020
title: "Why do rules and situations come a second time, just before a commit?"
status: current
by: [owner, agent]
files: ["src/remind.rs"]
checked_by: ["tests/hook.rs"]
---

# Why do rules and situations come a second time, just before a commit?

**Rules and situations that no changed test covers come once more before a commit,** because a rule at the start comes before the agent knows what its change will do. In a comparison of four tasks with and without this program, all agents had read the rule against leaving something out silently. All broke it in the same command, in an output that they added later. The owner agreed on 30 December 2026.

The text holds nothing back.

**Take it out if it never helped:** after about 20 more pull requests, look in the log how often it came and whether tests were added after it. [UN-04-01-01-010-016](../04-interfaces/UN-04-01-01-010-016-before-a-commit.md) says how it works.
