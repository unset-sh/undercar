---
id: 01a2a43b-1ab1-7433-9e5e-2e0144a625b3
code: UN-04-01-01-330-004
title: "Can Git history show which change is safe to merge without a person?"
status: current
by: "agent"
verified: 2026-12-23 at 4f25f34
---

# Can Git history show which change is safe to merge without a person?

No, not for code. Even the calmest code changes were later reverted or blamed for a bug too often. Only changes to plain documents were clearly safer.

| Kind of change | Later reverted or blamed, of 1,000, all 12 projects | Django alone |
| --- | --- | --- |
| Documents only | 2 | 5 |
| Tests or comments only | 5 | 12 |
| Small tested code change in a calm file | 16 | 46 |
| All others | 15 | 81 |

Django is the best measure, because its fixes usually name the change that caused the bug. A fitted formula did not help enough.

**Taking a change back works only soon after it.** A revert had no conflict in 90% of cases after 1 later change to the same files, in 67% after 10 and in 47% after 50. Half of the reverts came within 3 days, but half of the changes blamed for a bug were blamed only after 4 months or more.

**How:** 51,160 changes in 12 open projects, measured on 23 December 2026 from Git alone.

**Does not show:** how changes by agents compare with those by people. A bug that nobody traced back is not counted.
