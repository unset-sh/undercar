---
id: 01a29fde-6ebc-75c0-a01b-3cccac3fb131
code: UN-03-05-01-010-001
was: [UN-03-05-01-040-001]
title: "How do agents read other repositories?"
status: current
by: agent
files: [src/connect.rs]
based_on: [UN-00-04-00-220-001, UN-00-00-00-120-001]
tags: [security, network]
---

# How do agents read other repositories?

A person connects a repository once. After that, `links` and `check` follow citations into it, and every answer names the version it read and its age. Agents never fetch anything.

## Approach

| Command | What it does | Network |
| --- | --- | --- |
| `undercar connect FOLDER` | Uses a clone that is already here, with its uncommitted files | no |
| `undercar connect github.com/OWNER/NAME` | Keeps a copy without files in Undercar's own folder | yes |
| `undercar connect github` | Keeps the issues and pull requests of this repository, as [facts about code](UN-03-03-01-010-002-code-facts.md) | yes |
| `undercar status` | Lists each one with its commit, age and place | no |
| `undercar sync` | Fetches each one into `origin/*` | yes |
| `undercar disconnect OWNER/NAME` | Ends access, and leaves the copy | no |

- **The list stays on the machine**, in `~/.local/share/undercar` or `$UNDERCAR_HOME`. It decides what agents may read, so Git must not carry it. `related = ["OWNER/NAME"]` in `.undercar.toml` only suggests.
- **A list belongs to one clone.** Its worktrees share it. A second clone needs its own, because the name in `.undercar.toml` is something any repository can claim.
- **Connecting works in one direction.** Once the other repository is connected back, its agents also see who cites their files.
- **Git does the fetching**, with the login the person already has. It cannot ask for a password, so it fails instead of waiting.
- **A failed sync changes no answer.** The answer then says that the last sync failed and how old the copy is.

A scheduler on the machine can run `undercar sync` every 15 minutes. Undercar installs none.

## Tradeoffs

- Citations are compared with the files in a connected clone, not with its `origin/main`. The answer shows both commits, so an agent can see when they differ.
- `repin` leaves citations of other repositories alone, and lists them.
- `links` cannot start from a file in another repository. Run it there.
- Every answer reads each connected repository again. With 13,000 files that takes about two seconds.
