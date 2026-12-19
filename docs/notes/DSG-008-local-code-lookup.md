---
id: DSG-008
kind: design
title: How should the Rust CLI resolve code_refs in both directions?
status: proposed
scope: unset-sh/undercar
tags: [code-search, retrieval]
related: [EVAL-025]
relations:
  EVAL-025: informed-by
---

# How should the Rust CLI resolve code_refs in both directions?

## Approach

Start with [annotations](DSG-007-code-annotations.md) in one local repository. Keep `--commit` and approved `--path` inputs for current notes. Require a separate full `--code-commit` and one approved `--code` file. A reference grants no access.

Reuse clap, the existing YAML parser, note visibility checks and Git blob reader. Parse [code_refs](../design.md#code-references-at-an-exact-revision) only for these mutually exclusive modes. Scan approved notes in memory.

- `--refs-from ID` returns the exact cited code spans in the approved file.
- `--refs-at START-END` returns candidate note IDs and cited note bodies for overlapping ranges. Omit YAML. Leave relevance selection to the caller.

Require exact repository, code commit and path. Validate inclusive one-based ranges against the blob. Symbols are hints. Return each note body once with all distinct eligible matching ranges. Order by note ID then range. Return JSON with separate note and code citations.

## Boundaries

Check both scopes before disclosure. Treat denied and stale matches as absent. Reject invalid input without raw errors. Use one hop without expanding related notes. Reuse [8,192-byte accounting](DSG-004-evidence-budget.md) for whole hits. Bypass the three-hit cap only in these modes. Flag budget omissions.

Keep existing CLI and MCP behavior unchanged. Defer persistent indexing, cross-repository lookup and automatic symbol resolution.
