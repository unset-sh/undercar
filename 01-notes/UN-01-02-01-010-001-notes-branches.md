---
id: 01a2a43c-8ace-7297-a47c-d3a3ca1e4efc
code: UN-01-02-01-010-001
title: "How can notes live on a branch of their own?"
status: current
by: agent
based_on: [UN-00-04-00-220-001, UN-04-01-01-010-002]
tags: [network]
---

# How can notes live on a branch of their own?

`undercar branch` moves the notes folder out of the code onto two branches, `undercar/notes` and `undercar/rules`. Agents still see one folder. Notes that only inform are shared at once. A changed rule counts only after a person merges its pull request. Alex asked for both on 23 December 2026, for a clean history of the code and a version history of the notes. The rest is an agent's choice. It is off until someone runs `undercar branch`. This repository moved on 23 December 2026.

## Where a note lives

| Branch | Holds | How it changes |
| --- | --- | --- |
| `undercar/notes` | all other types, with guidance from corrections (530) | `undercar save` pushes to it |
| `undercar/rules` | types 040, 210, 220, 230, 510 and 520, and `templates/` | only by pull request |
| `undercar/change/CODE-…` | one proposed rule | `undercar save` creates it, for a pull request into `undercar/rules` |

- **Two branches, because a server protects whole branches.** On a shared branch, any agent that may save a note could also change a rule.
- **Approval is a place, not a field.** A rule counts as approved only if its text is on `undercar/rules`. An agent can write any header, but not that. A rule that someone pushes to `undercar/notes` is ignored.
- **A template needs a yes too,** because it shapes every note that comes after it.
- **Undercar decides by type, not the agent.** `approve = ["220", "230"]` in `.undercar.toml` changes the list. That file is code, so a pull request shows it.
- **`undercar/` is a linked working tree of Git,** ignored on the branches of the code. A line in `.ignore` keeps it visible for ripgrep. `CODES.md` is generated and never saved.
- **Undercar follows references of its own,** `refs/undercar/notes` and `refs/undercar/rules`, which only move forward. If someone overwrites the history on the server, `sync` says so and keeps the old one.

## Without GitHub

Everything works on one machine, with another server or with none.

- **A person approves with `undercar approve`.** It shows each changed rule and asks. It needs a terminal and refuses to run for an agent. With GitHub it names the pull requests instead.
- **Without a server,** all worktrees of the repository share the notes, and a saved note counts as shared.
- **If the server does not answer,** `save` keeps the notes on this machine. The next `undercar sync` or session shares them by itself. It leaves them to `undercar save` if there are unsaved edits, two versions of the same lines or two notes with one number. Changed rules are never sent this way. `sync` says why something stayed here.

An agent with a shell can still get around `undercar approve` with Git commands of its own. It keeps a mistake out, not an attack.

## Sending less

- **`undercar sync notes --fetch` sends nothing once.** `notes = "fetch"` or `"off"` under `[sync]` in `.undercar.toml` holds for everyone, and `git config undercar.sync.notes fetch` for one machine. A machine can only do less than the file says, never more.
- **`save` then keeps notes on this machine,** under a name of their own in Git, so they survive when the folder is deleted. It still joins them with the notes of others. Changed rules stay as edits.
- **The file of the checked-out branch counts,** so an old branch can allow more. The Git setting holds on every branch.
- **With `"off"`, nothing fetches by itself.** A clone without notes says so. A clone with old notes shows them without a warning.

## What an agent notices

- **The first task or tool call of a session fetches the notes,** for at most 10 seconds. If they cannot be fetched, it says how old they are. If there are none, it warns that the rules are unknown, and `check` fails.
- **A proposed rule is marked** `not approved yet` for its author. Everyone else sees the approved text.
- **A note newer than the code is marked** when an agent works on old code. `undercar read CODE --history` lists the versions, and `undercar read CODE@COMMIT` shows one.
- **A note may be about code that is not merged.** `check` lists it under `NOT IN THIS CODE` and does not fail.
- **Two agents on one note:** changes to different lines are joined. For the same lines, the second one gets both texts and writes one. If both took the same number, the note that came second gets the next one.
- **A file can get another name or folder.** `save` knows the note by the `id` in its header. If someone else edited it under the old name, that edit goes along. A rule gets its new name only with a person's yes.
- **An edited rule is joined with what was approved since,** before it is proposed. Otherwise an old folder would undo another person's yes.
- **`save` refuses** a text that looks like a secret, also in an earlier commit that would be sent along, a link that leads nowhere, a deleted note, and a rule that changed into a free type.
- **A push that goes around this is stopped.** `sync` puts a Git hook in the clone, which refuses a push that changes or deletes `undercar/notes`, `undercar/rules` or `undercar/logs`, and says what to run instead. It also works for agents that Undercar cannot reach otherwise, and `undercar remove` takes it away. Alex wants agents to follow the system, not high security: `git push --no-verify` and GitHub's own interface get through, and there the protection on the server helps. Pushes to other servers, such as a backup, are not its business. A clone that already has a hook before a push, or keeps its hooks elsewhere, stays as it is. A tool that wants this place later, such as Git LFS, asks to delete the hook first, and `sync` then leaves the new one alone.
- **Before a command with `git`, `rm` or `mv`,** the hook keeps edits that are not saved, because Git deletes an ignored folder without a question. `undercar status` names them.

## What was tried

On a copy of this repository with a local stand-in for GitHub, all 57 cases held: fresh and shallow clones, agents that save at the same moment, worktrees, old code, rewritten history and proposed rules. Agents saw the same notes for every file as before the move.

## What it does not solve

- **A note does not become true by itself.** On 26 past changes of code, a mark on every note that links a changed file would have been right for 16% of the marks, and would have missed two thirds of the notes that were edited. A mark only for changed cited lines would have come once. So `check --since` gives a hint and does not fail.
- **Code and its rule are two pull requests.** Nothing makes a person merge the code first.
- **Links between notes and code do not work on GitHub's website.** They work in the folder.
- **Protection is a setting of the server.** Without a ruleset for `undercar/rules`, anyone who may push can change a rule. An agent that acts with the account of a person can also merge for that person. This was not tried on GitHub.
- **Without `undercar` installed there is no warning.** AGENTS.md then has a Git command that fetches the notes.
- **Old change branches stay** until someone deletes them, because cloud agents may not delete a branch.
- **Without Undercar's hook, unsaved notes can be lost.** `git worktree remove` deletes an ignored folder without a warning. Checking out code from before the move can overwrite it.
- **No branch may be called `undercar`,** because Git can't keep it beside `undercar/notes`.
- **It costs time.** In one cloud container, the first tool call of a session took 1.0 second instead of 0.1, with a server on the same machine. A command with `git`, `rm` or `mv` took 0.3 seconds longer.
- **CI has to run `undercar sync` before `undercar check`.**

## Moving a repository

1. Merge the open pull requests that change notes. Later they conflict. Give a design that is built the type concept, or each correction of it needs a yes. Its older versions stay readable.
2. Run `undercar branch` in a clean checkout. It keeps the history of the folder, changes only this machine and prints the two commands to push.
3. Protect both branches against overwriting and deleting, and `undercar/rules` also against pushes without a pull request.
4. Open a pull request for the code side, which removes the folder. Add `undercar sync` to CI.

[branch.rs](../../src/branch.rs) holds nearly all of it, [snapshot.rs](../../src/snapshot.rs) reads the notes into an answer, and `tests/branch.rs` tries the cases above.
