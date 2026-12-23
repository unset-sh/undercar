---
id: 01a2a0cc-19e7-7142-9fed-c518bad6b034
ata: UN-03-03-01-040-002
title: "How do facts about code reach an agent?"
status: proposed
scope: unset-sh/undercar
related: [UN-04-01-01-040-002, UN-00-04-00-220-001]
---

# How do facts about code reach an agent?

`undercar links` ends with a few lines of facts that a tool worked out, below the notes. **A fact never becomes a note and is never committed**, because it changes with the code. A note keeps only what no tool can work out, such as a reason or a rule.

Alex asked on 23 December 2026 for these facts. How they are shown is an agent's choice, and a person has not reviewed it.

## Approach

| Fact | Comes from | Read in |
| --- | --- | --- |
| How often a file or function changed in the last 12 months, and the subjects of its last three commits | Git, through `gix` | [history.rs](../../src/history.rs) |

- **Only [`links`](../04-interfaces/UN-04-01-01-040-002-agents-ask-undercar.md) shows them.** [The hook](../04-interfaces/UN-04-01-01-040-003-agent-see-without-asking.md) stays with rules, decisions and planned work, because tests showed that more text distracts.
- **Nothing is stored.** Each call reads the source again, so a fact cannot be older than its source, and there is no index to rebuild or repair.
- **Changes are counted as `git log` counts them.** A merge counts only if it differs from every side. For a function, its text is compared in each version of the file, so moving it is no change.

## Tradeoffs

- A renamed file starts a new history. The answer then says since when the path exists.
- A function is found by its name, in the languages of [symbols.rs](../../src/symbols.rs). Where a file defines the name twice, only lines can be asked about, and the count is for the whole file.
- In Django, with about 1,000 commits a year, this adds less than 0.1 seconds to a call for a file, and 0.4 for a function
- No test shows yet that agents do better with these facts.
