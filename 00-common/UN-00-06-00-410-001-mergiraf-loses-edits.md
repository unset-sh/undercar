---
id: 01a2a72c-2c49-72c9-be08-47e8be5435b8
code: UN-00-06-00-410-001
title: "Mergiraf can lose an edit without a word"
status: current
by: "agent"
files: ["src/tools.rs"]
verified: 2026-12-24 at da85acf
tags: [merge conflicts]
---

# Mergiraf can lose an edit without a word

Mergiraf merges by the structure of the code and settles conflicts that Git leaves open. It was considered as a third entry of `undercar tools` and **not added**, because it sometimes settles a conflict wrongly and reports success.

**Seen with:** Mergiraf 0.20.0 on Linux, `mergiraf merge BASE OURS THEIRS`, exit status 0 and "Solved 1 conflict", where Git leaves a conflict:

- **Rust:** one side moves the call `grant_admin();` up a line, the other deletes it. The call stays.
- **YAML:** in a `run: |` block one side adds an option to the first command, the other adds a second command. The second command is gone.

A review saw more with `mergiraf solve` that was not repeated: in random edits, 23 of 66 YAML results without a conflict had lost a word of one side. Plain `git diff` showed nothing during the merge, only `git diff --ours FILE` and `git diff --theirs FILE` did. It merged the whole file again and removed a conflict already settled by hand.

**Fix:** settle conflicts by hand.

**Dropped because:** a wrong merge that nobody notices is worse than a conflict. The gain was real: in 38 merges of this repository that conflicted, it settled 32 of 71 places in code and settings, and no silent mistake was found in the code. In notes in Markdown it dropped one side's edits. It is worth another try if it leaves such cases open, or if a check afterwards compares the result with both sides.
