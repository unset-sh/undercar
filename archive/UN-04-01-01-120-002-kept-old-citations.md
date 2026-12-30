---
id: 01a2c4b5-8205-70b4-85e9-2502b88e025b
code: UN-04-01-01-120-002
title: "Stop warning that a note cites a gone file when the citation is an old version kept on purpose"
status: archived
archived: {from: current, done: "277ce68163d8", reason: "1 line checked by Undercar, 2 lines only ticked off"}
by: ["agent","owner"]
files: ["src/hook.rs"]
scope: "unset-sh/undercar@claude/project-thread-sjunam"
---

# Stop warning that a note cites a gone file when the citation is an old version kept on purpose

Agents that open `src/hook.rs` or `src/main.rs` read ", cites a file that is gone" behind two decisions that hold. Both link to files as they were at an old commit, on purpose. `undercar check` names neither, so the two answers contradict each other, and an agent can take a valid decision for an old one.

**Done when:**

- [x] The hook no longer says "cites a file that is gone" for a link to a file at a commit where it still is, as UN-04-01-01-520-001 and UN-04-01-01-520-002 have them.
- [x] It still says so if the file with cited lines is gone. An ordinary link to a missing file is reported by `undercar check` and not by the hook, as before.
- [x] test `old_code_is_named_on_every_way_to_a_note` in `tests/hook.rs`
