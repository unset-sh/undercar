---
id: 01a29f17-2198-70ce-88fd-1856cfa66942
ata: UN-02-04-01-310-005
title: Does resolving permitted dependencies reduce navigation work?
status: proposed
scope: unset-sh/undercar
tags: [navigation, evaluation]
related: [UN-02-04-01-040-002]
relations:
  UN-02-04-01-040-002: checks
sources:
  - id: S1
    revision: "8ddc5d04cae819e20d69ea103a15aa1667664d0c"
    url: "https://github.com/unset-sh/undercar/tree/8ddc5d04cae819e20d69ea103a15aa1667664d0c"
  - id: S2
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
    url: "https://github.com/unset-sh/undercar/blob/55c94e27d72300284ac708f77f64c910f7f69903/src/main.rs#L259-L266"
---

# Does resolving permitted dependencies reduce navigation work?

Use the [six development tasks](../evaluations/UN-02-04-01-320-003-questions.csv) once per arm. Freeze inputs before scoring. Supply only route, start and question. Resolve IDs to their unique Markdown paths under docs/notes or docs/evaluations [S1]. Approve UN-02-03-01-030-001/002, UN-02-03-01-020-001, UN-03-03-01-040-001 and UN-02-03-01-320-003, UN-04-01-01-320-002, UN-04-01-01-320-003, UN-02-03-01-320-004, UN-02-04-01-320-001 and UN-03-03-01-320-001. For N4 start with the three code notes and separately approve only src/main.rs [S2].

Freeze identical roots, order, permissions and empty caches. Only eligible roots among the two listed starts enter BM25 for each of N3 and N7. Other cases use exact lookup. An eligible direct target may appear after selection. Deeper headers only validate visibility. Exclude backlinks and suggestions.

Trace manual header following and [automatic resolution](UN-02-04-01-040-002-permitted-dependencies.md) on paper first. The CLI ranks every visible input [S1, src/main.rs lines 214–219]. If validation adds ranking candidates, mark the pair unsupported. Never filter after ranking.

Keep one request, one output hop, 8,192 source bytes and existing route limits. No retries or tuning. See [scoring](../evaluations/UN-02-04-01-320-003-navigation.md).
