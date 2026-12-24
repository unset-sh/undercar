---
id: 01a2a43b-18a8-7694-a7af-c02349b4f3b6
code: UN-00-03-00-410-001
title: "Which limits of Undercar does no test guard?"
status: archived
archived: {from: current, reason: "Pull request 200 added a test for each of the two limits"}
by: "agent"
files: ["src/connect.rs","src/github.rs"]
verified: 2026-12-23 at 012b4a7
---

# Which limits of Undercar does no test guard?

Two. All tests still pass if someone removes either of them, so check both by hand when you change that code.

- **Git hooks of a connected repository stay off.** `git` in [connect.rs](../../src/connect.rs) sets `core.hooksPath=/dev/null`. Without it, connecting a repository could run code from it.
- **A long text from GitHub names its author.** The full view of an issue or pull request in [github.rs](../../src/github.rs) puts the author before each comment. Without it, an agent could take the words of a stranger for those of the maintainer.

**Seen with:** both lines were removed in a copy, and the whole suite was run. Only tests for other lines failed.

**Fix:** done in [pull request 200](https://github.com/unset-sh/undercar/pull/200), which added one test for each.
