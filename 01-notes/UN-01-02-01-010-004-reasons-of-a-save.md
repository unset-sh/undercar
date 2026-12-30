---
id: 01a2c89e-55e1-737e-96ed-a26eb9fe577c
code: UN-01-02-01-010-004
title: "How does undercar save keep the reason for a change?"
status: current
by: agent
files: ["src/branch/reasons.rs"]
based_on: [UN-01-02-01-010-001]
---

# How does undercar save keep the reason for a change?

A reason belongs to a group of notes. If one decision changed five notes, one sentence is true for all five. The owner agreed to this form on 23 December 2026.

- **`undercar save "WHY"`** saves everything for one reason. `undercar save CODE CODE "WHY" CODE "WHY" "WHY for the rest"` gives each group its own. Without a reason for the rest, the rest stays unsaved.
- **Each reason makes one commit,** also if others saved in the meantime, and one pull request for changed rules. So a person can agree to one and refuse another. A later edit of a rule that still waits joins its open pull request.
- **`undercar save` alone** shows what changed. A person at a terminal answers once, or for some with `1 3: reason`. An agent gets the list and the command to run, and nothing is saved.
- **Some changes need no reason:** a new note, one that was archived with a reason or restored, a new file name, and citations and links that follow what they point to. Small edits are not on this list. Undercar runs no model, and "must" is as close to "must not" as a word is to its typo.
- **What somebody edited before an agent's session began stays unsaved** unless the agent names it, because it can be a draft, and a saved note is public. Edits that a person makes later in the same folder are not recognised.
- **A commit with Git or an editor in the notes folder counts too.** Its message is the reason, and the next `undercar sync`, `undercar save` or session shares it. Rules are taken out of such a commit and go to a pull request.

**One command shares without a save:** [`undercar task start`](../04-interfaces/UN-04-01-01-010-009-open-tasks.md) sends at once who has a task, and nothing else.
