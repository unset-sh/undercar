---
id: 01a2c4cf-4ce2-7567-a7db-9fb6d7e6c7e1
code: UN-03-03-01-410-001
title: "To judge whether a report is old, try an amended commit and a deleted file with an odd name"
status: current
by: "agent"
files: ["src/compare.rs"]
---

# To judge whether a report is old, try an amended commit and a deleted file with an odd name

Undercar has to guess whether a file went after a report was written, because no file system says when. The first version was tested with plain deletions and commits, and a review broke it in four ways. Before you change that part, try:

- **Report, commit a new file, then delete it with `git commit --amend`.** No commit of the branch names the file any more, and only Git's log of `HEAD` does.
- **A deleted file whose name is not UTF-8,** such as `a\xff.py`. Text read from Git must not end the whole check.
- **Two tools that write new reports into one folder,** where an uncommitted deletion is. The first report looks old again after each run, so the answer must name a way out.
- **A new failure in a report that may be old.** A guess must never hide it or let the check pass.

**Seen with:** the review before the repair of [the task](UN-03-03-01-120-001-deleted-after-report.md), on 30 December 2026.

**Fix:** none needed. Add a situation when a review finds a new one.
