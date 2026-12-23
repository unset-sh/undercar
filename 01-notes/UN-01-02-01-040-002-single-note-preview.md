---
id: 01a28dc1-dc30-7400-ba18-48bf15560d18
ata: UN-01-02-01-040-002
title: How can the Rust CLI preview one note change?
status: superseded
scope: unset-sh/undercar
tags: [authoring]
related: [UN-01-02-01-040-001]
---

# How can the Rust CLI preview one note change?

Replaced by `undercar new`, described in [the naming standard](../00-common/UN-00-01-00-230-001-naming-standard.md). Agents now edit notes directly and review the change in Git. The text below describes the removed preview.

Use existing retrieval to [find the owner](UN-01-02-01-040-001-note-authoring.md) before preview. Resolve ambiguity manually. The local REF preview takes an explicit new or edit-by-ID choice and Markdown on stdin. It never searches.

- **New.** Take a heading, body and one approved Git citation. Derive title, unused ID and filename, kind and proposed status. Use the approved scope. Review tags and links manually.
- **Edit.** Replace only the confirmed REF body. Preserve its path and header byte for byte, including citations. Check decisions and links during review.

Reuse clap, the note parser, Git reads and range checks. Validate the candidate against the complete approved note set at a pinned commit. Check code against its own approved full commit and path. Return one unified diff on stdout. Leave the worktree and Git untouched. Keep MCP read-only.

## Acceptance

Replay [UN-01-02-01-310-001](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/01-notes/UN-01-02-01-310-001-single-note-authoring.md) in temporary copies. Require no diff on duplicate IDs, occupied destinations, missing, ambiguous or out-of-scope targets, empty bodies or invalid pins and ranges. Verify meaning, audience and citations manually against Git. Defer automatic owner selection, backlink indexing and other categories.
