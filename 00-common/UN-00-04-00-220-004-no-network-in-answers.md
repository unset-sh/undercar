---
id: 01a2c89e-7e0f-7705-92b9-14c2bd41b63b
code: UN-00-04-00-220-004
title: "When may Undercar use the network?"
status: current
by: agent
files: ["src/branch.rs", "src/branch/claim.rs", "src/collect.rs", "src/connect.rs", "src/github.rs", "src/import.rs", "src/install.rs", "src/lib.rs", "src/others.rs", "src/share.rs"]
checked_by: ["tests/connect.rs#a_copy_is_fetched_once_and_updated_only_by_sync", "tests/github.rs#reasons_come_from_github_only_after_a_person_connects_it"]
based_on: [UN-00-00-00-010-001]
---

# When may Undercar use the network?

**Never while it answers.** Only commands that fetch or share something use it, such as `sync`, `save`, `connect` and `task start`, and the hook when it fetches or shares notes, branches and logs. This is all of them:

| What | When | How long an agent waits |
| --- | --- | --- |
| `undercar connect` with an address or `github`, `undercar sync`, `undercar import`, `undercar install tools`, and the offer to install tools in `undercar init` and `undercar tools` | a person, their scheduler or a setup script runs them. When an agent runs `import`, it fetches nothing | |
| `undercar collect` | an agent may run it too. It reads the settings of the named projects from GitHub, with the person's own sign-in and only with requests that change nothing. No hook starts it | |
| `undercar task start` | first does what `undercar sync notes` does, then pushes who has the task, or two agents could take the same one | |
| `undercar save`, `undercar mark` | share notes, if these have branches of their own | |
| `undercar approve` | a person runs it at a terminal. It fetches the changed rules and pushes the ones that the person agreed to | |
| The hook fetches the notes, and pushes saved ones that the server lacks | if notes have branches of their own, at the first task or tool call of a session, and at a person's message after a pause of more than 10 minutes | at most 10 seconds for each of the two |
| Whatever fetches the notes also fetches the main branch of the code, into a reference of its own | only if a text about code that was not merged yet waits for it | part of the same 10 seconds |
| The hook [fetches the other branches](../04-interfaces/UN-04-01-01-010-019-others-changes.md) | at the start of a session and at most every 10 minutes. It writes only `refs/undercar/heads/*` | not at all, or at most 5 seconds after such a pause |
| The hook starts `undercar sync logs` | with `share` under `[log]`, as a process of its own | not at all |

Git is told not to fetch missing objects ([lib.rs](../../src/lib.rs)). A Git before 2.45 does not know that option, so Undercar then refuses to read a partial clone. A missing object is an error that the caller can see. No test notices if one is fetched.

The owner agreed to the fetches of the hook on 23 December 2026, to `collect` on 24 December and to `task start` on 30 December.

## Violation

An answer that waits for a server is slow, fails without a network, and tells others what an agent works on.

A change that breaks this needs a person's decision first. [All limits](UN-00-04-00-220-001-limits.md) are listed together.
