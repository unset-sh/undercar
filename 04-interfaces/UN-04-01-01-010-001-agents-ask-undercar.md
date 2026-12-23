---
id: 01a29fe6-4813-7286-ba3f-cdac48208527
code: UN-04-01-01-010-001
was: [UN-04-01-01-040-002]
title: "How do agents ask Undercar?"
status: current
by: agent
based_on: [UN-00-04-00-220-001, UN-03-05-01-010-001]
---

# How do agents ask Undercar?

Rarely: [a hook](UN-04-01-01-010-002-agent-see-without-asking.md) brings up the rules, decisions and planned work about a file. For the rest there are three read-only commands. [There is no MCP server](UN-04-01-01-520-002-no-mcp-server-trace-debugger.md).

| Command | When | Returns |
| --- | --- | --- |
| `search` | there is a question | up to 10 short excerpts from notes, documents and code |
| `links` | the other notes about a file matter, or the client runs no hook | the notes and decisions about it, what it links to, its [closest tests, or a graph](../03-collection/UN-03-04-01-010-001-links-between-code-notes-tests.md), and [facts such as its last changes and failing tests](../03-collection/UN-03-03-01-010-002-facts-about-code-reach-agent.md) |
| `check` | a change is finished | notes that are now out of date, and broken links. With `--review`, [what a second agent needs to review it](UN-04-01-01-010-003-second-agent-review-change.md) |

`undercar overview` and `undercar read` exist too, and agents are not told about them. [The first test](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/05-evaluation/UN-05-01-01-320-001-did-first-16-agent-sessions.md) offered both. Every agent called `overview` and none used what it said. None called `read`, because they already have a tool that reads files.

## Approach

- **No settings.** A command reads the repository it is started in, and besides that only repositories that [a person connected](../03-collection/UN-03-05-01-010-001-agents-read-other-repositories.md).
- **Every call reads the files again**, with uncommitted edits. There is no index to refresh.
- **An answer works as the next question.** Every path, code and `OWNER/NAME//PATH` in an answer can be passed to `links` or `undercar read`.
- **File text has line numbers in front.** No line of a file can then pass for Undercar's own words, and an agent can cite lines without counting.
- **The last line says what was left out**, and how to get it. An unknown filter or path is an error with the valid choices, because an empty answer would look like a fact.
- **Status is a label.** `read` and `links` return every note with its status. Only `search` leaves out historical and superseded notes by default. It counts them, and `status` brings them back.
- **Search ranks each repository on its own.** Two of every three places go to the repository the agent is in.

## Tradeoffs

- Before [its new ranking](../02-retrieval/UN-02-02-01-520-001-undercar-search-rank-finds.md), search on the 19 development questions returned every expected range for 11 of them, against 12 for the earlier modes with hand-picked files. [Step 4](../00-common/UN-00-00-00-120-001-build-order.md) replaces the search engine and has to reach 12.
- Reading everything again takes 0.1 seconds here. With 13,000 files a call takes about 2 seconds and a search 4.
- Edits in other worktrees are not shown yet.
- [One small test](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/05-evaluation/UN-05-01-01-320-001-did-first-16-agent-sessions.md) did not show that agents do better with the calls. Neither did [a second one](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/05-evaluation/UN-05-01-01-320-002-did-8-agent-sessions-hook.md) with the hook.
