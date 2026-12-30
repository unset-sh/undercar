---
id: 01a2c89e-633e-734c-8b93-9ad27891e50a
code: UN-04-01-01-520-004
title: "Why does the hook hold an agent back once at the end?"
status: current
by: agent
files: ["src/finish.rs"]
checked_by: ["tests/finish.rs"]
---

# Why does the hook hold an agent back once at the end?

**The hook holds an agent back once if a test that names a touched rule does not pass.** That is a fact which the agent can repair. The warning of an earlier hook, about files that usually change together, was a guess and a false alarm. The agent answered it, and that answer replaced its report.

After the agent was held back once, it may finish and explain.

**Instead of:**

- **Saying nothing at the end:** CI finds a broken rule too, but only after the agent has left.
- **Naming edited tests to the agent:** an edited test is not surely wrong. In 75 real changes of three repositories, an earlier test failed on the new code in 12, although the change was right. So such a test goes to the reviewer with `undercar check --summary`.

[UN-04-01-01-010-017](../04-interfaces/UN-04-01-01-010-017-at-the-end.md) says how it works.
