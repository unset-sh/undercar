---
id: 01a2c89e-53dc-7498-9db7-fb9554be0cf2
code: UN-01-02-01-010-003
title: "What do notes on branches of their own not solve?"
status: current
by: agent
files: ["src/branch.rs#save"]
based_on: [UN-01-02-01-010-001]
---

# What do notes on branches of their own not solve?

- **A note does not become true by itself.** On 26 past changes of code, a mark on every note that links a changed file would have been right for 16% of the marks, and would have missed two thirds of the notes that were edited. A mark only for changed cited lines would have come once. So `check --since` gives a hint and does not fail.
- **Code and its rule are two pull requests.** Nothing makes a person merge the code first.
- **Links between notes and code do not work on GitHub's website.** They work in the folder.
- **Protection is a setting of the server.** Without a ruleset for `undercar/rules`, anyone who may push can change a rule. An agent that acts with the account of a person can also merge for that person. This was not tried on GitHub.
- **Without `undercar` installed there is no warning.** AGENTS.md then has a Git command that fetches the notes.
- **A reason cannot be corrected** once it is shared, because the history only moves forward.
- **Old change branches stay** until someone deletes them, because cloud agents may not delete a branch.
- **Without Undercar's hook, unsaved notes can be lost.** `git worktree remove` deletes an ignored folder without a warning. Checking out code from before the move can overwrite it.
- **No branch may be called `undercar`,** because Git can't keep it beside `undercar/notes`.
- **It costs time.** In one cloud container, the first tool call of a session took 1.0 second instead of 0.1, with a server on the same machine. A command with `git`, `rm` or `mv` took 0.3 seconds longer.
  - [Why the first call can be slow](UN-01-02-01-410-002-slow-first-call.md) and how to find the cause is a note of its own.
- **CI has to run `undercar sync` before `undercar check`.**

## What was tried

On a copy of this repository with a local stand-in for GitHub, all 57 cases held: fresh and shallow clones, agents that save at the same moment, worktrees, old code, rewritten history and proposed rules. Agents saw the same notes for every file as before the move.
