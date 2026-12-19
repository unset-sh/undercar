---
id: EVAL-025
kind: evaluation
title: Did the pinned code references work in both directions?
status: current
scope: unset-sh/undercar
tags: [code-search, retrieval]
related: [EVAL-024]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/978eaabc54196d975757da15f97b1c5de2a2c0ed"
    revision: "978eaabc54196d975757da15f97b1c5de2a2c0ed"
  - id: S2
    url: "https://github.com/unset-sh/undercar/tree/55c94e27d72300284ac708f77f64c910f7f69903"
    revision: "55c94e27d72300284ac708f77f64c910f7f69903"
---

# Did the pinned code references work in both directions?

## Method

[TEST-007](../notes/TEST-007-code-annotations.md) was a manual walkthrough. The CLI returned GRAPH-002 and its two references at [S1] in 3,021 source bytes. We inspected their headers and separately verified the code at [S2] in Git. We kept one hop and 8,192 source bytes.

## Results and limits

- **Direct match.** REF-001 located `read_blob` at `src/main.rs:40–64` [S2]. Only REF-001 covered the extension check on line 42.
- **Overlap.** Both references covered lines 52–55 [S2]. REF-002 alone explained the missing path, the trigger at `src/task.rs:34–47` and loading all approved files at `src/main.rs:259–266` [S2].
- **Stale revision.** With access retained, changing the code pin to [S1] moved the missing-path check to lines 54–57. We excluded the old anchors.
- **Denied access.** Restoring [S2] and withholding code access required suppressing all matches, counts and excerpts in the simulated response.

The walkthrough supports the [annotation design](../notes/DSG-007-code-annotations.md). Reverse matching, relevance selection and access enforcement were manual. Runtime behavior remains unverified.
