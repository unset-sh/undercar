---
id: 01a2c89e-42c6-77ac-b932-c11311d2f0d3
code: UN-04-01-01-010-011
title: "Which runbook, dropped attempt and explanation does an agent see at a file?"
status: current
by: agent
files: ["src/hook.rs#practice"]
based_on: [UN-04-01-01-010-002]
---

# Which runbook, dropped attempt and explanation does an agent see at a file?

`practice` in [hook.rs](../../src/hook.rs) writes one line about a file, such as:

```text
For src/pump.rs. Runbook: How do I try the pump? [by an agent, checked 2026-01-01] undercar read CODE. Tried before and dropped: Does a cache help? [by an agent, unchecked] undercar read CODE. Explained in: How does the pump start? [by an agent, unchecked] undercar read CODE
```

- **The runbook** (110) has to name the file under `files`. If several do, the one that names the fewest files comes first, then the one that was checked last. One that agents called useless here or doubted comes later.
- **What was dropped** is the newest finding (410) that names the file and has a reason under `**Dropped because:**`. An empty label from the template does not count. The line about findings then leaves it out, but still counts it.
- **The situations to try** (430) are what broke earlier changes of the file. If several lists name it, the line counts the rest.
- **What explains the file** is the concept (010) or code note (030) that names it under `files`, chosen like the runbook.
- **A note about the function that changes** comes first in each of these.
- **Only titles,** with [how sure each note is](../01-notes/UN-01-02-01-010-002-marks-on-notes.md#how-sure-a-note-is). A doubt that another agent left comes below. A file gets this line once per session, also if a task named it before.
