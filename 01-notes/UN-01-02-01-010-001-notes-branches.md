---
id: 01a2a43c-8ace-7297-a47c-d3a3ca1e4efc
code: UN-01-02-01-010-001
title: "How can notes live on a branch of their own?"
status: current
by: agent
files: [src/branch.rs, src/branch/reasons.rs, src/branch/later.rs, src/sync.rs]
checked_by: [tests/branch.rs, tests/wait.rs]
based_on: [UN-00-04-00-220-001, UN-04-01-01-010-002]
tags: [network]
---

# How can notes live on a branch of their own?

`undercar branch` moves the notes folder out of the code onto two branches, `undercar/notes` and `undercar/rules`. Agents still see one folder. Notes that only inform are shared at once. A changed rule counts only after a person merges its pull request. The owner asked for both on 23 December 2026, for a clean history of the code and a version history of the notes. The rest is an agent's choice. It is off until someone runs `undercar branch`. This repository moved on 23 December 2026.

## Where a note lives

| Branch | Holds | How it changes |
| --- | --- | --- |
| `undercar/notes` | all other types, with guidance from corrections (530), and [marks](UN-01-02-01-010-002-marks-on-notes.md) in `marks/` | `undercar save` and `undercar mark` push to it |
| `undercar/rules` | types 040, 210, 220, 230, 510 and 520, and `templates/` | only by pull request |
| `undercar/change/CODE-…` | the rules that changed for one reason | `undercar save` creates it, for a pull request into `undercar/rules` |

- **Two branches, because a server protects whole branches.** On a shared branch, any agent that may save a note could also change a rule.
- **Approval is a place, not a field.** A rule counts as approved only if its text is on `undercar/rules`. An agent can write any header, but not that. A rule that someone pushes to `undercar/notes` is ignored.
- **A template needs a yes too,** because it shapes every note that comes after it.
- **No branch can be called just `undercar`.** Git keeps `undercar/notes` as a path, so a branch `undercar` and these branches exclude each other. The error is "cannot lock ref".
- **Undercar decides by type, not the agent.** `approve = ["220", "230"]` in `.undercar.toml` changes the list. That file is code, so a pull request shows it.
- **`undercar/` is a linked working tree of Git,** ignored on the branches of the code. A line in `.ignore` keeps it visible for ripgrep. `CODES.md` is generated and never saved.
- **Undercar follows references of its own,** `refs/undercar/notes` and `refs/undercar/rules`, which only move forward. If someone overwrites the history on the server, `sync` says so and keeps the old one.

## Why a note changed

A reason belongs to a group of notes. If one decision changed five notes, one sentence is true for all five. The owner agreed to this form on 23 December 2026.

- **`undercar save "WHY"`** saves everything for one reason. `undercar save CODE CODE "WHY" CODE "WHY" "WHY for the rest"` gives each group its own. Without a reason for the rest, the rest stays unsaved.
- **Each reason makes one commit,** also if others saved in the meantime, and one pull request for changed rules. So a person can agree to one and refuse another. A later edit of a rule that still waits joins its open pull request.
- **`undercar save` alone** shows what changed. A person at a terminal answers once, or for some with `1 3: reason`. An agent gets the list and the command to run, and nothing is saved.
- **Some changes need no reason:** a new note, one that was archived with a reason or restored, a new file name, and citations and links that follow what they point to. Small edits are not on this list. Undercar runs no model, and "must" is as close to "must not" as a word is to its typo.
- **What somebody edited before an agent's session began stays unsaved** unless the agent names it, because it can be a draft, and a saved note is public. Edits that a person makes later in the same folder are not recognised.
- **A commit with Git or an editor in the notes folder counts too.** Its message is the reason, and the next `undercar sync`, `undercar save` or session shares it. Rules are taken out of such a commit and go to a pull request.

**One command shares without a save:** [`undercar task start`](../04-interfaces/UN-04-01-01-010-009-open-tasks.md) sends at once who has a task, and nothing else.

## A note about code that is not merged yet

A saved note is public at once, but its code can wait for days. Of four agents that were watched on 30 December 2026, two shared their note too early and two left it only on their machine. `undercar save --wait "WHY"` does neither ([later.rs](../../src/branch/later.rs)).

- **The new text becomes a file of its own,** `waiting/BRANCH/next-NOTE.md.txt`, on the branch with the notes. The note itself stays as it was. So the text is saved, sent and joined like any other file, and nobody is shown it. An agent on that branch is told where it is.
- **To change it, edit that file** and run `undercar save "WHY"`. The save writes the present commit of the branch into it, because the new text can be about newer code.
- **It takes its place by itself** in the first `undercar sync` or session of anyone after the main branch has that commit, in one step with the end of the file. What others changed in the note meanwhile is joined. If both changed the same lines, the text goes on waiting, and `undercar save --merged=BRANCH` puts both versions into its file.
- **After a squash, rebase or amend nobody can tell from Git,** so somebody has to say it with the same command. `undercar status` lists what waits, and `undercar save --drop=BRANCH` takes a text out.
- **Only a text can wait.** A new name, a new type and an archived note are shared at once. A rule waits for its yes anyway.
- **A new note that waits is not found by a search,** also not on its own branch. The hook names it at the files that it is about.

**Tried and dropped:** a branch of its own for the notes of each code branch, with the new text left in the folder. In a review, texts vanished, an old text came back as the present one, and one file stopped all fetching, because each machine had to know which version it had. As plain files in the shared branch, they need no such knowledge.

## Without GitHub

Everything works on one machine, with another server or with none.

- **A person approves with `undercar approve`.** It shows each changed rule and asks. It needs a terminal and refuses to run for an agent. With GitHub it names the pull requests instead.
- **Without a server,** all worktrees of the repository share the notes, and a saved note counts as shared.
- **If the server does not answer,** `save` keeps the notes on this machine. The next `undercar sync` or session shares them by itself. It leaves them to `undercar save` if the same notes have unsaved edits, or if there are two versions of the same lines or two notes with one number. A changed rule that the server did not get stays an edit. `sync` says why something stayed here.

An agent with a shell can still get around `undercar approve` with Git commands of its own. It keeps a mistake out, not an attack.

## Sending less

- **`undercar sync notes --fetch` sends nothing once.** `notes = "fetch"` or `"off"` under `[sync]` in `.undercar.toml` holds for everyone, and `git config undercar.sync.notes fetch` for one machine. A machine can only do less than the file says, never more. A misspelled name under `undercar.` in the Git settings stops sending and fetching, because it may have been meant to switch something off.
- **`save` then keeps notes on this machine,** under a name of their own in Git, so they survive when the folder is deleted. It still joins them with the notes of others. Changed rules stay as edits.
- **The file of the checked-out branch counts,** so an old branch can allow more. The Git setting holds on every branch.
- **With `"off"`, nothing fetches by itself.** A clone without notes says so. A clone with old notes shows them without a warning.

## What an agent notices

- **The first task or tool call of a session fetches the notes,** for at most 10 seconds. A person's message after a pause of 10 minutes does the same. If they cannot be fetched, it says how old they are. If there are none, it warns that the rules are unknown, and `check` fails.
- **A new note without files gets a hint** from `undercar save`, with the files that its text names, because no agent sees such a note by itself.
- **A proposed rule is marked** `not approved yet` for its author. Everyone else sees the approved text.
- **A note newer than the code is marked** when an agent works on old code. `undercar read CODE --history` lists the versions with their reasons, for a merged rule the title of its pull request, and `undercar read CODE@COMMIT` shows one.
- **A note may be about code that is not merged.** `check` lists it under `NOT IN THIS CODE` and does not fail.
- **Two agents on one note:** changes to different lines are joined. For the same lines, the second one gets both texts and writes one. If both took the same number, the note that came second gets the next one.
- **A file can get another name or folder.** `save` knows the note by the `id` in its header. If someone else edited it under the old name, that edit goes along. A rule gets its new name only with a person's yes.
- **An edited rule is joined with what was approved since,** before it is proposed. Otherwise an old folder would undo another person's yes.
- **`save` refuses** a text that looks like a secret, also in an earlier commit that would be sent along, a link that leads nowhere, a deleted note, and a rule that changed into a free type.
- **A push that goes around this is stopped.** `sync` puts a Git hook in the clone, which refuses a push that changes or deletes `undercar/notes`, `undercar/rules` or `undercar/logs`, and says what to run instead. It also works for agents that Undercar cannot reach otherwise, and `undercar remove` takes it away. The owner wants agents to follow the system, not high security: `git push --no-verify` and GitHub's own interface get through, and there the protection on the server helps. Pushes to other servers, such as a backup, are not its business. A clone that already has a hook before a push, or keeps its hooks elsewhere, stays as it is. A tool that wants this place later, such as Git LFS, asks to delete the hook first, and `sync` then leaves the new one alone.
- **Before a command with `git`, `rm` or `mv`,** the hook keeps edits that are not saved, because Git deletes an ignored folder without a question. `undercar status` names them.

## What was tried

On a copy of this repository with a local stand-in for GitHub, all 57 cases held: fresh and shallow clones, agents that save at the same moment, worktrees, old code, rewritten history and proposed rules. Agents saw the same notes for every file as before the move.

## What it does not solve

- **A note does not become true by itself.** On 26 past changes of code, a mark on every note that links a changed file would have been right for 16% of the marks, and would have missed two thirds of the notes that were edited. A mark only for changed cited lines would have come once. So `check --since` gives a hint and does not fail.
- **Code and its rule are two pull requests.** Nothing makes a person merge the code first.
- **Links between notes and code do not work on GitHub's website.** They work in the folder.
- **Protection is a setting of the server.** Without a ruleset for `undercar/rules`, anyone who may push can change a rule. An agent that acts with the account of a person can also merge for that person. This was not tried on GitHub.
- **Without `undercar` installed there is no warning.** AGENTS.md then has a Git command that fetches the notes.
- **A reason cannot be corrected** once it is shared, because the history only moves forward.
- **Old change branches stay** until someone deletes them, because cloud agents may not delete a branch.
- **Without Undercar's hook, unsaved notes can be lost.** `git worktree remove` deletes an ignored folder without a warning. Checking out code from before the move can overwrite it.
- **No branch may be called `undercar`,** because Git can't keep it beside `undercar/notes`.
- **It costs time.** In one cloud container, the first tool call of a session took 1.0 second instead of 0.1, with a server on the same machine. A command with `git`, `rm` or `mv` took 0.3 seconds longer.
  - [Why the first call can be slow](UN-01-02-01-410-002-slow-first-call.md) and how to find the cause is a note of its own.
- **CI has to run `undercar sync` before `undercar check`.**

## Moving a repository

1. Merge the open pull requests that change notes. Later they conflict. Give a design that is built the type concept, or each correction of it needs a yes. Its older versions stay readable.
2. Run `undercar branch` in a clean checkout. It keeps the history of the folder, changes only this machine and prints the two commands to push.
3. Protect both branches against overwriting and deleting, and `undercar/rules` also against pushes without a pull request.
4. Open a pull request for the code side, which removes the folder. Add `undercar sync` to CI.

[branch.rs](../../src/branch.rs) holds nearly all of it, with the reasons in `src/branch/reasons.rs`, [snapshot.rs](../../src/snapshot.rs) reads the notes into an answer, and `tests/branch.rs` tries the cases above.
