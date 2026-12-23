---
id: 01a2a43b-14b6-7496-90f9-6ad2a9fdb604
code: UN-04-01-01-330-002
title: "Which guesses about a task are right often enough to show?"
status: current
by: "agent"
verified: 2026-12-23 at 286b589
---

# Which guesses about a task are right often enough to show?

None that was tried, except the closest test once the changed file is known. An agent can't tell a guess from a fact, so the hook shows only what is certain.

| Guess | Right |
| --- | --- |
| The first file, from the title of the task | 42% of 400 changes |
| The right file among the first three | 61% of 400 changes |
| The test, from the guessed file | 27% |
| A similar earlier change | 28% |
| An existing helper to reuse | 0 of 24 |
| Files that usually change together | 5 of 73 |
| One test, once the changed file is known | 100 of 135, on 229 fixes |

**How:** past changes of Django, Nushell, Vite and Hugo were replayed, with the title of the change as the task. No model took part. The last two rows come from separate replays.

**Does not show:** whether an agent works better or worse with such a hint. In 16 sessions on real bugs all agents found and ran the tests by themselves, so the test line would have added nothing there.
