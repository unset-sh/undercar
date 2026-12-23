---
id: 01a29fac-8b94-7723-9923-300b394c27cc
ata: UN-00-01-00-230-001
title: "How are notes and code named?"
status: current
scope: unset-sh/undercar
related: [UN-00-00-00-010-001, UN-00-02-00-110-001]
---

# How are notes and code named?

Version 1. Every note has two names. The `id` is a UUIDv7 that never changes. The `ata` is a readable code, and everything else uses it: links, file names, searches and conversation.

## The code

`UN-02-04-01-040-002` reads as product, component, type and number.

| Part | Example | Rule |
| --- | --- | --- |
| Product | `UN` | Two capital letters, one pair for each repository |
| Component | `02-04-01` | System, subsystem and component. System `00` means the same in every repository. Systems from `01` belong to the product |
| Type | `040` | The same in every repository. The first digit is the group |
| Number | `002` | Counts up within one component and type |

[CODES.md](../CODES.md) lists every component and type with one sentence on what belongs there. It is generated from `.undercar.toml` and the program, so nobody edits it.

## Rules that stop a merge

- An `id` or a code belongs to one note only.
- The code follows the pattern, and its component and type are in the list.
- The file name starts with the code, and the file is in the folder of its system.
- The status is `proposed`, `current`, `historical` or `superseded`.
- A `related` code and a relative link lead to something that exists.

## Where notes live

Every note is in `undercar/`, in one folder for each system. Data files stay beside their note.

| Folder | Holds |
| --- | --- |
| `undercar/00-common` | Notes on topics that every repository has |
| `undercar/02-retrieval` | Notes of system `02`. `[systems]` in `.undercar.toml` gives the name |
| `undercar/CODES.md` | The list of topics |

There is no deeper level, because many topics have only one or two notes and file names already sort by topic. `docs/` keeps ordinary documents. The settings stay in `.undercar.toml` at the root, so another repository can choose a different folder with `notes = "..."`.

## Everything else is loose

- Use `00` at any level, or a group such as `300`, when the exact place is unclear. Moving a note later takes one command.
- A note has one component. Add others in the header, such as `also: [04-01-01]`.
- Add a component when a topic needs one. Give it a name and one sentence in `.undercar.toml` with `status = "proposed"`, in the same pull request.

## Rules that keep names stable

- A number is never used twice, even after a note is deleted. `undercar new` finds the next one from the Git history and other worktrees.
- If two branches take the same number, the note with the older `id` keeps it. Move the other one.
- `undercar move` gives a note a new code, moves its files to the right folder, updates every mention and link and keeps the old code under `was`. Links to old commits and recorded data stay as they are.
- A component code is never given a new meaning. Mark it `status = "retired"` instead.

## Changing this standard

Propose the change in a pull request. A person approves it. A change to system `00`, to the types or to a rule raises the version, because it affects every repository.

The layout borrows from aviation: ATA numbers for systems and S1000D codes for types. It follows neither exactly, and it is not an official ATA list.
