---
id: 01a2c89e-8429-7299-9b8d-2901fb34a76f
code: UN-00-04-00-220-010
title: "May Undercar show files that Git ignores?"
status: current
by: agent
files: ["src/snapshot.rs", "src/reports.rs"]
checked_by: ["tests/links.rs#an_agent_sees_the_checkout_as_it_is"]
based_on: [UN-00-00-00-010-001]
---

# May Undercar show files that Git ignores?

**Never, such as `.env`,** with one exception: [reports of tests and other tools](../03-collection/UN-03-03-01-010-002-code-facts.md). It covers only the known report names and the paths under `reports` in `.undercar.toml`. Of these, Undercar shows only counts, names of tests and rules, and the first line of a failure or finding.

The owner confirmed the exception for the results of earlier test runs. For reports of other tools, an agent chose it.

## Violation

Files that Git ignores are where secrets are kept, and an agent may repeat what it reads.

A change that breaks this needs a person's decision first. [All limits](UN-00-04-00-220-001-limits.md) are listed together.
