---
id: 01a2c89e-7f08-75d0-97a6-edff0afd5a38
code: UN-00-04-00-220-005
title: "May Undercar change another repository?"
status: current
by: agent
files: ["src/connect.rs", "src/sync.rs"]
checked_by: ["tests/connect.rs#sync_changes_no_branch_and_no_file"]
based_on: [UN-00-00-00-010-001]
---

# May Undercar change another repository?

**Never its code, branches or tags.** In a repository that a person connected, `sync` updates only `origin/*`, never a branch, tag or file.

There is one exception: `undercar sync` pushes [the logs](../04-interfaces/UN-04-02-01-010-009-collecting-logs.md) to the branch `undercar/logs` of the repository that `share` under `[log]` names, once a person agreed to that address.

## Violation

Someone may work in that repository at the same moment and would not know who changed it.

A change that breaks this needs a person's decision first. [All limits](UN-00-04-00-220-001-limits.md) are listed together.
