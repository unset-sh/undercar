---
id: 01a2c89e-75c4-7512-90f5-32ca35f5b64f
code: UN-04-01-01-520-021
title: "Why do notes name functions, and come when the function changes?"
status: current
by: [owner, agent]
files: ["src/edited.rs", "src/hook.rs#before"]
checked_by: ["tests/hook.rs"]
---

# Why do notes name functions, and come when the function changes?

**A note names the function that it is about, as `PATH#function`, and comes first when an agent is about to change that function.** One large note about the hook had 5,811 words, and each of nine code files led to all of it. Split into small notes, the same files lead to 200 to 519 words. But then more than nine rules and decisions name `src/hook.rs`, and a file shows only three. Without the function, those would be the same three at every change.

When a file is only opened, rules come first, and among rules and among the rest those about the whole file, because nobody knows yet which function will change.

**It costs little:** 0.19 seconds at the first change of a function, and only for a file of which a note names a function.

**It misses a change through a shell script,** because the hook cannot see what the script will change. The owner agreed on 30 December 2026. No agent has used it in real work yet.
