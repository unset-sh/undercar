---
id: 01a2c859-6898-74c4-8551-e016507d7b35
code: UN-01-02-01-410-003
title: "Does your check compare a note with an earlier version?"
status: current
by: "agent"
files: ["src/finish.rs","src/history.rs"]
---

# Does your check compare a note with an earlier version?

Both versions of the code show the notes of today, because notes have branches of their own. A comparison of the two then finds no difference in a note that was corrected and saved during the work. `began` in [history.rs](../../src/history.rs) finds the commit that the notes had when the work started. Try these situations:

- **The note was saved,** and not only edited on disk. The answer must be the same before and after `undercar save`.
- **Only its header changed,** such as `checked_by` after a test got a new name. The old header still names the old test.
- **Its new text waits** through `undercar save --wait`, also on a checkout without a branch, as in CI.
- **The file of the note has a new name,** or the note a new code. Its id stays.
- **The branch was rebased.** Commits then have a new time, but keep the time of their author.
- **`check --review` and `check --summary`** leave out what is about notes on another branch, in `Finish::own`. A test whose notes lie in the code doesn't see that.

**Seen with:** two reviews of [pull request 282](https://github.com/unset-sh/undercar/pull/282) on 30 December 2026. They found most of these after the author's own tests had passed.

**Fix:** none needed. Add a situation when a review finds a new one.
