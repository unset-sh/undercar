---
id: 01a2c89e-7098-76da-bb8d-5c81ad4e8af2
code: UN-04-01-01-520-016
title: "Why is an agent asked for a second look at repairs, and only once?"
status: current
by: agent
files: ["src/hook.rs#second_look"]
checked_by: ["tests/hook.rs"]
---

# Why is an agent asked for a second look at repairs, and only once?

**One text asks for a second look after at least 20 lines of repairs,** because repairs bring new faults. In pull requests 143 to 231, a second look found some in at least 10 of 14 cases, and at least 13 more were finished without one. Riskier changes were probably the ones looked at twice.

**Once in a session is the limit,** because each look can lead to a next repair.

Applied to the logs of 29 sessions, a simpler form came in 14, and in 3 of them it was clearly not needed. [UN-04-01-01-010-015](../04-interfaces/UN-04-01-01-010-015-second-look.md) says how it works.
