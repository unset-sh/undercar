---
id: 01a28d9c-6270-7b06-b992-749114d24d31
ata: UN-02-04-01-320-001
title: Could fewer linked notes support both development questions?
status: current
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

# Could fewer linked notes support both development questions?

## Method

[UN-02-04-01-310-003](../notes/UN-02-04-01-310-003-linked-evidence.md) used one approved [UN-02-03-01-020-001](../notes/UN-02-03-01-020-001-code-search.md) lookup for two unchanged [development questions](UN-02-03-01-320-002-questions.csv) [S1]. We froze the full response and manual whole-note selections before scoring. Both used one hop and at most 8,192 source bytes per question.

## Results and limits

| Task | Map and both notes | Selected note | Selected bytes |
| --- | ---: | --- | ---: |
| DEV-014 · TSX support | 3,021 | UN-02-03-01-030-001 | 1,216 |
| DEV-015 · Missing path | 3,021 | UN-02-03-01-030-002 | 1,179 |

The full and filtered results each supported 2/2 tasks. UN-02-03-01-030-001 explained the language and file restrictions. UN-02-03-01-030-002 explained deferred loading of all approved paths and failure before ranking. The map helped navigation but added no required fact. Neither task lost evidence to the budget.

Selected text totaled 2,395 versus 6,042 source bytes across the two questions, down 60.4%. The CLI still returned all three notes. This measures manual filtering on a known map. Automatic discovery, model token savings and larger result sets remain untested.

After scoring we verified the returned notes against Git [S1] and their code and README citations at [S2].
