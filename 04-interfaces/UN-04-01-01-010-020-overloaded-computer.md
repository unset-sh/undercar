---
id: 01a2c89e-4c65-7050-8289-d09de6105bcc
code: UN-04-01-01-010-020
title: "What does an agent hear when the computer is overloaded?"
status: current
by: agent
files: ["src/computer.rs"]
based_on: [UN-04-01-01-010-002]
---

# What does an agent hear when the computer is overloaded?

Several agents on one computer don't see each other's test runs. [computer.rs](../../src/computer.rs) compares the load of the last minute with the number of processor cores. If it is at least twice as high, the hook tells the agent to run only the tests for its change, and to put `undercar computer --wait;` in front of a large run.

- **Once for each agent,** and again after 15 minutes. It blocks nothing.
- **The line arrives with the result of the call,** and nothing reaches an agent while a command runs. So it helps with the next command, not with this one.
- **`undercar computer --wait; COMMAND`** ends once less than 75% of the processor and 95% of the memory is in use, or after 10 minutes. Those that wait go on one after the other. `undercar computer` alone shows load, processor, memory, disk and the busiest programs.
- **None of it goes into the log,** because the log can be public. A value that the system does not give is left out.
- **Silent on Windows,** which has no such load. A container that only reached its own processor limit is not noticed either.
- **What it brings:** six runs of the tests of date-fns took about 110 seconds in total on 4 cores, all at once or two at a time. Two at a time, a run ended after 74 seconds on average instead of 109. No test timed out in either case, so whether false time-outs become rarer is not known. One agent has been watched with it, under a pretended load, and it followed the line.

`file_open = false` under `[hooks]` turns the line off too.
