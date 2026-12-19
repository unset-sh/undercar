---
id: DSG-010
kind: design
title: How can the Rust CLI preview one note change?
status: proposed
scope: unset-sh/undercar
tags: [authoring]
related: [DSG-006, EVAL-027, TEST-009]
relations:
  EVAL-027: informed-by
---

# How can the Rust CLI preview one note change?

Use existing retrieval to [find the owner](DSG-006-note-authoring.md) before preview. Resolve ambiguity manually. The local REF preview takes an explicit new or edit-by-ID choice and Markdown on stdin. It never searches.

- **New.** Take a heading, body and one approved Git citation. Derive title, unused ID and filename, kind and proposed status. Use the approved scope. Review tags and links manually.
- **Edit.** Replace only the confirmed REF body. Preserve its path and header byte for byte, including citations. Check decisions and links during review.

Reuse clap, the note parser, Git reads and range checks. Validate the candidate against the complete approved note set at a pinned commit. Check code against its own approved full commit and path. Return one unified diff on stdout. Leave the worktree and Git untouched. Keep MCP read-only.

## Acceptance

Replay [TEST-009](TEST-009-single-note-authoring.md) in temporary copies. Require no diff on duplicate IDs, occupied destinations, missing, ambiguous or out-of-scope targets, empty bodies or invalid pins and ranges. Verify meaning, audience and citations manually against Git. Defer automatic owner selection, backlink indexing and other categories.
