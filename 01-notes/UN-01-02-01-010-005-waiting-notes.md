---
id: 01a2c89e-56f5-76b6-ba77-dfa7e99c9951
code: UN-01-02-01-010-005
title: "What happens to a note about code that is not merged yet?"
status: current
by: agent
files: ["src/branch/later.rs"]
based_on: [UN-01-02-01-010-001]
---

# What happens to a note about code that is not merged yet?

A saved note is public at once, but its code can wait for days. Of four agents that were watched on 30 December 2026, two shared their note too early and two left it only on their machine. `undercar save --wait "WHY"` does neither ([later.rs](../../src/branch/later.rs)).

- **The new text becomes a file of its own,** `waiting/BRANCH/next-NOTE.md.txt`, on the branch with the notes. The note itself stays as it was. So the text is saved, sent and joined like any other file, and nobody is shown it. An agent on that branch is told where it is.
- **To change it, edit that file** and run `undercar save "WHY"`. The save writes the present commit of the branch into it, because the new text can be about newer code.
- **It takes its place by itself** in the first `undercar sync` or session of anyone after the main branch has that commit, in one step with the end of the file. What others changed in the note meanwhile is joined. If both changed the same lines, the text goes on waiting, and `undercar save --merged=BRANCH` puts both versions into its file.
- **After a squash, rebase or amend nobody can tell from Git,** so somebody has to say it with the same command. `undercar status` lists what waits, and `undercar save --drop=BRANCH` takes a text out.
- **Only a text can wait.** A new name, a new type and an archived note are shared at once. A rule waits for its yes anyway.
- **A new note that waits is not found by a search,** also not on its own branch. The hook names it at the files that it is about.

[UN-01-02-01-520-002](../01-notes/UN-01-02-01-520-002-waiting-text-is-file.md) says why it is a plain file.
