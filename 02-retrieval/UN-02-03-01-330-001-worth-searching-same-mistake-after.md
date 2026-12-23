---
id: 01a2a43b-1bb2-708b-b398-5dda39b550cf
code: UN-02-03-01-330-001
title: "Is it worth searching for the same mistake after a fix?"
status: current
by: "agent"
verified: 2026-12-23 at 286b589
---

# Is it worth searching for the same mistake after a fix?

Yes, once and with a limit. Write the mistake as an [ast-grep](https://ast-grep.github.io) pattern, search the repository, and read the matches only if there are at most five. Of 75 places found this way, 9 were real bugs.

| Step | Count |
| --- | --- |
| Past fixes that were tried, in Django and Nushell | 100 |
| Fixes that fit a pattern | 52 |
| Patterns with at most 5 other matches | 37 |
| Places to read | 75 |
| Real bugs | 9 |

Reading all 75 places took about 24,400 tokens. Without the limit, most matches are noise.

**Changing a line to see whether a test notices does not find bugs.** 25% of such changes went unnoticed in functions that were fixed later, and 34% in others. It finds weak tests, with [cargo-mutants](https://mutants.rs) for example.

**How:** measured on 23 December 2026. One agent judged alone whether a place was a real bug.

**Does not show:** whether agents do this well by themselves. ast-grep matches a keyword argument in Python only through a regular expression.
