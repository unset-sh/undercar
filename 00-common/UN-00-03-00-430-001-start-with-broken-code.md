---
id: 01a2c51c-4c55-7023-9366-33d39a79eec4
code: UN-00-03-00-430-001
was: [UN-00-03-00-410-003]
title: "Try the start script while the code does not build"
status: current
by: "agent"
files: ["scripts/cloud-start.sh"]
verified: "2026-12-30 at 2b75344"
---

# Try the start script while the code does not build

After a download, the agent begins at once, and [cloud-start.sh](../../scripts/cloud-start.sh) builds in the background from the same folder. That build can fail, because the agent's change is only half done. Whatever the script does after it must not depend on it.

Two situations broke a change of the script, and both reviews found them only by trying:

- the build fails after an older program was downloaded
- a server that accepts the download and then sends almost nothing. The time limit of `curl` counts for each try, so a retry doubles it.

**Try it** in a copy of the repository, with `CLAUDE_CODE_REMOTE=true`, `UNDERCAR_PROGRAM=file:///path/to/archive.tar.gz` and a stand-in named `cargo` at the front of the `PATH`. The program lands beside that stand-in, so your own stays as it is.

**Seen with:** two reviews of [pull request 276](https://github.com/unset-sh/undercar/pull/276).

**Fix:** none needed, both were repaired there.
