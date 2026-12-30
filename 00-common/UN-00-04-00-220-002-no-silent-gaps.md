---
id: 01a2c89e-7bdb-7380-9bc1-cc8ca6bef5cb
code: UN-00-04-00-220-002
title: "May an answer leave something out?"
status: current
by: agent
files: ["src/report.rs", "src/find.rs", "src/links.rs", "src/usage.rs", "src/snapshot.rs"]
checked_by: ["tests/links.rs#long_answers_say_what_they_leave_out", "tests/links.rs#archived_notes_are_left_out_of_links_and_counted", "tests/log.rs#files_whose_names_were_not_shared_are_not_counted_as_one"]
based_on: [UN-00-00-00-010-001]
---

# May an answer leave something out?

**Only if it says so.** If a result was cut or skipped, the answer says how much is missing and why, also when the skipped part is of no use to the reader.

This holds for every form of an answer, such as `--csv`, `--last` and an output that was added later.

## Violation

An agent that trusts an incomplete answer makes a wrong change and cannot notice it. That is worse than no answer. In a trial on 30 December 2026, every agent broke this in the same place: an option that shows only the newest entries, without the number of those left out.

A change that breaks this needs a person's decision first. [All limits](UN-00-04-00-220-001-limits.md) are listed together.
