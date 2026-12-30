---
id: 01a2a027-a86e-70af-942e-7edf2800c443
code: UN-04-01-01-520-001
title: "Why does the hook show so little, and almost nothing at the end?"
status: current
by: [owner, agent]
files: [src/hook.rs]
checked_by: [tests/hook.rs, tests/finish.rs]
based_on: [UN-04-01-01-010-002]
---

# Why does the hook show so little, and almost nothing at the end?

**A person decided on 22 December 2026 that [the hook](../../src/hook.rs) shows only rules, decisions and planned work, each once per session, and says nothing when an agent finishes.** CI checks the rest. Later decisions added single lines, such as [the check of a touched rule at the end](UN-04-01-01-520-004-hold-back-once.md). An agent added that everything shown has to be certain. Earlier hooks said more, and most of it was in the way.

[Eight sessions with agents](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/05-evaluation/UN-05-01-01-320-002-did-8-agent-sessions-hook.md) used such a hook. It showed 38 notes, 10 of them repeats, and most had nothing to do with the task. Applied to the same sessions, the present rules leave 7. [The first 16 sessions](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/05-evaluation/UN-05-01-01-320-001-did-first-16-agent-sessions.md) had already shown no gain from calls. So the hook has not been shown to help either, and it stays only if a fair test in another repository shows that.

**Most lines that were added since have a decision of their own,** UN-04-01-01-520-004 to 520-021 in this folder. A new line needs a fact and not a guess, a moment at which the agent can act on it, a way to see in the log whether it helps, and a word on what would take it out again.

**Instead of:**

- **The likely file:** right in 169 of 400 past changes, and in 245 if three were named.
- **The likely test at the start of a task:** right in 62 of 229 fixes when the file had to be guessed too.
- **A similar earlier change:** right in 113 of 400.
- **A helper to reuse:** right in none of 24.

## Consequences

- A rule reaches an agent only through a link to the files or functions that it governs. A rule about everything belongs in `AGENTS.md`.
- An agent learns that it made a note untrue only from `undercar check` or from CI.
- The code that found files which change together is gone. [The last version](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/src/hook.rs) has it as `left_out`.
