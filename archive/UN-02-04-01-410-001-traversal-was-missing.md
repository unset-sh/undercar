---
id: 01a28d6c-3280-7633-98bb-2c9f9599cd51
code: UN-02-04-01-410-001
title: "Adaptive traversal was missing from a multi-topic review lookup"
status: archived
archived: {from: proposed, reason: "It belongs to the first search, which `undercar search` replaced"}
by: agent
files: [src/main.rs]
verified: 2026-12-19 at f84f7de
---

# Adaptive traversal was missing from a multi-topic review lookup

At commit `f84f7de`, `--task --include-status proposed` searched all eight files in `docs/notes/` and the Markdown reports UN-02-00-00-320-006, UN-02-03-01-320-001, UN-02-03-01-320-002 and UN-02-03-01-320-003 with no code inputs. The request was to review a pull request with the new notes.

Only UN-02-00-00-320-006 returned (2,497 source bytes, `incomplete: false`). The CLI expands only the first ranked note ([src/main.rs:883-896](https://github.com/unset-sh/undercar/blob/74755bf8ed0e4817e4c030fa274e2775b3f52b5c/src/main.rs#L883-L896)). The old UN-02-04-01-040-001 title lacked the topic name. Neither observation establishes why UN-02-00-00-320-006 ranked first.

The draft now names adaptive traversal in the [design title](UN-02-04-01-040-001-adaptive-traversal.md) and tags. Check discovery on fresh work before attributing improvement or changing ranking.
