---
id: 01a2c89e-7ade-7737-bddc-22a9f5e9de14
code: UN-04-02-01-520-001
title: "Why does this repository no longer share its logs?"
status: current
by: [owner, agent]
files: [".undercar.toml", "src/share.rs"]
---

# Why does this repository no longer share its logs?

**The owner decided on 23 December 2026 to stop sending logs to the public branch.** Anyone could see when agents worked, on which files and which rules they were shown. One branch cannot be private in a public repository.

`logs = "fetch"` in `.undercar.toml` keeps new logs on their machines. The earlier ones stay on the branch. A place of its own is possible for logs, and [UN-04-02-01-010-009](../04-interfaces/UN-04-02-01-010-009-collecting-logs.md) says how.
