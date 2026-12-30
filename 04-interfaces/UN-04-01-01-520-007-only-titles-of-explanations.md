---
id: 01a2c89e-6672-731d-aa9c-4ea42260510c
code: UN-04-01-01-520-007
title: "Why does a file bring up only the titles of its findings, runbooks and explanations?"
status: current
by: [owner, agent]
files: ["src/hook.rs#finding", "src/hook.rs#practice"]
checked_by: ["tests/hook.rs"]
---

# Why does a file bring up only the titles of its findings, runbooks and explanations?

**A finding, a runbook, a dropped attempt, a list of situations and an explanation appear only with their title and how to open them.** What they say can be out of date, and [earlier sessions](UN-04-01-01-520-001-hook-stays-quiet.md) showed that more text gets in the way. A rule or decision comes with its first sentences, because it still holds when the code changes.

**They appear at all because nobody searches for what they don't know about:**

- **Findings:** one was saved on a trial copy, and the next agent that opened the file heard only that no rule was about it.
- **Runbooks:** two named `src/hook.rs`, and an agent that opened it saw neither. A search for almost the exact title of the one for starting Undercar listed it fifth.
- **Explanations:** of 11 logged sessions that changed the hook, one had opened the note that describes it. Later agents had to repair that note several times.

**Of several, the one about the fewest files is named,** because it fits best.

The owner agreed to the lines about findings and runbooks on 23 December 2026. The log records each time that one is shown. Look at it after about 20 more sessions. If agents rarely open what it names, take the line out again.
