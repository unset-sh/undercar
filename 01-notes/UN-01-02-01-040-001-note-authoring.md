---
id: 01a28d6c-3280-7fcf-97fe-c3817907971a
code: UN-01-02-01-040-001
title: "How can an author write one Markdown note?"
status: archived
archived: {from: proposed, reason: "`undercar new`, `check` and `save` do this now"}
by: agent
based_on: [UN-04-01-01-040-001]
---

# How can an author write one Markdown note?

After the [read-only pilot](../04-interfaces/UN-04-01-01-040-001-local-mcp.md), evaluate two local actions. The author supplies a heading, one idea and any supporting sources. Markdown in Git stays authoritative.

1. `write` searches approved IDs, titles and terms before drafting. Update a confirmed owner in place. Show ambiguous matches. For a new note, suggest a category and use its [template](../templates). Generate the filename, unused ID, title, kind, approved scope and proposed status. Preserve existing IDs, links and decisions on edits.
2. `check` validates the proposed snapshot for ID collisions, required fields, permitted links, source pins and ranges. Resolve selected Git sources to full commits only when unambiguous. Flag dirty or stale evidence. Verify meaning and audience manually against Git.

Suggest existing tags and related IDs for review. Never infer approval, typed relationships or supersession. Return a local diff for normal review. No automatic commits, publishing or neighbor edits.

After merge, derive backlinks, paths, hashes and note revisions from Git. Rebuild the index from reviewed files. Keep manual Markdown editing available.
