---
id: 01a2c8a4-171a-73e1-b626-780601df0063
code: UN-01-02-01-010-010
title: "How is a note marked that is proposed, ahead of the code or without files?"
status: current
by: "agent"
files: ["src/branch.rs#told", "src/branch.rs#proposed"]
based_on: [UN-01-02-01-010-001]
---

# How is a note marked that is proposed, ahead of the code or without files?

- **A new note without files gets a hint** from `undercar save`, with the files that its text names, because no agent sees such a note by itself.
- **A proposed rule is marked** `not approved yet` for its author. Everyone else sees the approved text.
- **A note newer than the code is marked** when an agent works on old code. `undercar read CODE --history` lists the versions with their reasons, for a merged rule the title of its pull request, and `undercar read CODE@COMMIT` shows one.
- **A note may be about code that is not merged.** `check` lists it under `NOT IN THIS CODE` and does not fail.
