---
id: 01a2c89e-5e34-7790-b38b-534d82e87ac4
code: UN-04-02-01-010-007
title: "What did a session cost, and what became of its work?"
status: current
by: agent
files: ["src/outcome.rs", "src/client.rs"]
based_on: [UN-04-02-01-010-002]
---

# What did a session cost, and what became of its work?

The client's own file of the session tells which models worked and their tokens: input, output, read from and written to the cache. Requests that the client makes in the background, helpers of Codex and sessions without the hook are missing.

When `undercar log` runs, [outcome.rs](../../src/outcome.rs) looks each branch up in the history of the main branch as last fetched: merged by which pull request, reverted later, or no merge seen. A merge by squash or rebase is not seen. Whether merged work was reworked later is left out, because a later change of the same file can have any reason.
