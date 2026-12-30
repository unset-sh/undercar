---
id: 01a2c51c-4b61-74d7-9dc6-b59e5683f75c
code: UN-04-02-01-330-001
title: "What would Undercar gain by staying open between calls?"
status: current
by: "agent"
files: ["src/main.rs"]
verified: "2026-12-30 at a680a3b"
---

# What would Undercar gain by staying open between calls?

At most half a second at the first look at a file, and nothing at the start of a cloud session. So Undercar still starts anew for each call. Nobody has decided this for good.

| Call, release build | Median of 7 |
| --- | --- |
| Hook, when it has nothing to say | 5 ms |
| Hook, first look at a file | 430 ms |
| `undercar search` | 420 ms |
| `undercar links` | 900 ms |

The start of a cloud session took 94 seconds, about 75 of them for the build. No process can stay open there, because the machine is new. [cloud-start.sh](../../scripts/cloud-start.sh) downloads a ready-made program for that.

A process that stays open would still have to look for changed files and notes at each call, so it would save less than the whole time. It could also hang, or show old notes.

**How:** each call timed as a new process in a cloud container with 4 cores, in this repository.

**Does not show:** the times on a Mac, or in a larger repository.
