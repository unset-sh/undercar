---
id: 01a2a43b-15b5-756e-93bb-8c380e4ea1d8
code: UN-04-01-01-410-003
title: "Which instruction files do agent clients load, and what do agents do with them?"
status: current
by: "agent"
files: ["AGENTS.md","CLAUDE.md"]
---

# Which instruction files do agent clients load, and what do agents do with them?

Claude Code reads `AGENTS.md` by itself, but not if a `CLAUDE.md` or `CLAUDE.local.md` exists. So `CLAUDE.md` has to contain `@AGENTS.md`. Neither Claude Code nor Codex loads a file because of an ordinary link.

- **HTML comments:** Codex sends them to the model. Claude Code removes them.
- **Every line without a condition is obeyed,** also where it brings nothing. In a repository without notes, "run `undercar links` first" cost about three calls per session.
- **Lines that begin with "If a test fails" were ignored.** Tell an agent something at the moment when it matters, or don't tell it.

**Seen with:** Claude Code 2.1.356 and Codex 0.180.0, with a scripted server in place of the model. What agents obey was seen in 16 sessions with one strong model.

**Fix:** none needed. Test again after a large new version of a client.
