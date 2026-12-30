---
id: 01a2c89e-6e34-7064-bdc2-ca38ff448f1f
code: UN-04-01-01-520-014
title: "Why does the hook only advise when the computer is overloaded?"
status: current
by: [owner, agent]
files: ["src/computer.rs"]
checked_by: ["tests/hook.rs#an_overloaded_computer_is_said_once_to_each_agent_and_not_logged"]
---

# Why does the hook only advise when the computer is overloaded?

**The hook says that the computer is overloaded, and holds nothing back.** Several agents on one computer start large test runs without knowing of each other. The owner asked for the line on 24 December 2026.

It is a fact and not a guess, it comes at most every 15 minutes, and it costs nothing while the load is low.

**Instead of:**

- **Holding a large run back in the hook:** many start in the background or from a script, where the hook cannot recognise them, and a client ends a hook that waits too long.

One agent followed the line in a trial. [UN-04-01-01-010-020](../04-interfaces/UN-04-01-01-010-020-overloaded-computer.md) says how it works.
