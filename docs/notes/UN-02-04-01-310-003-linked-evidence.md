---
id: 01a28d92-5438-77b7-a55d-2b56130f96b8
ata: UN-02-04-01-310-003
title: Which direct links add evidence for the task?
status: proposed
scope: unset-sh/undercar
tags: [retrieval, code-search]
related: [UN-02-03-01-320-004]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/978eaabc54196d975757da15f97b1c5de2a2c0ed"
    revision: "978eaabc54196d975757da15f97b1c5de2a2c0ed"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
---

# Which direct links add evidence for the task?

## Scenario

After [UN-02-03-01-310-001](../evaluations/UN-02-03-01-320-004-task-hit-limit.md), manually compare two selections from the same approved [UN-02-03-01-020-001](UN-02-03-01-020-001-code-search.md) lookup at [S1]. Use only [DEV-014 and DEV-015](../evaluations/UN-02-03-01-320-002-questions.csv), unchanged. Freeze both selections before scoring.

- Baseline uses the current three-hit CLI output.
- Candidate uses the map to find direct links. Keep a whole note only if it adds a required fact or qualification. Apply this to the map too. Skip duplicates and stop when supported or out of candidates. No hit quota or count cap.

Keep visibility checks, one hop and 8,192 UTF-8 source bytes per question, excluding line endings. Flag missing facts separately from budget omissions. No extra reads to fill gaps.

## Expected result

DEV-014 needs the extension check, documented languages and file restrictions. DEV-015 needs deferred loading, validation of all approved paths and failure before ranking. Score returned text alone. A link alone proves nothing.

Compare coverage, redundant hits and bytes. Manually verify notes against [S1] and underlying claims against [S2] after scoring. This small fixture checks whether filtering preserves evidence. It cannot test discovery, automatic ranking or returns above three. No models, services or held-out cases.
