---
id: 01a2a6c6-8b21-75a1-98cb-3e808e7ef570
code: UN-00-03-00-410-002
title: "Why do tests in tests/others.rs fail when all tests run at once?"
status: current
by: "agent"
files: ["tests/others.rs"]
verified: 2026-12-30 at 2b75344
---

# Why do tests in tests/others.rs fail when all tests run at once?

The hook adds "This computer is overloaded" to its text once the load is at least twice the number of cores. Four of these tests compare that whole text, so the added line breaks them. **Your change is not the cause if the failure shows that sentence.** A related sign is `git diff` with "unknown revision", because the test took the sentence for a part of a command.

**When it happens:** only if the test program runs without `UNDERCAR_LOAD`. [.cargo/config.toml](../../.cargo/config.toml) sets it to `0/1`, but Cargo reads that file only when it is started in this folder. So a plain `cargo test --locked` is safe, however busy the computer is. Test programs started directly from `target/debug/deps`, for example 4 at a time, are not.

**If `World::hook` in `tests/others.rs` sets `UNDERCAR_LOAD` itself,** this cause is gone, and a failure has another one. A race with the fetch in the background was looked for on 30 December 2026 and not found: 12 runs in a row passed at a load of up to 20 on 4 cores.

**To try it with any test file:** `UNDERCAR_LOAD=28/10 cargo test --locked --test NAME` pretends that the computer is overloaded. On 30 December 2026 only `tests/others.rs` failed that way. A test that compares the whole text of the hook has to set `UNDERCAR_LOAD` for the program that it starts, as [tests/hook.rs](../../tests/hook.rs) does.
