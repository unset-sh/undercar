---
id: 01a2a139-43cb-73c9-9f63-66da4d61355e
code: UN-04-01-01-520-002
title: "Why is there no MCP server, trace or debugger?"
status: current
by: [Alex, agent]
files: [Cargo.toml, src/main.rs]
based_on: [UN-04-01-01-010-001, UN-00-06-00-520-001]
---

# Why is there no MCP server, trace or debugger?

**A person decided on 23 December 2026 to take them out before the first version reaches `main`.** Agents run `undercar search`, `links` and `check` as commands, and read the rest from [the hook](UN-04-01-01-010-002-agent-see-without-asking.md).

In 16 sessions on 8 real bugs in Django and Nushell, agents fixed every bug with and without Undercar. The 8 that had `undercar trace` and the debugging agent never used either. With Undercar they made 54 calls instead of 46 before the right change and read 44% more text. These repositories had no notes, so the calls found nothing.

- **The server only repeated the commands.** It needed two more settings files in each repository, a question from the client before its first use, and two large dependencies. Agents in these clients have a shell.
- **`undercar trace` was the largest single file**, and needed a recorder for each language.
- **The debugger was a file of instructions for each client.** An agent can start a debugger without it.

## What could bring them back

- A client without a shell needs the server. [mcp.rs](https://github.com/unset-sh/undercar/blob/1fdad27bb32468fb3a12ec6701404d63f654975a/src/mcp.rs) is short and returns the text of the commands.
- The test covered one strong model, and bugs with a failing test. A weaker model or a bug without one could gain from [trace.rs](https://github.com/unset-sh/undercar/blob/1fdad27bb32468fb3a12ec6701404d63f654975a/src/trace.rs).
