---
id: 01a29fae-8b4f-765a-9211-4313a935f4c7
code: UN-00-01-00-330-001
was: [UN-00-01-00-340-001]
title: "Which code replaced each earlier note name?"
status: archived
archived: {from: proposed}
by: agent
based_on: [UN-00-01-00-230-001]
---

# Which code replaced each earlier note name?

All 64 notes had names such as `REF-002` until December 2026. [The list](UN-00-01-00-330-001-earlier-names.csv) gives the code that replaced each one.

Undercar doesn't read the list, and the earlier names aren't aliases. Use it to understand three places that still contain them:

- links to old commits, where the files really had those names
- recorded CSV and JSON data, and questions quoted from it
- pull requests and commits from before the change

## Limits

Evaluations and test scenarios that name an old commit ran with the earlier names, although their text now shows the codes. To run one again, check out `4dba147` or an earlier commit. Later versions can't read the earlier note headers.

A few earlier names were never real notes. `REF-003` was a draft. `GRAPH-001` and `GRAPH-002` in [the authoring evaluation](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/01-notes/UN-01-02-01-320-001-note-authoring.md), and `FND-001` and `FND-003` in [the Basic Memory evaluation](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/00-common/UN-00-06-00-320-003-basic-memory-postgres-fit.md), were test data.
