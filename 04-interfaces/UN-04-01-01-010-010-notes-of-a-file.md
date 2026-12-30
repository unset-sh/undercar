---
id: 01a2c89e-41a8-73a9-a9f5-f0e0cbad4e16
code: UN-04-01-01-010-010
title: "Which notes does an agent see at a file, and in which order?"
status: current
by: agent
files: ["src/hook.rs#about", "src/hook.rs#line", "src/edited.rs"]
based_on: [UN-04-01-01-010-002]
---

# Which notes does an agent see at a file, and in which order?

Up to 3 rules, decisions and tasks that name the file under `files`, best first. Each comes with [how sure it is](../01-notes/UN-01-02-01-010-002-marks-on-notes.md#how-sure-a-note-is), its title and first sentences, any doubt that another agent left, and the options that a decision rejected (`**Instead of:**`). Then one line each for [the runbook and what explains the file](UN-04-01-01-010-011-runbook-line.md), the newest finding, and for code [the closest tests](UN-04-01-01-010-012-closest-tests.md).

- **The function that changes comes first.** A note that names it, as in `files: [src/pump.rs#drain]`, comes before all others, also in a file that the agent opened before. [edited.rs](../../src/edited.rs) finds the function in the text of an edit or patch. When a file is only opened, rules come first, and among rules and among the rest those about the whole file. [UN-04-01-01-520-021](../04-interfaces/UN-04-01-01-520-021-notes-of-one-function.md) says why.
- **Then the best ones:** rules, then what no agent called useless here, then what is about few files, then what nobody doubts and whose code did not change, then the newest or last checked.
- **Each note once per session,** however many of its files are opened. Calls that run at the same time wait for each other, so only one of them shows it. A test counts as a file of the rule that names it under `checked_by`. Opening the note itself counts too. A subagent sees it again, because it did not see what its parent saw. How to object is said once.
- **Only what the code cannot show:** tasks (120), rules (220 and 230), decisions (510 and 520) and guidance (530). Up to 2 open questions (540) have a line of their own. Of other types only the title appears. `undercar links` lists the rest.
- **If the cited code has changed,** only the title of a decision or task appears, with "cites code that has changed since". A rule appears whole, because the change may be what breaks it. The mark comes on every way to a note. If the file with those lines is gone, or the citation cannot be checked here, it says that instead. Only a link to exact lines at a commit can bring the mark. A link to a whole file at a commit is a version kept on purpose.
- **Then the newest change of the file that was taken back** within 12 months, if its message says so. For code without any note, one line says that nothing is known. "No revert" is said only if it is sure, so in a shallow clone, or if a change was taken back and returned, that part is missing.
- **A shell command counts too.** If it names a file that exists, such as `sed -n 1,20p src/lib.rs`, that file is being opened. Text after `<<` is data and is skipped. What a script changes stays unseen until the next call.
- **A path in a shell command can belong to another repository,** as after `cd` or `git -C`. It then brings no notes. Another worktree of this repository keeps them. A folder that only the shell can work out, such as `cd "$(command)"`, stays unknown, and then the notes of this repository appear. The guide for Git still comes for a commit elsewhere.
- **A task names a file or note only by its path, its name or its code.** A name that fits two files names none, and Undercar does not guess.
- **Silent without news.** Archived and superseded notes bring up nothing, and notes in connected repositories are only listed by `undercar links`.
