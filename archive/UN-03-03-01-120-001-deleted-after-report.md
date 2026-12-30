---
id: 01a2c4b5-8357-7318-ad9e-6b95dfc9e1fc
code: UN-03-03-01-120-001
title: "Notice a file that was deleted after a report was written"
status: archived
archived: {from: current, done: "28abdd7e7095", reason: "2 lines only ticked off"}
by: ["agent","owner"]
files: ["src/compare.rs","src/reports.rs"]
scope: "unset-sh/undercar@claude/project-thread-alvn0n"
---

# Notice a file that was deleted after a report was written

`undercar check --since main --before FOLDER` calls a failed test repaired although a file was deleted after the report was written. Editing a file after the report is noticed, deleting one is not, because only files that still exist are compared.

**Seen with:** a repository with two Python files, a `junit.xml` from before with a failed test and a newer one where it passes, then `rm helper.py`. The answer was "test k one failed before, and passes".

**Done when:**

- [x] check --before does not count a problem or failed test as gone if a file was deleted after the report was written.
- [x] A test fails without the change.
