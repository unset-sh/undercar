---
id: TEST-001
kind: test-scenario
title: Does another hop recover missing evidence safely?
status: proposed
scope: unset-sh/undercar
tags: [retrieval]
related: [DSG-003, DSG-004]
relations:
  DSG-003: checks
  DSG-004: checks
---

# Does another hop recover missing evidence safely?

After CLI and MCP parity, compare [standard traversal](DSG-003-adaptive-traversal.md) with a forced one-hop baseline at one pin, question and scope. Keep starting selection and frozen evaluations unchanged.

- Stop at one hop for a supported question. In a disposable copy, start at REF-001 and reach REF-002 via GRAPH-002 only when a subject term is missing. A fourth note beyond REF-002 needs an explicit third hop. Reject larger requests.
- Test a cycle, duplicate paths and more than 20 candidates. Deny the map, then restrict a target beyond the cap. Neither case may reveal protected references or allow a shortcut through a denied note.
- Require a policy, caller, implementation and regression test close to the root. Report missing facts. Separately put a supporting note at depth four and confirm it stays unreachable.

Track explored notes, hits and bytes separately. Identify depth, candidate, code selection and output limits. Apply the [shared limits](DSG-004-evidence-budget.md) and verify both clients’ citations against Git. Retain one hop if deeper retrieval adds no useful evidence.
