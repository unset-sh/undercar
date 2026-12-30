---
id: 01a2c89e-4849-76b9-8646-040f90eb015e
code: UN-04-01-01-010-016
title: "Which rules and situations does an agent see before a commit?"
status: current
by: agent
files: ["src/remind.rs"]
based_on: [UN-04-01-01-010-002]
---

# Which rules and situations does an agent see before a commit?

`before_commit` in [remind.rs](../../src/remind.rs) names what the agent should look at once more before it commits: rules (220, 230) about files that the session changed and has not committed, and lists of situations (430). The agent read them when it opened the first file, before it knew what its change would do.

- **Silent about a note** if one of its test files changed: a test that the note names under `checked_by`, or one that names the note.
- **Each note comes once for each agent,** also for helpers, because they can commit too. With more than 2 of a kind, the next commits bring the rest.
- **It holds nothing back,** and `finish = false` turns it off.
- **It cannot tell** whether a changed test covers what is new, and a test inside a source file does not count.

On the four changes that the comparison of 30 December 2026 had shown, it named the rule that all agents had broken and the two lists that would have shown other faults, and nothing else. No agent has used it in real work yet.
