---
id: 01a28d9c-6270-7d08-b454-0e4b3d3dc82f
ata: UN-01-03-01-040-001
title: How can code and its annotations lead to each other?
status: proposed
scope: unset-sh/undercar
tags: [code-search, retrieval]
---

# How can code and its annotations lead to each other?

## Approach

Keep one durable explanation in the note that owns it. Use [research](../../src/templates/330-research.md) for behavior, an invariant for a constraint or a decision for a choice. Explain why it matters and what could break. Add [code_refs](../../docs/design.md#code-references-at-an-exact-revision) through the [authoring workflow](UN-01-02-01-040-001-note-authoring.md). Leave source files unchanged.

- **Note to code.** Resolve the exact repository, commit, path and inclusive lines. Verify the claim manually in Git. Cite note and code revisions separately.
- **Code to notes.** Find approved references with the same repository, commit and path whose ranges overlap the selection. Resolve symbols to ranges with Serena or scoped native search. A name alone is insufficient. Rebuild matches from reviewed headers when notes change. Never write backlinks.

## Boundaries

Check access to both sides and note visibility before revealing matches. Count the lookup as one hop. Deduplicate by note repository, revision and ID. Return only evidence adding a fact or qualification within [8,192 source bytes](../02-retrieval/UN-02-00-00-040-002-evidence-budget.md), without a fixed hit count. Report gaps without exposing denied records.

Changed revisions, moves and ambiguous symbols need revalidation. Keep local edits separate. Never move an anchor silently. Code governs current behavior. Propose corrections through review. See the [manual walkthrough](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/01-notes/UN-01-03-01-310-001-code-annotations.md).
