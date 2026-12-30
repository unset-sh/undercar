---
id: 01a2a43c-8ace-7297-a47c-d3a3ca1e4efc
code: UN-01-02-01-010-001
title: "How can notes live on a branch of their own?"
status: current
by: agent
files: [src/branch.rs, src/sync.rs]
checked_by: [tests/branch.rs, tests/wait.rs]
based_on: [UN-00-04-00-220-001, UN-04-01-01-010-002]
tags: [network]
---

# How can notes live on a branch of their own?

`undercar branch` moves the notes folder out of the code onto two branches, `undercar/notes` and `undercar/rules`. Agents still see one folder. Notes that only inform are shared at once. A changed rule counts only after a person merges its pull request. [UN-01-02-01-520-001](../01-notes/UN-01-02-01-520-001-two-branches-by-type.md) says why. It is off until someone runs `undercar branch`. This repository moved on 23 December 2026.

| Branch | Holds | How it changes |
| --- | --- | --- |
| `undercar/notes` | all other types, with guidance from corrections (530), and [marks](UN-01-02-01-010-002-marks-on-notes.md) in `marks/` | `undercar save` and `undercar mark` push to it |
| `undercar/rules` | types 040, 210, 220, 230, 510 and 520, and `templates/` | only by pull request |
| `undercar/change/CODE-…` | the rules that changed for one reason | `undercar save` creates it, for a pull request into `undercar/rules` |

- **`undercar/` is a linked working tree of Git,** ignored on the branches of the code. A line in `.ignore` keeps it visible for ripgrep. `CODES.md` is generated and never saved.
- **Undercar follows references of its own,** `refs/undercar/notes` and `refs/undercar/rules`, which only move forward. If someone overwrites the history on the server, `sync` says so and keeps the old one.
- **[snapshot.rs](../../src/snapshot.rs)** reads the notes into an answer, and [branch.rs](../../src/branch.rs) holds nearly all of the rest.

## More

- [How the reason for a change is kept](UN-01-02-01-010-004-reasons-of-a-save.md)
- [Notes about code that is not merged yet](UN-01-02-01-010-005-waiting-notes.md)
- [What happens when two agents change notes](UN-01-02-01-010-008-joining-notes.md)
- [What is refused, and what is kept safe](UN-01-02-01-010-009-refused-and-kept-safe.md)
- [How notes are marked that are proposed or ahead of the code](UN-01-02-01-010-010-marked-notes-ahead.md)
- [Working without GitHub](UN-01-02-01-010-006-without-github.md) and [sending less](UN-01-02-01-010-007-sending-less.md)
- [What this does not solve](UN-01-02-01-010-003-unsolved-limits.md)
- [How to move a repository](UN-01-02-01-110-001-give-notes-a-branch.md)
