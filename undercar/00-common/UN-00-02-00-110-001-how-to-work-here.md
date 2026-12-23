---
id: 01a29fac-8bab-71b5-83a6-aff9474c102e
ata: UN-00-02-00-110-001
title: "How does an agent work in this repository, step by step?"
status: current
scope: unset-sh/undercar
related: [UN-00-01-00-230-001, UN-00-03-00-110-001, UN-00-04-00-220-001]
---

# How does an agent work in this repository, step by step?

Follow these steps for any change. [AGENTS.md](../../AGENTS.md) holds the binding rules, and this note shows the order of work.

1. **Read the list.** [CODES.md](../CODES.md) shows which topics exist and what belongs in each.
2. **Look for what is known.** Run `undercar links PATH` for each file you will change, or `PATH#function` for one function. Read the notes it lists. A citation labeled `changed` or `gone` describes old code, so check the file itself. Search `undercar/` for the component's code, such as `UN-02-03-01`, to find notes that cite nothing.
3. **Start with a design note** if the change adds or alters behavior. Run `undercar new 02-03-01 design "Title as a question"`. If a note already answers the question, update that note instead.
4. **Make the change**, with tests.
5. **Update the notes it affects** in the same pull request. Cite code with `--cite PATH:START-END`, `--cite PATH#function` or a link to a full commit. Run `undercar check --since origin/main` to find notes that your change made out of date. Mark a replaced note `superseded` and link its successor. Use `undercar archive` for one that nothing replaces.
6. **Prove it.** Run the checks in [the build note](UN-00-03-00-110-001-build-and-test.md).
7. **Open a draft pull request.** Put test plans and results in its text and not in a note. If they lead to a decision, write that in a note and link the pull request. A person reviews and merges it.

## Stop and ask

Ask before changing shared guidance, adding a service or dependency on the network, or anything in [the list of things Undercar never does](UN-00-04-00-220-001-limits.md).

## If two agents work at once

Use one worktree each. `undercar new` sees the notes in other worktrees and picks a free number. Separate clones cannot see each other, so run the tests again after a merge. They report two notes with the same code.
