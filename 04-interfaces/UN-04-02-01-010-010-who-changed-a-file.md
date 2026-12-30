---
id: 01a2c89e-6150-70a3-8d72-0cd5886c85dc
code: UN-04-02-01-010-010
title: "How does the log tell whose change a file on disk is?"
status: current
by: agent
files: ["src/touched.rs"]
based_on: [UN-04-02-01-010-002]
---

# How does the log tell whose change a file on disk is?

[touched.rs](../../src/touched.rs) tells `change` from `renewed` by Git's own record of what was done in this clone. While Git is writing, it waits for the next call. In doubt it says `change`: after `git stash pop` and `git reset --soft`, for a file that `git merge --squash` or a cherry-pick joined from both sides, or if a commit and a pull fall into the same second. Before 24 December 2026 there was no `renewed`, and 76 of 702 changes were wrong for sure.

A change can still come from a person or a formatter. A change after the last tool call is missed.
