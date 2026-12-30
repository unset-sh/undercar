---
id: 01a2c4b5-860f-76eb-b3ae-76469d416fb0
code: UN-04-02-01-120-002
title: "Answer undercar --version"
status: archived
archived: {from: current, done: "e9eeb1b6ad87", reason: "1 line ticked off with a test that passes, 1 line only ticked off"}
by: ["agent","owner"]
files: ["src/main.rs"]
scope: "unset-sh/undercar@claude/project-thread-ppm0hh"
---

# Answer undercar --version

Agents ask for the version this way and get an error with status 2. `undercar status` names it in its first line.

**Done when:**

- [x] undercar --version prints the version: test `it_says_its_version` in `tests/setup.rs`
- [x] The build note no longer says that it is refused.
