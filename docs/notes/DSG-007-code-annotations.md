---
id: DSG-007
kind: design
title: How can code and its annotations lead to each other?
status: proposed
scope: unset-sh/undercar
tags: [code-search, retrieval]
related: [EVAL-024]
relations:
  EVAL-024: informed-by
---

# How can code and its annotations lead to each other?

## Approach

Keep one durable explanation in the note that owns it. Use [REF](../note-templates/REF.md) for behavior, INV for a constraint or ADR for a decision. Explain why it matters and what could break. Add [code_refs](../design.md#code-references-at-an-exact-revision) through the [authoring workflow](DSG-006-note-authoring.md). Leave source files unchanged.

- **Note to code.** Resolve the exact repository, commit, path and inclusive lines. Verify the claim manually in Git. Cite note and code revisions separately.
- **Code to notes.** Find approved references with the same repository, commit and path whose ranges overlap the selection. Resolve symbols to ranges with Serena or scoped native search. A name alone is insufficient. Rebuild matches from reviewed headers when notes change. Never write backlinks.

## Boundaries

Check access to both sides and note visibility before revealing matches. Count the lookup as one hop. Deduplicate by note repository, revision and ID. Return only evidence adding a fact or qualification within [8,192 source bytes](DSG-004-evidence-budget.md), without a fixed hit count. Report gaps without exposing denied records.

Changed revisions, moves and ambiguous symbols need revalidation. Keep local edits separate. Never move an anchor silently. Code governs current behavior. Propose corrections through review. See the [manual walkthrough](TEST-007-code-annotations.md).
