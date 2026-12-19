---
id: TEST-002
kind: test-scenario
title: Does a complex task need more exploration or more output?
status: proposed
scope: unset-sh/undercar
tags: [retrieval]
related: [DSG-004, TEST-001]
relations:
  DSG-004: checks
---

# Does a complex task need more exploration or more output?

Run only for repeated gaps on complex tasks. Freeze the [standard scenario](TEST-001-traversal.md), required facts, source permissions, Git pin and selector. Compare the baseline against two controlled changes.

1. Explore up to 50 notes, three hops automatically and five by explicit request. Keep three hits and 8,192 bytes. Confirm the depth-four fixture becomes reachable only on request.
2. Keep those candidates and ranking. Allow eight hits and 32,768 bytes. Record additional supported facts, unrelated hits and actual bytes. Flag evidence excluded by code selection separately.

Repeat access and cycle checks at the [extended limits](DSG-004-evidence-budget.md). Reject depth six. Confirm the next request returns to standard defaults. Manually verify each citation against Git.

Keep defaults unchanged. Consider adoption separately only if the extra evidence justifies the context cost without losing qualifications or weakening access controls.
