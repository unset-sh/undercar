---
id: 01a2c89e-4a53-73db-a47d-1bdc15818a77
code: UN-04-01-01-010-018
title: "What does undercar check --summary say about a change?"
status: current
by: agent
files: ["src/page.rs", "src/proof.rs"]
based_on: [UN-04-01-01-010-002]
---

# What does undercar check --summary say about a change?

`undercar check --summary` runs the tests of touched rules like [the check at the end](UN-04-01-01-010-017-at-the-end.md), for a whole branch, and prints how its pull request should begin: Why, What changed, Look here, Checked and Not certain. The agent writes the first two. The rest is folded away, and a list there ends after 8 lines and says how many are missing. [page.rs](../../src/page.rs) writes the page.

- **Look here** links to the exact lines that need eyes: edited rules, weakened, removed or switched-off tests, deleted files, stored data, packages from outside, what runs by itself and the settings of checks.
- **Checked** says which new and changed tests failed on the old code and pass on the new. [proof.rs](../../src/proof.rs) runs both in a temporary copy. Only an assertion that failed counts, because the old code may lack what a test calls. A test that stopped earlier, such as at `expect` in Rust, is listed under Not certain with what it said, because that can be the bug. A test that passes on both is named under Not certain. Tests inside a Rust macro such as `proptest!`, and helpers of tests, are not compared, so a rule needs an ordinary test.
- **The copy keeps ordinary tests away from the real files:** they get their own home folder and a short list of variables, and no link or Git setting leads out. It is no locked room. A test that names a fixed place, or opens a connection itself, still reaches it. A test that needs a database, a key or installed JavaScript packages is listed as not tried.
- **`--reviewed COMMIT`** lists what changed after that review.

It ends with 0 if all is well, with 1 if a test failed, was skipped or is missing, and with 3 and "Not complete" if a test gave no clear answer. So a check that could not run never looks like a success. `undercar check --review` prints [a page for a second agent](UN-04-01-01-010-003-second-reviewer.md) instead.
