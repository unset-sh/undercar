---
id: 01a2a6c6-8b21-75a1-98cb-3e808e7ef570
code: UN-00-03-00-410-002
title: "Why do tests in tests/others.rs fail when all tests run at once?"
status: current
by: "agent"
files: ["tests/others.rs"]
verified: 2026-12-24 at 09d485e
---

# Why do tests in tests/others.rs fail when all tests run at once?

The hook adds "This computer is overloaded" to its text once the load is at least twice the number of cores. These tests compare that whole text, so the added line breaks them. The full suite creates enough load by itself, above all when several test programs run side by side. **Your change is not the cause if the failure shows that sentence.** Run `cargo test --locked --test others` alone, which passes in about 3 seconds.

**Seen with:** two full runs with 4 and 2 test programs at a time, on 4 cores. Three and four of these tests failed. The load was 9 and 13. A related sign is `git diff` with "unknown revision", because the test took the sentence for a part of a command.

**Fix:** set `UNDERCAR_LOAD` to `0/1` for the program that these tests start, as [tests/hook.rs](../../tests/hook.rs) does.
