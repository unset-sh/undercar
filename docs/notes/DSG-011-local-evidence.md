---
id: DSG-011
kind: design
title: How does one diagnostic become context?
status: proposed
scope: unset-sh/undercar
tags: [evidence, retrieval]
related: [EVAL-030]
---

# How does one diagnostic become context?

The optional [local CLI](../../README.md#inspect-one-clippy-warning) accepts a trusted Cargo JSON stream. The [Clippy adapter](../../src/evidence/clippy.rs) checks one primary warning against a Git line. Only a successful build with an unambiguous match qualifies. Keep source text, raw messages and logs out of SQLite.

The [Protobuf schema](../../src/evidence/record.rs) assigns a UUIDv7 to a finding and each embedded target. Follow one hop to the source, declared component and declared test. Resolve the test name from Git at read time. All three links inherit the finding's scope, pin and verification time. Review relevance manually.

The pilot reserves information code 232 for diagnostic investigation. The caller supplies the product and three component levels. Sequence numbers run from 001 to 999 per product and database. The wider classification registry remains open.

Within this single-rule pilot, project, repository, commit and source location identify a match. Replays reuse the record. Correct metadata with `--supersede REV` after review. SQLite appends a revision under the same UUID and keeps history. A new pin needs fresh evidence. Never carry line numbers across commits.

See [EVAL-030](../evaluations/EVAL-030-local-evidence.md) for limits.
