---
id: 01a29f19-bd90-7dd1-8e6b-10cca41ca224
ata: UN-03-02-01-040-002
title: What should the first local ingestion pass collect?
scope: unset-sh/undercar
tags: [ingestion, navigation]
status: current
related: [UN-03-02-01-040-001, UN-03-02-01-310-001]
---

# What should the first local ingestion pass collect?

Read the whole checkout for every call and keep nothing on disk. That took about 0.03 seconds in this repository and 2 seconds for the 13,000 files of Backstage, so a stored index would add ways to be out of date without a gain.

1. **Files.** Start from the commit, then apply uncommitted, new and deleted files. Leave out what Git ignores. Leave out new files named like a secret and count them. Say how many files were not read, and why.
2. **Links.** [Find them](UN-03-02-01-040-001-relationship-discovery.md) per file, from its own text only.
3. **Labels.** Compare the lines a citation pins with the files as they are now.

| Label | Meaning | What to do |
| --- | --- | --- |
| exact | The same text is at the same lines | Nothing |
| moved | The same text is at exactly one other place | `undercar repin` |
| changed | The text is gone, or it now appears twice | Read both, then fix the note |
| gone | The file and its text are gone | Fix the note or mark it historical |
| unverified | The commit or repository is not here | Look elsewhere before relying on it |

Text counts as moved to another file only if that file is of the same kind and the text holds at least eight letters or digits. A note that quotes code is not the code's new home, and a lone bracket proves nothing.

`undercar check` fails only for broken names and links. A changed citation needs a reader, so it is reported and stops nothing.

Links are read from Markdown and CSV. Other files count only when they name a note's code. Calls between functions are Serena's work.
