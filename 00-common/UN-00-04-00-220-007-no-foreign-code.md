---
id: 01a2c89e-80f7-7518-ae64-3dd636c9848c
code: UN-00-04-00-220-007
title: "May Undercar run code of a repository, or call a model?"
status: current
by: agent
files: ["src/proof.rs", "src/named.rs", "src/finish.rs", "src/connect.rs"]
checked_by: ["tests/connect.rs#sync_runs_no_hook_of_the_other_repository", "tests/finish.rs#no_program_in_the_copy_writes_through_a_link_or_into_the_checkout", "tests/finish.rs#a_test_in_the_copy_finds_no_way_back_to_the_checkout"]
based_on: [UN-00-00-00-010-001]
---

# May Undercar run code of a repository, or call a model?

**It never calls a language model, and it runs no code of a repository, with three exceptions: the tests of a rule at the end of the work, new and changed tests in `undercar check --summary`, and the tests that a task names in `undercar task done`.** All hold only for the repository that an agent works in. The owner agreed to the first two on 23 December 2026. An agent added the third with the list of tasks:

- **[The check at the end](../04-interfaces/UN-04-01-01-010-017-at-the-end.md)** runs the tests that name a rule, and reads the results of earlier test runs.
- **`undercar check --summary`** runs the new and changed tests of a change on the code before and after it, to see whether they prove anything. It does that in a temporary copy ([proof.rs](../../src/proof.rs)), which it deletes, and tells Cargo, uv, pip and npm to stay offline. The checkout and its Git data stay as they are.
- **[`undercar task done`](../04-interfaces/UN-04-01-01-010-009-open-tasks.md)** runs the tests that the task names under "Done when", in the checkout.

The [two small models that rank search results](../02-retrieval/UN-02-02-01-520-001-search-ranking.md) are part of the program and write no text.

## Violation

Whoever can write to a repository could run a program on the computer of everyone who reads it.

A change that breaks this needs a person's decision first. [All limits](UN-00-04-00-220-001-limits.md) are listed together.
