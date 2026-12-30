---
id: 01a2c89e-6057-76f8-b871-05cc4eaecd20
code: UN-04-02-01-010-009
title: "How are the logs of several machines collected?"
status: current
by: agent
files: ["src/share.rs"]
based_on: [UN-04-02-01-010-002]
---

# How are the logs of several machines collected?

Off by default. With `share` under `[log]` in `.undercar.toml`, `undercar sync` adds this machine's files to the branch `undercar/logs` of that repository and fetches the others.

- **A place of its own is possible,** because one branch cannot be private in a public repository. [UN-04-02-01-520-001](../04-interfaces/UN-04-02-01-520-001-logs-stay-private.md) says why this repository stopped.
- **The repository only suggests the place.** `undercar sync` asks a person once in each clone, keeps the answer for the address that Git really sends to, and sends only what happened in that checkout. Without a person it only fetches. For cloud agents, put `undercar sync logs --yes` in the setup script. Otherwise a stranger's repository could collect what you do. If the address changes, also through `insteadOf` or `pushurl` in Git's settings, it asks again.
- **A person can look first and send less.** `undercar sync logs --dry-run` lists what would go where. `logs = "fetch"` or `"off"` under `[sync]` in `.undercar.toml` stops sending for everyone, and `git config undercar.sync.logs off` for one machine, also after a yes.
- **After a yes it also runs by itself,** at most every 10 minutes during a session, when an agent runs `git push` and when it finishes a turn. The disk of a cloud agent is deleted without warning, and nobody should have to remember this. It runs in the background, so no agent waits.
- **Less leaves the machine than is written down.** Reasons of failures stay, because they can quote anything. So do names of files that the last local commit does not have, and of branches that are not on `origin`. If the logs go to another place than `origin`, no branch is named. The name of a file in a local commit is shared before that commit is.
- **Your branches, staged changes and files stay as they are.** It uses an index of its own and never forces a push.
- **A failure is shown in `undercar log`.**
