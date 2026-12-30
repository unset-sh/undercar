---
id: 01a2c4b5-847b-704d-bded-a45b3c899b35
code: UN-04-02-01-120-001
title: "Try new tests on the old code also with a pytest that ignores PYTHONPATH"
status: archived
archived: {from: current, done: "c85d40bd1839", reason: "1 line checked by Undercar, 3 lines only ticked off"}
by: ["agent","owner"]
files: ["src/proof.rs","src/named.rs"]
scope: "unset-sh/undercar@claude/project-thread-k0d5h9"
---

# Try new tests on the old code also with a pytest that ignores PYTHONPATH

`undercar check --summary` runs new tests on the old code and names the code through `PYTHONPATH`. A `pytest` whose first line has `-E`, as pipx installs it, ignores that variable. The answer is then "could not be tried on the old code", although the same test is proved with another pytest.

**Done when:**

- [x] check --summary proves a new test with a pytest whose first line has -E, as pipx installs it.
- [ ] test `a_pytest_that_ignores_pythonpath_proves_a_test_too` in `tests/finish.rs`
- [x] The build note no longer names it as a limit.
- [x] A test fails without the change. Undercar tried it on the old code.
