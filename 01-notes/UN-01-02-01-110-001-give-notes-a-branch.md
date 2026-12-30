---
id: 01a2c89e-624b-74ea-a18e-1fb71b27dfae
code: UN-01-02-01-110-001
title: "How do I give the notes of a repository branches of their own?"
status: current
by: agent
files: ["src/branch.rs"]
based_on: [UN-01-02-01-010-001]
---

# How do I give the notes of a repository branches of their own?

1. Merge the open pull requests that change notes. Later they conflict. Give a design that is built the type concept, or each correction of it needs a yes. Its older versions stay readable.
2. Run `undercar branch` in a clean checkout. It keeps the history of the folder, changes only this machine and prints the two commands to push.
3. Protect both branches against overwriting and deleting, and `undercar/rules` also against pushes without a pull request.
4. Open a pull request for the code side, which removes the folder. Add `undercar sync` to CI.

[branch.rs](../../src/branch.rs) holds nearly all of it, with the reasons in `src/branch/reasons.rs`, [snapshot.rs](../../src/snapshot.rs) reads the notes into an answer, and `tests/branch.rs` tries it.

## If it fails

- **"cannot lock ref":** a branch is called `undercar`. Git keeps `undercar/notes` as a path, so both exclude each other. Rename that branch.
