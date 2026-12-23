---
id: 01a2a51b-650a-721d-8119-7fed2ec906b0
code: UN-04-01-01-010-006
title: "How do open questions reach a person?"
status: current
by: "agent"
files: ["src/interview.rs"]
based_on: [UN-04-01-01-010-002]
---

# How do open questions reach a person?

An agent that had to guess saves a note of the type `question` (540). Agents see it at its files as "not decided yet", and `undercar interview` brings it to a person. The owner asked for this on 23 December 2026: "undercar interview could build a list of things that have not been decided yet".

**Example:** an agent doesn't know whether an old folder may go. It guesses, and saves the question with the folder's files. The next agent there sees that this is open. Later a person runs `undercar interview` in a terminal, reads what is known, the options and a suggestion, and answers "yes".

- **A type and not a status,** because the type of a note says whether it needs a person's merge. A question decides nothing, so it is shared at once.
- **It has a place of its own at a file,** at most two, or a file with many rules would hide it.
- **What most work waits for comes first.** That is counted from `based_on` in other notes and from "Waits for this". Questions that wait for each other are asked too, because nothing else would free them.
- **An answer is not a decision yet.** It stands in the question until an agent writes it into the note that covers it, or into a new decision, and archives the question with `--replaced-by`. A rule or decision then needs a yes as always.
- **"Not now"** lets a question rest for 14 days. An agent that writes down an answer has to say who gave it.
- **The list also names doubts:** sentences in other notes that say something is not decided, and decisions whose cited lines changed or whose basis was archived. It finds set phrases only, so it misses doubts in other words.

The talk itself is led by the skill `interview`, which prints the list when it is read. Undercar never asks by itself.

**Not this:** a finding, which says how something is, or a handoff, which says what is left to do.
