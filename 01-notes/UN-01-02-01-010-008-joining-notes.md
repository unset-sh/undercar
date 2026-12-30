---
id: 01a2c89e-5a07-76ae-9ea0-f4b3d8d02910
code: UN-01-02-01-010-008
title: "What happens when two agents change notes?"
status: current
by: agent
files: ["src/branch.rs#join", "src/branch.rs#renumber", "src/branch.rs#join_rules"]
based_on: [UN-01-02-01-010-001]
---

# What happens when two agents change notes?

- **The first task or tool call of a session fetches the notes,** for at most 10 seconds. A person's message after a pause of 10 minutes does the same. If they cannot be fetched, it says how old they are. If there are none, it warns that the rules are unknown, and `check` fails.
- **Two agents on one note:** changes to different lines are joined. For the same lines, the second one gets both texts and writes one. If both took the same number, the note that came second gets the next one.
- **A file can get another name or folder.** `save` knows the note by the `id` in its header. If someone else edited it under the old name, that edit goes along. A rule gets its new name only with a person's yes.
- **An edited rule is joined with what was approved since,** before it is proposed. Otherwise an old folder would undo another person's yes.
