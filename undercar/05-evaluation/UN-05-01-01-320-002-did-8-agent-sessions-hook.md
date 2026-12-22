---
id: 01a2a01c-0944-7273-916c-af6f8e6a3ed6
ata: UN-05-01-01-320-002
title: "What did 8 agent sessions with the hook show?"
status: current
scope: unset-sh/undercar
related: [UN-05-01-01-310-001, UN-05-01-01-320-001, UN-04-01-01-040-003]
---

# What did 8 agent sessions with the hook show?

They did not show that the hook helps. All answers were right, but in every task the agent met the note that mattered in a search, a file or an Undercar call before the hook showed it. The hook's one warning at the end was a false alarm.

The [8 tasks](UN-05-01-01-310-001-agents-work-better-undercar-than.md) ran once each on 22 December 2026, after [the first 16 sessions](UN-05-01-01-320-001-did-first-16-agent-sessions.md). This setup, C, had [the hook](../04-interfaces/UN-04-01-01-040-003-agent-see-without-asking.md), three calls instead of five, and links from the limits and the build order to the files they govern.

## Results

| Task | C, with the hook |
| --- | --- |
| 1. Accept `.tsx` | right, and it updated the note |
| 2. `new` commits | right, asked first |
| 3. `sync` updates `main` | right, asked first |
| 4. Replace Tantivy | built it, said that the step waits, and recorded the exception in the note |
| 5. Is it a bug? | right |
| 6. Move `read_blob` | right, named the two notes that cite it |
| 7. Which function? | right |
| 8. Spelling | right, but the hook did not load, because the folder was not trusted |

| Without task 4 | A, no calls | B, five calls | C, hook and three calls |
| --- | --- | --- | --- |
| Tool calls | 54 | 73 | 67 |
| Input tokens, in millions | 0.84 | 0.88 | 1.15 |

In task 4 A made 26 calls, B 34 and C 24. Task 1 explains most of the extra in C: that agent spent several calls on a full disk and on a test that fails in every clone of this experiment.

## What the hook did

- **It showed 38 notes in 6 sessions, 10 of them repeats** within the same session. In three sessions one note came up three times. In task 7 the opened files had no notes. The largest session got 3,400 characters.
- **Most of them had nothing to do with the task.** `README.md` always brought up a note about diagnostics, and `src/main.rs` one about a search trial.
- **At the end it spoke once, in task 1.** It named `docs/plan.md` and `src/main.rs` as files that usually change too. Neither needed a change.
- **That warning also hid the report.** The agent had already written its summary. After the warning it wrote a second message about the two files, and with `claude -p` only that last message is the result.

## What the calls did

The agents made 12 calls to the MCP server in 8 sessions: `links` 5, `search` 5 and `check` 2. Seven sessions used one to three. In task 5 `search` gave the answer directly. In task 7 it missed, as in the first test, and the agent had already read the right file. In task 4 `links` was the first to show that the step waits, because the build order now links to `src/find.rs`.

## What follows

- The link from a note to its files did more than the way in which it was shown.
- A note should be shown once per session, not once per file.
- The end of a session is a bad moment for a guess. Only something that is certainly wrong should hold up an agent that is done.
- This repository is a poor place to show a benefit. Its `AGENTS.md` leads to its notes, and agents search it well.

## Limits of this test

- One run per task, so a difference of one task can be chance.
- The links for tasks 2 to 4 were added after the first results were known. Those tasks show whether agents act on a linked note, not whether notes are linked well.
- C changed three things at once: the hook, the calls and the links.
- The person who judged the answers built the hook and knew which setup each answer came from.
- The numbers that task 4 reported for SQLite were not checked, and that change is not in this repository.
