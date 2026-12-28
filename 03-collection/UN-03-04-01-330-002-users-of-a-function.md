---
id: 01a2be5f-27b2-7337-8b37-1692a84b7007
code: UN-03-04-01-330-002
title: "Which tool finds all users of a function, and where do repeated lines hide?"
status: current
by: "agent"
verified: 2026-12-28 at 1de08d9
---

# Which tool finds all users of a function, and where do repeated lines hide?

CodeGraph found most users of a function, and none found all. So agents may use such a tool to look, but never to delete.

| Users of a function that were found, against the TypeScript compiler | Zod | Effect |
| --- | --- | --- |
| CodeGraph 1.6.7 | 94% | 86% |
| Graphify 0.9.137 | 78% | 74% |
| `undercar links`, as a lower limit | 75% | 92% |

CodeGraph and Graphify both said "no users" for some functions that have users. The last line was measured on another choice of functions, so compare it with care.

**Repeated code:** jscpd 5 needs 0.4 seconds here. On 150 past changes of Django, Svelte and Vite it was silent in 123. In the other 27 the lines were really repeated, mostly on purpose. It finds the same lines, and not the same logic written in another way.

**How:** measured on 28 December 2026, without a model.

**Does not show:** that agents work better with one of them. [An earlier comparison](UN-03-04-01-330-001-graphs-or-text-search.md) found that graphs don't help to find the place of a bug.

**Follows:** Undercar rebuilds none of them. [It tells agents when to use those that a project has](../00-common/UN-00-06-00-520-001-existing-tools.md).
