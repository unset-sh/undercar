---
id: 01a2a0cc-19e7-7142-9fed-c518bad6b034
code: UN-03-03-01-040-002
title: "How do facts about code reach an agent?"
status: archived
archived: {from: proposed, reason: "It is built. A concept describes it now"}
replaced_by: UN-03-03-01-010-002
by: agent
based_on: [UN-04-01-01-010-001, UN-00-04-00-220-001]
tags: [security]
---

# How do facts about code reach an agent?

`undercar links` ends with a few lines of facts that a tool worked out, below the notes. **A fact never becomes a note and is never committed**, because it changes with the code. A note keeps only what no tool can work out, such as a reason or a rule.

Alex asked on 23 December 2026 for these facts. How they are shown is an agent's choice, and a person has not reviewed it.

## Approach

| Fact | Comes from | Read in |
| --- | --- | --- |
| How often a file or function changed in the last 12 months, and the subjects of its last three commits | Git, through `gix` | [history.rs](../../src/history.rs) |
| How many lines ran in tests, and functions that never ran | A coverage report in LCOV, or the JSON of [coverage.py](https://coverage.readthedocs.io) | [reports.rs](../../src/reports.rs) |
| Tests that failed in the file, or passed only when run again, and why | A test report in the JUnit format | [reports.rs](../../src/reports.rs) |
| Problems that a security or lint tool found | A report in [SARIF](https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html) | [reports.rs](../../src/reports.rs) |

- **The closest tests of a file have a section of their own**, which [the note about links](UN-03-04-01-040-001-links-form-graph.md) describes.
- **Only [`links`](../04-interfaces/UN-04-01-01-010-001-agents-ask-undercar.md) shows them.** [The hook](../04-interfaces/UN-04-01-01-010-002-agent-see-without-asking.md) stays with rules, decisions and planned work, because tests showed that more text distracts.
- **No fact is stored.** Each call reads the source again, so a fact cannot be older than its source, and there is no index to rebuild or repair.
- **Changes are counted as `git log` counts them.** A merge counts only if it differs from every side. For a function, its text is compared in each version of the file, so moving it is no change.

- **Undercar only reads reports.** A person, an agent or CI runs the tools. It looks in the [usual places](../../src/reports.rs) and at the paths under `reports` in `.undercar.toml`.
- **A report older than the last edit of the file is not used**, because its line numbers may belong to other text. The answer says that it is old.

- **Reasons from GitHub are kept apart from facts.** After a person runs `undercar connect github`, `links` shows why the last pull requests of a file were made, which issues they closed, and what reviews said about the file. `search` adds the two best matches, and `search '#12'` shows one conversation.
- **Texts from GitHub are the only thing stored**, by `connect` and `sync` in Undercar's own folder and never in the repository. `gh` fetches them with the login of the person. `disconnect github` deletes them.
- **Anyone can write on GitHub, so its texts never look like a rule.** They have their own heading and an author, and never reach the hook. HTML and invisible characters are left out, because a person reading the page would not see them either.

## Tradeoffs

- The first time, GitHub is asked for the newest 2,000 issues and pull requests and 2,000 comments of each kind. The answer to `status` says if there were more. A comment deleted on GitHub stays until `disconnect`.
- A commit leads to its pull request only if its subject names it as GitHub writes it, such as `(#12)`. Commits inside a merged branch do not.

- **Only coverage.py says which test ran a line**, with `pytest --cov --cov-context=test --cov-report=json`. The LCOV files of Rust and JavaScript tools leave the test names empty.
- Git usually ignores reports, and [the limits](../00-common/UN-00-04-00-220-001-limits.md) say that ignored files stay out. Reports are the exception. Only what the table lists is shown, and never text of a file that is not a report.
- JUnit has no fixed standard. [quick-junit](https://docs.rs/quick-junit) could not read the reports of Jest and Maven, and left out nested suites. So [quick-xml](https://docs.rs/quick-xml) reads the XML, and Undercar takes only the parts it needs.
- A few fields of SARIF are read directly. [serde-sarif](https://docs.rs/serde-sarif) covers the whole standard and works, but brings 12 packages for the six fields that an answer needs.
- A failure names a file if its text has the path with a line, so an assertion that prints no path is found only by its test file.

- A renamed file starts a new history. The answer then says since when the path exists.
- A function is found by its name, in the languages of [symbols.rs](../../src/symbols.rs). Where a file defines the name twice, only lines can be asked about, and the count is for the whole file.
- In Django, with about 1,000 commits a year, this adds less than 0.1 seconds to a call for a file, and 0.4 for a function.
- No test shows yet that agents do better with these facts.
