---
id: 01a2a0cc-19e7-7142-9fed-c518bad6b034
ata: UN-03-03-01-040-002
title: "How do facts about code reach an agent?"
status: proposed
scope: unset-sh/undercar
related: [UN-04-01-01-040-002, UN-00-04-00-220-001]
---

# How do facts about code reach an agent?

`undercar links` ends with a few lines of facts that a tool worked out, below the notes. **A fact never becomes a note and is never committed**, because it changes with the code. A note keeps only what no tool can work out, such as a reason or a rule.

Alex asked on 23 December 2026 for these facts. How they are shown is an agent's choice, and a person has not reviewed it.

## Approach

| Fact | Comes from | Read in |
| --- | --- | --- |
| How often a file or function changed in the last 12 months, and the subjects of its last three commits | Git, through `gix` | [history.rs](../../src/history.rs) |
| How many lines ran in tests, functions that never ran, and which tests ran the lines | A coverage report in LCOV, or the JSON of [coverage.py](https://coverage.readthedocs.io) | [reports.rs](../../src/reports.rs) |
| Tests that failed in the file, or passed only when run again, and why | A test report in the JUnit format | [reports.rs](../../src/reports.rs) |

- **Only [`links`](../04-interfaces/UN-04-01-01-040-002-agents-ask-undercar.md) shows them.** [The hook](../04-interfaces/UN-04-01-01-040-003-agent-see-without-asking.md) stays with rules, decisions and planned work, because tests showed that more text distracts.
- **Nothing is stored.** Each call reads the source again, so a fact cannot be older than its source, and there is no index to rebuild or repair.
- **Changes are counted as `git log` counts them.** A merge counts only if it differs from every side. For a function, its text is compared in each version of the file, so moving it is no change.

- **Undercar only reads reports.** A person, an agent or CI runs the tools. It looks in the [usual places](../../src/reports.rs) and at the paths under `reports` in `.undercar.toml`.
- **A report older than the last edit of the file is not used**, because its line numbers may belong to other text. The answer says that it is old.

## Tradeoffs

- **Only coverage.py says which test ran a line**, with `pytest --cov --cov-context=test --cov-report=json`. The LCOV files of Rust and JavaScript tools leave the test names empty. For one failing test, [`undercar trace`](../00-common/UN-00-06-00-520-002-undercar-trace-run-test.md) says it.
- Git usually ignores reports, and [the limits](../00-common/UN-00-04-00-220-001-limits.md) say that ignored files stay out. Reports are the exception. Only what the table lists is shown, and never text of a file that is not a report.
- JUnit has no fixed standard. [quick-junit](https://docs.rs/quick-junit) could not read the reports of Jest and Maven, and left out nested suites. So [quick-xml](https://docs.rs/quick-xml) reads the XML, and Undercar takes only the parts it needs.
- A failure names a file if its text has the path with a line, so an assertion that prints no path is found only by its test file.

- A renamed file starts a new history. The answer then says since when the path exists.
- A function is found by its name, in the languages of [symbols.rs](../../src/symbols.rs). Where a file defines the name twice, only lines can be asked about, and the count is for the whole file.
- In Django, with about 1,000 commits a year, this adds less than 0.1 seconds to a call for a file, and 0.4 for a function
- No test shows yet that agents do better with these facts.
