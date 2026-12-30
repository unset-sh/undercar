---
id: 01a2c89e-4b62-72da-9b53-40658ca6ab88
code: UN-04-01-01-010-019
title: "How does an agent hear what others changed?"
status: current
by: agent
files: ["src/others.rs"]
based_on: [UN-04-01-01-010-002]
---

# How does an agent hear what others changed?

An agent hears that a file also changed elsewhere before it writes its own version, and not at the merge. [others.rs](../../src/others.rs) asks Git, so this works without GitHub.

- **When a file is opened,** once per session: "src/hook.rs also changed on the branch claude/start-brief, 16 minutes ago", with the subject of that commit and a command that shows the change. The command is left out if a name in it holds characters that a shell would act on. If the main branch has a newer version, the line says so first.
- **When the agent finishes,** Git merges its last commit with the main branch in memory. If files conflict, the agent is held back once for each of them. This happens only if the session made a commit. Uncommitted changes are not compared.
- **A quiet branch,** without a commit for more than 12 hours, is named once per session and not at every file. One line says that it may be dropped, and how to see all of its files, without a command for the single file. It comes up again after any new commit, and after the client shortened its history. Branches where work goes on come first.
- **Silent** for branches without a commit in the last 2 days, for changes that the agent's own work or the main branch already has, also after a squash, and for what its own branch once pushed.
- **The branches are fetched in the background,** at the start of a session and then at most every 10 minutes. Only after a pause does the agent [wait for them](../04-interfaces/UN-04-01-01-010-013-changed-since.md). They go to `refs/undercar/heads/*`, because moving `origin/*` unseen would change what a rebase or `git push --force-with-lease` does.
- **`file_open = false` and `finish = false`** under `[hooks]` turn off the two moments, and both together the fetch.

It knows only what somebody pushed, as of the last fetch. A change that arrives after the file was opened is noticed only at the end, and only if it is on the main branch. In a shallow clone all of this is silent, because Git would fetch each branch there with its whole history. The check at the end is silent with a Git before 2.38. Asking Git adds about a quarter of a second to the first opening of a file, measured here with Git 2.43.

Replayed on the branches of this repository from 22 and 23 December 2026, 111 of 855 changed files would have brought up a line, and in 57 of them the two versions conflicted. That replay did not leave out closed or forgotten branches. In the logs of 22 to 24 December, 205 of 307 names were branches that nobody continued, all quiet for more than 12 hours. Every branch that was merged later had rested for less. With the line only once per session, 79 of the 205 would remain, because each helper hears it for itself, and all 102 names of work that went on. Whether agents act on the lines is not known.
