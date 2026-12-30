---
id: 01a29fac-8b94-7723-9923-300b394c27cc
code: UN-00-01-00-230-001
title: "How are notes and code named?"
status: current
by: agent
files: [.undercar.toml, src/codes.rs, src/header.rs, src/fields.rs, src/checkout.rs]
checked_by:
  - "tests/repository.rs#this_repository_follows_the_naming_standard"
  - tests/problems.rs
  - tests/naming.rs
based_on: [UN-00-00-00-010-001]
---

# How are notes and code named?

Version 4. Every note has two names. The `id` is a UUIDv7 that never changes. The `code` is readable, and everything else uses it: links, file names, searches and conversation.

## The code

`UN-02-04-01-040-002` reads as product, component, type and number.

| Part | Example | Rule |
| --- | --- | --- |
| Product | `UN` | Two capital letters, one pair for each repository |
| Component | `02-04-01` | System, subsystem and component. System `00` means the same in every repository. Systems from `01` belong to the product |
| Type | `040` | The same in every repository. The first digit is the group |
| Number | `002` | Counts up within one component and type |

After the code, a file name has up to four words that say what the note is about, such as `hook-stays-quiet`. `undercar new --name` takes them. They are for people and can change at any time: rename the file and run `undercar save`. Undercar follows a link to a note by its code, so an old file name in a link still works.

[CODES.md](../CODES.md) lists every component and type with one sentence on what belongs there. It is generated from `.undercar.toml` and the program, so nobody edits it.

## Rules that stop a merge

- An `id` or a code belongs to one note only.
- The code follows the pattern, and its component and type are in the list.
- The file name starts with the code, and the file is in the folder of its system, or in `archive/` if the note is archived.
- The header has what the next section asks for, and no other field.
- Every code, file and relative link that a note names leads to something that exists.

## One question for each note

- **A note answers one question,** with today's answer and the reason. If it answers a second one, that gets a note of its own. `undercar check` names notes over 600 words, and stops nothing, because a few long ones answer one question.
- **How something works is a concept (010), why it is so is a decision (520).** An agent sees only the title of a concept, so a choice that someone could undo without knowing belongs in a decision.
- **A problem of today is a finding (410), what to try before a change is done is a list of situations (430).** The finding goes away with its repair, and the list stays and grows.
- **A large subject keeps a short overview** that names its parts.

[UN-00-01-00-520-002](UN-00-01-00-520-002-one-question-per-note.md) and [UN-00-01-00-520-001](UN-00-01-00-520-001-situations-have-own-type.md) give the reasons.

## The header

`undercar new` fills in the template of the type, and the templates in [`undercar/templates/`](../templates) say what each field asks for.

| Field | Holds | Needed in |
| --- | --- | --- |
| `id`, `code` | The two names | all, written by `undercar new` |
| `title` | One question or claim, and the same words as the heading | all |
| `status` | `current` if it holds. `proposed` for a design or task without a yes yet, and in a few older decisions. `undercar archive` and `undercar task done` write `archived` | all |
| `by` | Who wrote it, or who decided. A person's name, `agent`, or both | all |
| `files` | Where the note applies: paths, folders, patterns such as `src/*.rs`, or `PATH#function`. A note about one function names it, and then comes when that function changes. The hook shows a rule, decision or open question there, or if a person names it, and a task also with its branch | 030, 220, 230, 410, 430, 520, 530 |
| `scope` | `OWNER/NAME@BRANCH`: the branch that a task is worked on, written by `undercar task start` or `undercar new COMPONENT task TITLE --branch` | only in 120, and never needed |
| `checked_by` | The tests that fail when someone breaks it, as `PATH` or `PATH#test` | |
| `based_on` | Earlier notes that it rests on, and for a task also each task or question that has to end first. Only the later note names the earlier one | |
| `issue` | The issue or pull request of the work | |
| `sources` | Outside evidence as `{id: S1, url: ..., read: DATE, version: ...}`, cited in the text as `[S1]` | 330, unless it was measured here |
| `verified` | `DATE at COMMIT`, when someone last compared the note with the code | 330, if it was measured here |
| `tags` | Subjects from `[tags]` in `.undercar.toml` that cut across the components | |

Links in the text are normal Markdown links, or just the code of a note. Nobody writes backlinks, calls or imports down, because `undercar links` works them out. An unknown tag and a question that is left from the template are only reported, and stop nothing.

## Where notes live

Every note is in `undercar/`, in one folder for each system. Archived notes of all systems share one more. Data files stay beside their note.

| Folder | Holds |
| --- | --- |
| `undercar/00-common` | Notes on topics that every repository has |
| `undercar/02-retrieval` | Notes of system `02`. `[systems]` in `.undercar.toml` gives the name |
| `undercar/archive` | Notes that no longer matter. `undercar archive`, `undercar task done` and `undercar restore` move them |
| `undercar/templates` | One template for each type, to change as a repository likes |
| `undercar/CODES.md` | The list of topics, types and tags |

There is no deeper level, because many topics have only one or two notes and file names already sort by topic. `docs/` keeps ordinary documents. The settings stay in `.undercar.toml` at the root, so another repository can choose a different folder with `notes = "..."`.

## Everything else is loose

- Use `00` at any level, or a group such as `300`, when the exact place is unclear. Moving a note later takes one command.
- A note has one component. `files` and links lead to it from anywhere else.
- Add a component when a topic needs one. Give it a name and one sentence in `.undercar.toml` with `status = "proposed"`, in the same pull request.

## Rules that keep names stable

- A number is never used twice, even after a note is deleted. `undercar new` finds the next one from the Git history and other worktrees.
- If two branches take the same number, the note with the older `id` keeps it. Move the other one.
- `undercar move` gives a note a new code, moves its files to the right folder, updates every mention and link and keeps the old code under `was`. Links to old commits and recorded data stay as they are.
- A component code is never given a new meaning. Mark it `status = "retired"` instead.
- When an answer changes, edit the note. Git keeps the earlier one. A note that another takes over as a whole is archived, with `undercar archive CODE --replaced-by NEW`, and so is a task that is done or given up.

## Changing this standard

Propose the change in a pull request. A person approves it. A change to system `00`, to the types or to a rule raises the version, because it affects every repository.

The layout borrows from aviation: ATA numbers for systems and S1000D codes for types. It follows neither exactly, and it is not an official ATA list.
