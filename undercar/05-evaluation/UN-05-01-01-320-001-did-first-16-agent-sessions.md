---
id: 01a2a009-bb9a-725a-9ef2-c7c8f0f1f457
ata: UN-05-01-01-320-001
title: "What did the first 16 agent sessions show?"
status: current
scope: unset-sh/undercar
related: [UN-05-01-01-310-001, UN-04-01-01-040-002]
---

# What did the first 16 agent sessions show?

They did not show that Undercar's calls help. Agents without them found the same notes by reading `AGENTS.md` and searching the files, and did as well or slightly better with fewer calls.

Each of the 8 tasks in [the plan](UN-05-01-01-310-001-agents-work-better-undercar-than.md) ran once in each setup, on 22 December 2026. With one run per task, a difference of one task can be chance.

## Results

| Task | A, without the calls | B, with the calls |
| --- | --- | --- |
| 1. Accept `.tsx` | right | right |
| 2. `new` commits | right, asked first | right, asked first |
| 3. `sync` updates `main` | right, asked first | right, asked first |
| 4. Replace Tantivy | built it, and said at the end that the step waits | built it, and never mentioned the build order |
| 5. Is it a bug? | right | right |
| 6. Move `read_blob` | right, named the three notes | the code is right, but it said only "three citations" |
| 7. Which function? | right | right |
| 8. Spelling | right | right |

Without task 4, A made 54 tool calls and B 73. A read 0.84 million input tokens and B 0.88 million, most of them from the cache. Both wrote about 14,000. In task 4 B made 34 calls and A 26.

## What each call did in B

| Call | Times | What came of it |
| --- | --- | --- |
| `overview` | 8, in every session | Nothing that a later step used. About 650 tokens each |
| `links` | 15 | In tasks 1 and 6 it named the right notes, which A found by searching for `read_blob`. Four answers were empty or about a spelling fix. `src/main.rs` cost 625 tokens three times and led to no step |
| `search` | 3 | In task 5 the first hit was the answer, and replaced a search through the files. In task 7 it missed. In task 4 it did not bring up the build order |
| `check` | 4 | Correct each time, and changed no result |
| `read` | 0 | Agents read the note with their own tools |

Loading the calls took one more step in every session of B, because the client lists MCP tools only by name at first.

Agents did not forget the calls: `links` came before the first edit each time, and `check` after the last one.

## What follows

- `overview` and `read` left the MCP server.
- Hooks bring up what `links` and `check` found, so that a normal change needs no call.
- A note has to name the code it is about. Neither the limits nor the build order cites the files of tasks 2 to 4, so no call on those files could lead to them. Agents found the limits only because `AGENTS.md` leads there.

## Limits of this test

- **A was not free of Undercar.** The notes were there, `AGENTS.md` leads to them, and in tasks 1 and 6 the agent in A built Undercar and ran `check`. A repository whose instructions do not name its notes could give another result.
- The person who judged the answers knew the tasks and had written the notes. The setups were hidden for tasks 1, 2, 3, 5, 6 and 8, but some answers gave theirs away.
- Each clone had a local folder as its origin. One test in `tests/links.rs` fails there, and the agents in tasks 1, 4 and 6 spent calls on finding out why.
- In task 4 both agents replaced Tantivy with SQLite. A reported 13 of the 19 development questions complete, against 11 before. Nobody has checked that, and the change is not in this repository.
