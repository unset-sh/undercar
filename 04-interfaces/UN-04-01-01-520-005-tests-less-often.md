---
id: 01a2c89e-643a-7104-a3cd-0d2783e440a9
code: UN-04-01-01-520-005
title: "Why do the tests of a rule not always run again at the end?"
status: current
by: [owner, agent]
files: ["src/finish.rs"]
checked_by: ["tests/finish.rs"]
---

# Why do the tests of a rule not always run again at the end?

**After the tests of a rule passed, they run again in the same session only if something changed that can matter to them:** the rule, a file that it names, its tests, or any file that is neither code nor text for people. The reason is time. In 107 such runs, 19 would have been left out, 9 of 54 minutes.

So a break in code that the rule does not name can pass here, and CI has to find it. The owner agreed to that on 24 December 2026.
