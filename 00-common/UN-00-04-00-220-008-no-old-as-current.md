---
id: 01a2c89e-81f1-704d-9ac2-4387978a3c23
code: UN-00-04-00-220-008
title: "May Undercar show old text as current?"
status: current
by: agent
files: ["src/links.rs", "src/report.rs", "src/find.rs", "src/hook.rs#citations"]
checked_by: ["tests/retrieval.rs#an_old_version_names_its_commit_and_matches_git_line_by_line", "tests/hook.rs#old_code_is_named_on_every_way_to_a_note"]
based_on: [UN-00-00-00-010-001]
---

# May Undercar show old text as current?

**Never.** An answer names its commit and lines. A note is evidence only for the version that it cites, and an old citation carries a label.

## Violation

An agent that trusts an outdated answer makes a wrong change and cannot notice it.

A change that breaks this needs a person's decision first. [All limits](UN-00-04-00-220-001-limits.md) are listed together.
