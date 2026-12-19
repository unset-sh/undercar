---
id: TEST-011
kind: test-scenario
title: Can a shared code citation suggest a tag and link for review?
status: proposed
scope: unset-sh/undercar
tags: [authoring, code-search]
related: [DSG-006, TEST-007, TEST-010, EVAL-029]
relations:
  EVAL-029: informed-by
---

# Can a shared code citation suggest a tag and link for review?

For new REFs only, after owner selection, automatically reuse [reverse lookup](TEST-007-code-annotations.md) separately from preview. Match approved repository, code commit, path and overlapping lines. Filter current notes and their links for visibility first. For one unambiguous match, show its ID, its tag if the pinned header has exactly one valid tag, and the matching Git range. With multiple tags, suggest only the ID. Abstain on incomplete results.

## Expected result

Use the notes and code pins from TEST-007. Verify manually against Git.

- `src/main.rs:42` suggests REF-001 and `code-search`.
- Lines 52–55 overlap two notes. Suggest neither. Withhold denied evidence entirely.
- The [TEST-010](TEST-010-ref-draft-links.md) draft at its different code pin gets no suggestion.

Show suggestions outside the patch. Without approval, omit both. Only pass `--tag` or `--related` for values the author explicitly approves. Replay all four TEST-010 choices and recheck visibility at preview. Ask again if the draft or pins change. No neighbor edits, inferred relationships, ranking or writes.
