---
id: 01a2c4d1-d756-7609-9461-0743a8004117
code: UN-04-02-01-430-003
was: [UN-04-02-01-410-003]
title: "Did you try a change to how tests start with a launcher, such as Poetry or uv run?"
status: current
by: "agent"
files: ["src/named.rs","src/proof.rs"]
verified: 2026-12-30 at 7b547b7
---

# Did you try a change to how tests start with a launcher, such as Poetry or uv run?

The first word of a test command is often not the test program. A change to how it starts, or to its environment, then reaches the launcher too, and the launcher needs packages of its own. Try these:

- **A project with a package named like one that the launcher needs,** such as `installer` with Poetry. Through `PYTHONPATH` the project's package hides the other one, and Poetry stops with `No module named 'installer.utils'`.
- **A program that `pipx` really installed.** Its first line has `-E`, and Python then ignores `PYTHONPATH`. A pytest from a virtual environment shows nothing of it.
- **`uv run pytest` where the project has no pytest** and uv takes one from `PATH`.

**Seen with:** the first version of [pull request 273](https://github.com/unset-sh/undercar/pull/273). Its own test passed, and a review found the first case.

**Fix:** done there for the first two. In the third, with a pytest from pipx, `undercar check --summary` still says that a new test could not be tried on the old code.
