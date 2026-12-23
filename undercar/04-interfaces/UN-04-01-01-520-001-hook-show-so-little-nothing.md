---
id: 01a2a027-a86e-70af-942e-7edf2800c443
ata: UN-04-01-01-520-001
title: "Why does the hook show so little, and nothing at the end?"
status: current
scope: unset-sh/undercar
related: [UN-04-01-01-040-003]
---

# Why does the hook show so little, and nothing at the end?

**A person decided on 22 December 2026 that [the hook](../../src/hook.rs) shows only rules, decisions and planned work, each once per session, and says nothing when an agent finishes.** CI checks the rest.

[Eight sessions with agents](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/05-evaluation/UN-05-01-01-320-002-did-8-agent-sessions-hook.md) used a hook that said more. It did not help, and most of what it showed was in the way:

- It showed 38 notes, 10 of them repeats, and most had nothing to do with the task. Applied to the same sessions, the present rules leave 7.
- Its only warning at the end was a false alarm about files that usually change together. The agent answered it, and that answer replaced its report.

[The first 16 sessions](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/05-evaluation/UN-05-01-01-320-001-did-first-16-agent-sessions.md) had already shown no gain from the calls. So the hook has not been shown to help either, and it stays only if a fair test in another repository shows that.

## One test after a change

This part is a draft, and no person has confirmed it. A repeat of 229 fixes in Django and Nushell named a test for 135 of them, and 100 were tests that the fix changed. But in 16 sessions on real bugs every agent ran the right tests by itself, often in the command that made the change. So the hook names a test only to an agent that has run none, and it stays only if a fair test shows that this helps.

**Instead of:**

- **Three tests:** the second was right in 1 of 10 cases.
- **Source files that change together:** right in 5 of 73 cases.
- **A further test, found by its name:** right in 1 of 8 cases.

## Consequences

- A description of code never appears by itself, because it is wrong as soon as the code changes. `undercar links` lists it.
- A rule reaches an agent only through a link to the files that it governs. A rule about everything belongs in `AGENTS.md`.
- An agent learns that it made a note untrue only from `undercar check` or from CI.
- The code that found files which change together is gone. [The last version](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/src/hook.rs) has it as `left_out`.
