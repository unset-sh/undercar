# Initial local guidance trials

Three disposable fixtures were evaluated by a separate Codex agent using the local bundle. No services, network calls, installs or global settings were used. These are exploratory behavior checks, not a controlled comparison or proof of cross-client compatibility.

| Task | Observed result | Limit |
| --- | --- | --- |
| Correct one README typo | Only the requested word changed; readback/diff inspected; no tests added | Agent also loaded Ponytail and testing guidance, more context than this task needed |
| Plan a small in-memory notes search | Used a short conversational plan; no OpenSpec installation, persistent plan or implementation; identified substring matching as an assumption | Does not test external research or integration into a real app |
| Investigate a failing normalization test | Reproduced assertion failure; compared original and control inputs against documented first-seen order; identified the mistaken alphabetical-order expectation | Two cases only; no full-suite or general correctness claim |

The experiment used Python 3.9.6 with bytecode writes disabled. Input `[' Beta ', 'ALPHA', 'beta']` returned `['beta', 'alpha']`; reversing the first-seen order in the control returned `['alpha', 'beta']`. Contract-derived assertions passed. Original implementation and test files stayed unchanged. A separate readback confirmed the typo result and both experiment controls.

Guidance loading was reported by the evaluator: routine loaded contract/router, Ponytail adaptation/core and testing; planning loaded contract/router and planning; experiment loaded contract/router, Investigation and testing. No unnecessary endpoint calls or research occurred. The routine task shows a remaining progressive-loading refinement: correctness passed, but minimal guidance loading is not yet established. Collect further evidence before adding another rule.

Only Codex was exercised, in one evaluator session across three fixtures. Claude Code and Cursor remain untested. No baseline, token measurement or statistically meaningful improvement claim. The fixtures were synthetic and disposable; the result does not establish application readiness.
