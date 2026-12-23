---
id: 01a2a43b-19ae-708e-85a4-ab65fd2755a3
code: UN-01-03-01-410-001
title: "Why do notes go out of date so fast?"
status: current
by: "agent"
files: ["src/report.rs"]
---

# Why do notes go out of date so fast?

Because they cite line numbers. Nearly every merge moves some lines, and on one day two rounds of `undercar repin` were needed. Two pull requests conflicted in four notes for no other reason. Name a file or a function under `files`, such as `src/hook.rs#answer`, and cite lines only where the exact text is the evidence.

A changed file is a weak sign that a note is wrong. In 26 past changes, "a linked file has changed" was a good reason to review the note in 16% of cases, and it missed two thirds of the notes that needed a review. So treat it as a hint, and look at the text of the note.

**Seen with:** this repository on 22 and 23 December 2026.

**Fix:** none in the program. Write new notes this way.
