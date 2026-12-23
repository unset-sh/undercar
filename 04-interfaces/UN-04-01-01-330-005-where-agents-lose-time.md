---
id: 01a2a43b-1cae-71e5-8c74-581ae188f84b
code: UN-04-01-01-330-005
title: "Where do agents lose time in daily work?"
status: current
by: "agent"
verified: 2026-12-23 at 286b589
---

# Where do agents lose time in daily work?

In conflicts with the work of others and in missing programs. Long output, endless repetition and outdated library knowledge hardly occurred, so Undercar has no output filter, no loop alarm and no library documents.

| What was looked for | Found |
| --- | --- |
| Merges with conflicts | 7 of 20 |
| Sessions in which a program was missing | 7 of 16 |
| Test and build output that the agent had not shortened itself | 1 of 103 |
| The same command failing more than twice in a row | 0 of 99 runs |
| Compiler errors because of a library version | 0 of 7 |

Guessing the needed programs from CI files gave mostly noise in 7 public repositories. A repository has to name them itself.

**How:** 48 recorded sessions with one strong model, 41 of them tests, on 22 and 23 December 2026.

**Does not show:** what weaker models do. `undercar log` counts the same things in real use, and the next look is planned after about 20 sessions.
