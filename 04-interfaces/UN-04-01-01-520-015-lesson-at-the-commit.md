---
id: 01a2c89e-6f5a-76a2-a84b-c5a90b1e1b4c
code: UN-04-01-01-520-015
title: "Why is the lesson of a review asked for at the commit?"
status: current
by: [owner, agent]
files: ["src/hook.rs#lesson"]
checked_by: ["tests/hook.rs"]
---

# Why is the lesson of a review asked for at the commit?

**The request to save what broke a change comes at the commit after a review.** At the next task the details are gone, and at the end the text would take the place of the report.

**It exists because agents did not save situations by themselves:** in 7 sessions they saved one trap and no situation, although reviews in at least 4 of them had found some. The owner asked for it on 24 December 2026. Applied to 23 logged working copies, it would have come in 20.

It misses a fault that only a late test found, because the log could not tell such a failure from the ordinary ones while working. [UN-04-01-01-010-014](../04-interfaces/UN-04-01-01-010-014-lesson-after-review.md) says how it works.
