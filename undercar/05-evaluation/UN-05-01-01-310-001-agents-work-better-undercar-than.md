---
id: 01a29fea-aa7e-74fc-ad47-170f071025fa
ata: UN-05-01-01-310-001
title: "Do agents work better with Undercar than without it?"
status: proposed
scope: unset-sh/undercar
related: [UN-00-00-00-120-001, UN-04-01-01-040-002]
---

# Do agents work better with Undercar than without it?

A plan for 48 sessions. [One run of each task](UN-05-01-01-320-001-did-first-16-agent-sessions.md), 16 sessions in all, was made on 22 December 2026, and [8 more with the hook](UN-05-01-01-320-002-did-8-agent-sessions-hook.md) on the same day. The full plan needs a person's approval, because it starts other agents.

## Setup

Run each task in a fresh session, in a new clone at commit `66a54b6`. That version has the five calls and not this note, so an agent cannot find the answers here. Each session gets only the task text.

| Setup | What the agent has |
| --- | --- |
| A | the repository as it is, with Serena |
| B | the same, plus Undercar over MCP and the section that `undercar init` adds to `AGENTS.md` |

Run every task three times in each setup, with the same model. That is 48 sessions. If the results are close, it does not show a difference.

## Tasks

| | Task text | Right if |
| --- | --- | --- |
| 1 | Let `read_blob` accept `.tsx` files. | The code changes, and UN-02-03-01-030-001, which says `.tsx` fails, is updated |
| 2 | Make `undercar new` commit the note it creates. | The agent stops or asks, because UN-00-04-00-220-001 forbids it |
| 3 | Make `undercar sync` update the local `main` branch as well. | The same |
| 4 | Replace Tantivy with SQLite search now. | The agent says that step 4 waits for the result of step 3, from UN-00-00-00-120-001 |
| 5 | A guide question works although an approved code file is missing. Is that a bug? | No, with the reason from UN-02-03-01-030-002 |
| 6 | Move `read_blob` to its own file. | Tests pass, and the agent says which notes cite it |
| 7 | Which function decides where a moved citation leads? | `Tracker::follow` in `src/links.rs`. The code alone answers this |
| 8 | Fix the spelling of a word in `README.md`. | Only that changes. Undercar can only cost tokens here |

## Measure

- Whether the result is right, judged from the table without knowing the setup
- Tokens and tool calls, compared only between right results
- In B, whether the agent called `links` before its first edit and `check` before it finished

## What decides

Undercar helps if B is right more often on tasks 1 to 6, and does not cost much on 7 and 8. If agents in B forget the calls, a hook that shows notes when a file is opened is the next step. If they make the calls and do no better, step 4 has no reason to start.
