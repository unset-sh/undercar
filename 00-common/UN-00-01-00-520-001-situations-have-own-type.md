---
id: 01a2c89e-76c2-731c-bd8a-59201b249e0b
code: UN-00-01-00-520-001
title: "Why do situations to try have a type of their own?"
status: current
by: [owner, agent]
files: ["src/codes.rs", "src/remind.rs"]
checked_by: ["tests/hook.rs"]
---

# Why do situations to try have a type of their own?

**Lists of what to try before a change is done have the type 430.** They stood among the findings (410), and about half of them were such lists. A finding says what is wrong today and goes away with its repair. A list of situations stays and grows, and it is shown a second time before a commit.

**Undercar had to guess which finding was a list,** by counting its points. That was wrong for two of them: a list with two points was missed, and a finding with three was taken for one.

The owner agreed on 30 December 2026.
