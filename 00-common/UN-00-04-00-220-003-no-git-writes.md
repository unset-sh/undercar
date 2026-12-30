---
id: 01a2c89e-7d00-7256-a458-8fc978fffc52
code: UN-00-04-00-220-003
title: "May Undercar commit, push or change Git history?"
status: current
by: agent
files: ["src/branch.rs", "src/branch/claim.rs", "src/checkout.rs", "src/share.rs"]
checked_by: ["tests/branch.rs#a_rule_that_an_editor_committed_goes_to_a_person", "tests/branch.rs#a_copy_on_the_free_branch_does_not_hide_a_rule", "tests/log.rs#logs_of_two_machines_meet_on_a_branch_and_nothing_else_moves"]
based_on: [UN-00-00-00-010-001]
---

# May Undercar commit, push or change Git history?

**Never on a branch of the code, and it never overwrites a history.** Commands such as `new` and `move` edit files and print what they changed. The agent and a person review that in Git.

There are two exceptions, each on branches of their own:

- **`undercar/logs`,** which [`undercar sync` writes](../04-interfaces/UN-04-02-01-010-002-usage-log.md) once `.undercar.toml` names a place under `[log]`. It holds only logs and needs no checkout.
- **[Notes](../01-notes/UN-01-02-01-010-001-notes-branches.md),** once a person ran `undercar branch`:
  - `undercar save` pushes notes, `undercar mark` [a mark on one](../01-notes/UN-01-02-01-010-002-marks-on-notes.md), and `undercar task start` [who has a task](../04-interfaces/UN-04-01-01-010-009-open-tasks.md). With `--by` it also pushes that a person agreed, and nothing else of the note.
  - The next `undercar sync` or session pushes notes that could not be pushed, or that someone committed in their folder. A rule in such a commit goes to a branch of its own, where it waits for a person's yes.
  - Only `undercar approve` changes `undercar/rules`, after a person read the change and said yes at a terminal.

## Violation

A commit or a push that nobody asked for can publish unfinished work, and an overwritten history loses the work of others.

A change that breaks this needs a person's decision first. [All limits](UN-00-04-00-220-001-limits.md) are listed together.
