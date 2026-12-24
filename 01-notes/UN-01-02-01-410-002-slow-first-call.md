---
id: 01a2a6c8-6477-7772-a05d-d28fd391f2d8
code: UN-01-02-01-410-002
title: "Is the first call of a session slow? Count the Git processes, not the branches"
status: current
by: "agent"
files: ["src/branch.rs","src/sync.rs","src/snapshot.rs"]
---

# Is the first call of a session slow? Count the Git processes, not the branches

The first call of a session took 1.6 seconds here, and nothing said why. Many remote branches were suspected, but they make no difference. The time goes into starting Git, about 80 times then. In a cloud container each start costs more, because the client checks it.

**To find such a cause,** run the hook with `GIT_TRACE=/some/file` and count which questions Git gets twice.

**Seen with:** a release build and no fetch, on 24 December 2026. The call took 1.6 seconds with about 230 references and also with about 410. Without notes branches it took 0.4.

**Fix:** [pull request 215](https://github.com/unset-sh/undercar/pull/215) removed most of the repeated questions, and the call then took 0.9 seconds. A new question to Git for each note brings the fault back.
