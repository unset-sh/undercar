---
id: 01a28d9c-6270-7d1b-ad7a-57909d3cd1cd
ata: UN-01-03-01-310-001
title: Can a code selection find the right notes and lead back to Git?
status: proposed
scope: unset-sh/undercar
tags: [code-search, retrieval]
related: [UN-01-03-01-040-001]
relations:
  UN-01-03-01-040-001: checks
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/978eaabc54196d975757da15f97b1c5de2a2c0ed"
    revision: "978eaabc54196d975757da15f97b1c5de2a2c0ed"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
---

# Can a code selection find the right notes and lead back to Git?

## Scenario

Walk through [code annotations](UN-01-03-01-040-001-code-annotations.md) manually. Approve UN-02-03-01-020-001, UN-02-03-01-030-001 and UN-02-03-01-030-002 at [S1] and the cited code at [S2] separately. Use one hop and 8,192 source bytes. Keep candidate matches separate from evidence returned.

## Expected result

1. From UN-02-03-01-030-001 [S1], verify `read_blob` at `src/main.rs:40–64` [S2]. In reverse, line 42 should find only UN-02-03-01-030-001 for a TSX question.
2. At lines 52–55 [S2], both notes overlap. For “Why does a guide query pass before a location query fails?”, UN-02-03-01-030-002 alone supplies the trigger and failure. Verify its other citations separately after selection.
3. **Stale revision.** Repeat step 2 at the same path and lines with code access retained. Change only the code revision to [S1]. Exclude the old references from current results.
4. **Denied access.** Restore step 2’s matching code revision [S2] and withhold only code access. Disclose no restricted matches, counts or excerpts.

Check every claim manually against its Git pin. Record ambiguity and omissions. No automatic edits, models, services or held-out cases.
