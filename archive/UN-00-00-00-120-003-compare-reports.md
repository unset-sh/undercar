---
id: 01a2c35a-cae2-7191-89ad-3d47196419e4
code: UN-00-00-00-120-003
title: "Compare the reports of tools before and after a change"
status: archived
archived: {from: current, done: "447164535aae", reason: "3 lines checked by Undercar, 1 line only ticked off"}
by: ["agent","owner"]
files: ["src/compare.rs", "src/reports.rs"]
based_on: [UN-00-00-00-120-002]
scope: "unset-sh/undercar@claude/project-thread-50hcvq"
---

# Compare the reports of tools before and after a change

**Done when:**

- [ ] test `only_a_test_that_ran_and_passed_counts_as_repaired` in `tests/compare.rs`
- [ ] test `a_problem_keeps_its_identity_when_its_line_moves` in `tests/compare.rs`
- [ ] test `a_tool_that_was_silenced_or_did_not_run_repairs_nothing` in `tests/compare.rs`
- [x] A fresh helper has reviewed the change.
