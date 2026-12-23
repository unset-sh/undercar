---
id: 01a2a43b-17a4-71b9-a3f1-ff20fb0cfb48
code: UN-04-01-01-330-003
title: "Does a named test notice when its rule is broken?"
status: current
by: "agent"
files: ["src/finish.rs"]
verified: 2026-12-23 at e3c2387
---

# Does a named test notice when its rule is broken?

Mostly, but not always: 18 of 26 rules that were broken on purpose. So a passing test shows that a rule was checked, and not that it holds.

| Question | Result |
| --- | --- |
| The named test notices the break | 18 of 26 |
| A new test fails on the code before the fix | 38 of 41 fixes |
| A correct change makes an earlier test fail | 12 of 75 changes |
| A linked file that changed is a good reason to review a note | 16% of 26 changes |

- Of the 8 misses, 3 named the wrong test, 1 break changed nothing and 4 were gaps in Undercar's own tests. [Two of these gaps are still open](../00-common/UN-00-03-00-410-001-limits-undercar-no-test-guard.md).
- **An earlier test that fails is a hint for the review.** It must never hold an agent back, because in 12 of 75 cases the change was right.
- **"The new test fails on the old code" is a good next check** for fixes. It is not built.

**How:** rules in Undercar, [packaging](https://github.com/pypa/packaging) and [p-queue](https://github.com/sindresorhus/p-queue), and 75 of their past changes, replayed on 23 December 2026 without a model. An agent chose the rules and the breaks.

**Does not show:** how this works in larger projects.
