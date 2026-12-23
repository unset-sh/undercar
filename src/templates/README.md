# Writing one note

Proposed authoring reference for Undercar. Keep existing ADR, OpenSpec and repository formats. If a source already answers the question, link it or update it in place. For a new note, choose a component and a type from [CODES.md](../../undercar/CODES.md) and run `undercar new COMPONENT TYPE "Title"`. It writes the header, the file name and the headings of the [template](../../docs/design.md#document-categories-and-repository-routing) for that type. Templates are examples for authors and stay out of the project note index.

Keep associated CSV files beside the Markdown record. Use its code plus a role, such as `UN-02-00-00-320-005-questions.csv` and `UN-02-00-00-320-005-results.csv`. Link them from the record, which owns the method, conclusions and limitations. Read the files only when the task needs the data and access is approved.

## Shared header

[The naming standard](../../undercar/00-common/UN-00-01-00-230-001-naming-standard.md) explains the two names. Give the note a searchable title, a document status and an applicable scope. The file name is the code plus a short topic. Example placeholders must be replaced or omitted before review.

```yaml
---
id: "<UUIDv7, never changed>"
ata: "<code, such as UN-02-04-01-040-002>"
title: "<one focused question>"
status: proposed
scope: "<owner/repository or narrower scope>"
tags: ["<existing topic>"]
sources:
  - id: S1
    url: "<canonical source URL>"
    revision: "<reviewed release or full commit>"
also: ["<another component, such as 04-01-01>"]
related: ["<code of a note>"]
---
```

- Use `proposed`, `current`, `historical` or `superseded` for document status. Keep decisions, implementation and observed verification separate. Preserve both names when editing. Use `undercar move` to file a note elsewhere. It records the earlier code under `was`.
- Omit unused fields. Tags aid discovery. Add `related` only for supported associations. Use [finding metadata](../../docs/design.md#lightweight-records-and-retrieval) for scoped findings and [explicit links](../../docs/design.md#explicit-record-links) for reviewed finding-level supersession.
- Put references in the header. Research requires at least one inspected source. For other notes cite claims that depend on external facts, code or observations. Both `sources` and `code_refs` accept an optional `id`. Keep IDs stable and unique across both lists within a note. Cite `id: S1` as `[S1]` beside the claim. For unversioned pages give `accessed_at: "YYYY-MM-DD"` with the actual date instead of guessing a revision. Identify compatibility gaps.
- For code, cite the exact file and inclusive lines at a full commit. Existing [code_refs](../../docs/design.md#code-references-at-an-exact-revision) can carry the same evidence without a second copy in `sources`. Manually check the cited text against Git. Identify uncommitted evidence separately. Leave the note's own path, hash and commit to the index.

Write the answer first. Keep essential exceptions nearby. Use the template headings where helpful and remove prompts. Around 1,500 characters including YAML and citations, check whether a second independently useful subject deserves its own note. Review the entire raw file for its audience, including URLs and links.

## Relationship labels

The optional `relations` mapping labels existing links. During review, check that every key in `relations` appears in `related`. A missing target makes the label invalid and never creates a link. Read each label from this note toward its target. For example, a design note could contain this header fragment.

```yaml
related: [UN-02-04-01-210-001, UN-00-04-00-220-001, UN-04-01-01-330-001]
relations:
  UN-00-04-00-220-001: constrained-by
  UN-04-01-01-330-001: informed-by
```

| Label | Meaning | Example direction |
| --- | --- | --- |
| `informed-by` | A source helped shape the choice | decision → research |
| `constrained-by` | A condition limits the solution | design → invariant |
| `implements` | Cited code realizes a requirement | code reference → specification |
| `checks` | A scenario tests a condition | test scenario → invariant or specification |
| `supports` | An observation gives evidence for a claim | evidence → finding |

Use a plain association when a label adds little. Choose at most one label per target. Qualify partial support in the body. A scenario can check a requirement even when no run has passed. Labels confer no approval, verification or access. Flag unknown labels for review. Never expand retrieval through labels, implied inverses or shared sources. The one-hop limit and existing supersession rules stand.

## Automatic shared-source discovery

During [proposed ingestion](../../undercar/03-collection/UN-03-02-01-040-001-relationship-discovery.md), index eligible header citations for candidate discovery. Recheck permissions and freshness at lookup. Match the same canonical document or repository and file path across notes, independent of local IDs. Normalize equivalent Git permalinks and structured code references to that identity. Preserve revision and passage separately.

- Same file, same pinned revision and overlapping lines give a precise shared passage. Different lines at that revision share a document only.
- Different revisions or unversioned pages give a weaker lead. Show the revisions or access dates for review. A common domain, project, tag or source ID alone gives no match.
- Check both notes and the source against current scope, status, access and expiry before revealing any candidate, count or citation. Drop stale matches when sources change. A match can flag a note for rechecking. It cannot establish agreement, copy evidence, write links or supersede anything.

For example, two notes citing lines 13–21 and 15–19 of the same installer revision share a passage even if one calls it S1 and the other S3. An author can inspect the overlap and propose a deliberate link in Git. No background model or automatic note edits are needed.
