---
id: 01a2a71d-ceda-7524-a8f4-1ab96e624615
code: UN-04-01-01-410-005
title: "Does a line that the hook shows once reach every agent that needs it? Try six moments"
status: current
by: "agent"
files: ["src/hook.rs","src/work.rs"]
verified: 2026-12-24 at 0568fab
---

# Does a line that the hook shows once reach every agent that needs it? Try six moments

Often not. All tests of a new line passed, and a fresh review then lost it in five ways. A review of another line found a sixth. So try these before you call such a line done:

- **The session moves to another project.** What was noted as said for the first one keeps the second one silent.
- **A helper runs a command.** It gets no task from the person, so whatever comes only with the task never reaches it.
- **The client shortens the history.** Every text has to come again, also the one that names an error.
- **The branch changes in the middle, and the agent then opens only files that it knows.** The hook returns early when nothing about a file is new, so whatever is new for another reason never comes. A trial that opens a new file misses this. [A test](../../tests/need.rs) goes through it.
- **The place for the marks cannot be written.** The line then comes never, or before each call.
- **The text gets too long.** What is cut has to be the least important of all lines, and not only of the last part.

**Seen with:** the lines of `undercar work` in [the hook](../../src/hook.rs), with `undercar hook` fed the JSON of each moment.

**Fix:** none needed there any more. [A test](../../tests/hook.rs) goes through the first three.
