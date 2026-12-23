---
id: 01a29f17-2198-75bc-a0b0-0626dc9db31b
ata: UN-03-02-01-040-001
title: How should ingestion connect notes and files?
scope: unset-sh/undercar
tags: [navigation, ingestion]
status: current
related: [UN-03-02-01-040-002, UN-02-04-01-040-002]
---

# How should ingestion connect notes and files?

Write a link once, in the file that makes the claim. `undercar links` reads every file, finds each link and answers from both ends. No file lists what points to it, and nothing edits a neighbor.

- **What counts as a link:** `related` and `code_refs` in a note's header, pinned web addresses in `sources`, Markdown links, note codes in running text, and places such as `src/main.rs:40-64` in a CSV cell.
- **What doesn't:** codes inside fenced examples, links inside a web address, and two files that merely have similar names. Two notes that a third one links to are not linked to each other.
- **Where it leads:** each link keeps its own line and where it was written (header, text or cell). Repeats of one link on one line count once. Repeats on other lines share a row in the answer.
- **How far to trust it:** a link pinned to a commit gets [a label](UN-03-02-01-040-002-local-link-index.md) that says whether the cited text is still there.

Every file of the repository may be read, so there is no list of approved paths here. [The older permission design](../02-retrieval/UN-02-04-01-040-002-permitted-dependencies.md) still governs search. Shared passages and "superseded by" links are not built.
