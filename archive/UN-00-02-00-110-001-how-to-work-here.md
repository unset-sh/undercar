---
id: 01a29fac-8bab-71b5-83a6-aff9474c102e
code: UN-00-02-00-110-001
title: "How does an agent work in this repository, step by step?"
status: archived
archived: {from: current, reason: "It contradicted the guide start, which says that notes appear by themselves, and told agents to change notes in the pull request of the code, although notes have branches of their own. AGENTS.md, the guides start and git, and the build note hold what is still true."}
by: agent
files: [AGENTS.md]
---

# How does an agent work in this repository, step by step?

Follow these steps for any change. [AGENTS.md](../../AGENTS.md) holds the binding rules, and this note shows the order of work.

1. **Read the list.** [CODES.md](../CODES.md) shows which topics exist and what belongs in each.
2. **Look for what is known.** Run `undercar links PATH` for each file you will change, or `PATH#function` for one function. Read the notes it lists. A citation labeled `changed` or `gone` describes old code, so check the file itself. Search `undercar/` for the component's code, such as `UN-02-03-01`, to find notes that name no file. [The naming standard](../00-common/UN-00-01-00-230-001-naming-standard.md) explains codes and headers.
3. **Start with a design note** if the change adds or alters behavior. Run `undercar new 02-03-01 design "Title as a question" --name two-to-four-words`. If a note already answers the question, update that note instead.
4. **Make the change**, with tests.
5. **Update the notes it affects** in the same pull request. Name the code that a note is about under `files`, and cite exact lines with a link to a full commit. Run `undercar check --since origin/main` to find notes that your change made out of date. If the answer to a question changed, edit its note. Use `undercar archive` for a note that no longer matters, with `--replaced-by CODE` if another one took it over.
6. **Prove it.** Run the checks in [the build note](../00-common/UN-00-03-00-110-001-build-and-test.md).
7. **Open a draft pull request.** Put test plans and results in its text and not in a note. If they lead to a decision, write that in a note and link the pull request. A person reviews and merges it.

## Stop and ask

Ask before adding a service or dependency on the network, or anything in [the list of things Undercar never does](../00-common/UN-00-04-00-220-001-limits.md).

## If two agents work at once

Use one worktree each. `undercar new` sees the notes in other worktrees and picks a free number. Separate clones cannot see each other, so run the tests again after a merge. They report two notes with the same code.
