---
id: 01a2c8a4-1628-715e-b9f4-0414b4eaf378
code: UN-01-02-01-010-009
title: "What does Undercar refuse to save or push, and what does it keep safe?"
status: current
by: "agent"
files: ["src/branch.rs#refuse", "src/branch.rs#guard", "src/branch.rs#keep"]
based_on: [UN-01-02-01-010-001]
---

# What does Undercar refuse to save or push, and what does it keep safe?

- **`save` refuses** a text that looks like a secret, also in an earlier commit that would be sent along, a link that leads nowhere, a deleted note, and a rule that changed into a free type.
- **A push that goes around this is stopped.** `sync` puts a Git hook in the clone, which refuses a push that changes or deletes `undercar/notes`, `undercar/rules` or `undercar/logs`, and says what to run instead. It also works for agents that Undercar cannot reach otherwise, and `undercar remove` takes it away. The owner wants agents to follow the system, not high security: `git push --no-verify` and GitHub's own interface get through, and there the protection on the server helps. Pushes to other servers, such as a backup, are not its business. A clone that already has a hook before a push, or keeps its hooks elsewhere, stays as it is. A tool that wants this place later, such as Git LFS, asks to delete the hook first, and `sync` then leaves the new one alone.
- **Before a command with `git`, `rm` or `mv`,** the hook keeps edits that are not saved, because Git deletes an ignored folder without a question. `undercar status` names them.
