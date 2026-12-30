---
id: 01a2c89e-79c3-7080-ac48-b432222246eb
code: UN-01-02-01-520-002
title: "Why does a note about unmerged code wait as a plain file?"
status: current
by: agent
files: ["src/branch/later.rs"]
checked_by: ["tests/wait.rs"]
---

# Why does a note about unmerged code wait as a plain file?

**A text that waits for its code is a file of its own on the shared branch, which nobody is shown.** So it is saved, sent and joined like any other file, and no machine has to know which version it has.

**Dropped:** a branch of its own for the notes of each code branch, with the new text left in the folder. In a review, texts vanished, an old text came back as the present one, and one file stopped all fetching, because each machine had to know which version it had.

[UN-01-02-01-010-005](../01-notes/UN-01-02-01-010-005-waiting-notes.md) says how it works.
