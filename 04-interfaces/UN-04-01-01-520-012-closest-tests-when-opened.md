---
id: 01a2c89e-6c16-71fe-ad22-8149c7245ef6
code: UN-04-01-01-520-012
title: "Why does a file bring up its closest tests when it is opened, and not at the change?"
status: current
by: [owner, agent]
files: ["src/hook.rs#testing", "src/related.rs"]
checked_by: ["tests/hook.rs"]
---

# Why does a file bring up its closest tests when it is opened, and not at the change?

**The closest tests come when a file of code is first opened,** because three of three watched agents changed files with a script that also ran the tests in the same command. At the change it would have been too late.

**They come because runs of all tests cost much time.** One recorded agent spent 10.5 of 11.6 minutes on two such runs, and in three threads about 89 of 217 minutes went into builds and tests. The runbook that says which tests to run had appeared in none of 16 sessions.

**This is no guess about the task.** The file is known by then: where one test could be named for a known file, it was right in 100 of 135 cases. The line can still name too many tests.

The owner agreed on 24 December 2026. The minutes that later agents spend on tests have to show whether it helps. [UN-04-01-01-010-012](../04-interfaces/UN-04-01-01-010-012-closest-tests.md) says how the tests are found.
