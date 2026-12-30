---
id: 01a2c89e-4603-730d-beb8-a5f85f61a43e
code: UN-04-01-01-010-014
title: "When is an agent asked to save the lesson of a review?"
status: current
by: agent
files: ["src/hook.rs#lesson"]
based_on: [UN-04-01-01-010-002]
---

# When is an agent asked to save the lesson of a review?

`lesson` in [hook.rs](../../src/hook.rs) asks to save the situation that broke a change: what the next agent should try, not how it was repaired. It names the lists of situations (430) for the changed files and the commands. It comes once per session, when the main agent runs `git commit` and a code file that a helper had opened after a change was changed again after the helper's last call. It holds nothing back.

- **Silent** once the session saved or wrote such a list or a finding, and with `finish = false`.
- **It misses** a reviewer that opened none of the changed files, such as after only `git diff`, a reviewer that wrote or changed a code file itself, a new file that was written only through a shell command, and a fault that only a late test found.
- **It comes without need** if a helper only read a file that an earlier, committed task of the session had changed, or changed a file with a script.

No agent has used it in real work yet.
