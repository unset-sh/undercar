---
id: 01a2a43b-16a7-752f-9157-f210e2101634
code: UN-03-04-01-330-001
title: "Do code graphs find the place of a bug better than text search?"
status: current
by: "agent"
verified: 2026-12-23 at bd71f13
---

# Do code graphs find the place of a bug better than text search?

No. On 151 past bugs, a recording of the failing test found the faulty function most often, and plain text search came second. So Undercar builds on text search and connects no graph tool.

| The faulty function is among the first ten | Django, 119 bugs | Nushell, 32 bugs |
| --- | --- | --- |
| Functions that the failing test ran, sorted by text | 84% | 69% |
| Text search | 76% | 34% |
| [SCIP](https://github.com/sourcegraph/scip) | 55% | 3% |
| [codebase-memory-mcp](https://github.com/DeusData/codebase-memory-mcp) | 55% | 3% |
| Graphify | 48% | 0% |

Graphs fail where a test passes its input as text. Tests in Nushell run scripts, and no static link leads from there to the code.

**How:** measured on 23 December 2026, without a model. Each tool got the failing test and its error.

**Does not show:** that agents need any of this. In 16 sessions on 8 of these bugs all agents found the place without a recording. [This decision](../04-interfaces/UN-04-01-01-520-002-no-mcp-server-trace-debugger.md) follows from it.
