---
id: 01a28d8a-2e48-74c7-a7f2-0accd2764f14
ata: UN-02-03-01-310-001
title: Do six hits improve development evidence at the same byte limit?
status: proposed
scope: unset-sh/undercar
tags: [retrieval]
related: [UN-04-01-01-320-003]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/81520d49db3ab050fd3b8fbc732ddf54987f05b4"
    revision: "81520d49db3ab050fd3b8fbc732ddf54987f05b4"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
---

# Do six hits improve development evidence at the same byte limit?

## Scenario

[Named lookup](../evaluations/UN-04-01-01-320-003-codex-mcp-read.md) fit three hits. Test task search separately. Use disposable CLI builds from [S1] against the [UN-02-03-01-320-002](../evaluations/UN-02-03-01-320-002-development-tasks.md) documents and code (condition 3) at [S2]. Feed only the [six original questions](../evaluations/UN-02-03-01-320-002-questions.csv) in order, once per arm. Freeze all 12 outputs before scoring.

Vary only the output cap in `src/notes.rs` (reservation and expansion stop). Keep `MAX_HITS` at three in `src/task.rs` calculations so the third document preference and code quotas stay fixed [S1]. Preserve ranking, visibility checks, one hop and 8,192 UTF-8 source bytes excluding line endings. Stop on a changed baseline prefix or budget violation. No retries, tuning, models, services or held-out cases.

## Expected result

Compare three versus six using UN-02-03-01-320-002 complete, partial and missing grades on returned evidence alone. Preserve the false premise check in DEV-018. Record bytes, omissions and which extra hits supply missing facts, repeat evidence or add noise. Manually verify every range against Git [S2] after scoring.

Keep three by default. Consider six only if more decisions become complete with no regressions. Report the extra context cost. This batch cannot establish category diversity or answer quality.
