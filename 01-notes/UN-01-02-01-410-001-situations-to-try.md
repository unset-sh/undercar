---
id: 01a2a5e7-88ec-7422-8824-d5de7014100a
code: UN-01-02-01-410-001
title: "Did you try your change to saving while someone else saves, and with a broken header?"
status: current
by: agent
files: [src/branch.rs, src/branch/claim.rs, src/branch/later.rs, src/branch/reasons.rs, src/marks.rs, src/since.rs]
---

# Did you try your change to saving while someone else saves, and with a broken header?

Three reviews of changes to how notes are saved found 18 faults, and most came from a situation that nobody had tried. Before you call such a change done, try the ones that it can meet:

- **Two calls at the same moment,** in one checkout and in two clones. Each must keep what the other saved.
- **Someone else saved first,** the same note or another one. Their text must arrive, and the agent must hear of it.
- **An edit that nobody chose to save** lies beside yours. It must stay unsaved, also after others' changes are joined into it.
- **Someone saves between your fetch and your push.** Put a `git` of your own first in `PATH` that runs their save just before the first push, as `meanwhile` in `tests/claim.rs` does. A text that was read before the loop then overwrites theirs, also after they gave the file another name.
- **Two agents without the network change the same line,** and both sync later. Try it with a draft, a renamed note and a task that the other one finished. Changing nothing until the server answers was simpler than joining both.
- **No network,** then a number that someone else took in the meantime.
- **A header that can't be read,** also because of conflict markers in it. The note must keep its number.
- **A rule on the branch for free notes,** or a free note that became a rule. The approved text must stay visible, and no version may vanish.
- **Archiving or renaming,** the last note of a folder and one that another note names under `files`.
- **A file that leaves the shared notes,** such as a mark that is taken back. Another folder still has it, unsaved copies are kept in Git, and a repair of the folder can bring it back. A draft at the same path must come back.
- **Someone changes or corrects a text that another machine has just shared or taken out,** saved or not. The correction must win over the first text, also if it only deletes a line.
- **The history of only one of the two branches was overwritten.** A command that needs the other one should go on.
- **A machine that has an older copy** does the same step again later. It must see that it is done, and not bring the old text back.
- **The process is killed while the server is slow.** Whatever was taken out of the folder for that moment has to be in Git under a name that somebody looks for. Better is not to touch the folder before the push is through.
- **A commit in the notes folder that holds a rule,** made with Git alone and not sent yet. Each new way of sending has to take the rule out first, as `part_rules` does.
- **A text that must be refused, with a line break in it.** In the JSON of a mark the break is written as `\n`, so a word after it begins with an `n` and a search for that word finds nothing. Check the words as they were typed too, and see that a refused mark leaves no file, because the next save would send it.

**Seen with:** the reviews before [pull request 167](https://github.com/unset-sh/undercar/pull/167), [173](https://github.com/unset-sh/undercar/pull/173) and [189](https://github.com/unset-sh/undercar/pull/189), on 23 December 2026, and [277](https://github.com/unset-sh/undercar/pull/277) and [the one for waiting notes](https://github.com/unset-sh/undercar/pull/278) on 30 December. All these faults were repaired, most of them with a test in `tests/branch.rs` or `tests/feedback.rs`.

**Fix:** none needed. Add a situation when a review finds a new one.
