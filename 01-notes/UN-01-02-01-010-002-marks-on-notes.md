---
id: 01a2a4f2-3970-77bf-ae24-c469c8a9b504
code: UN-01-02-01-010-002
title: "How does an agent say that a note is wrong or useless?"
status: current
by: "agent"
files: ["src/marks.rs"]
based_on: [UN-01-02-01-010-001]
---

# How does an agent say that a note is wrong or useless?

It runs `undercar mark NAME wrong "WHY"`, `useless` or `right`, and the next agent that is shown the note sees it. Correcting the note is better. A mark is for whoever noticed something and doesn't know the right answer, or has no time for it. The form is an agent's choice. The owner asked for a way that needs no new rules.

**Example:** `undercar mark UN-04-01-01-410-001 wrong "grep exits with 2 here, not 1"`

| Mark | What the next agent sees |
| --- | --- |
| `wrong` | The whole note, and below it the day and the reason, with the request to check first |
| `useless` | At that file, the note comes after others of its kind. Once two agents said so, only its title is left there |
| `right` | The day of the check. It ends earlier doubts |

- **It counts only for the words that it was made about.** Once someone changes the visible text, old marks are over by themselves, so nobody has to clean up. A new link, header or file name changes nothing.
- **A rule is never shortened or moved down.** An agent can say that it is wrong or useless, but only a person changes it.
- **One agent has one voice for each note.** Its later mark replaces the earlier one.
- **An agent can take back its own mark** with `undercar mark NAME withdraw`, with or without a reason. The file of the mark leaves the notes branch, so whoever gets the newest notes no longer sees it. An earlier mark that it replaced does not come back. The answer to each mark names this command. Nobody can withdraw the mark of another session, only answer a doubt with `right`.
- **Each mark is a small file in `marks/` of the notes branch,** with the ID of the note, the reason and the time. So agents never change the same file, and a mark is shared at once, without a pull request. It names no person and no session. The reason is as public as the notes. An agent hears that before it writes one, and a text that looks like a secret is refused.
- **Guides, skills and other files can be marked too,** a guide or skill by its name. No agent is shown these marks. `undercar log` lists all of them for whoever improves the notes, and `undercar check` names doubts about notes that a change touches.

**Not this:** a finding (410) says what is wrong with the program. A mark says what is wrong with a note.

The doubt also stands with the note in `undercar read`, `links` and `search`, and below the one line about findings. An agent that saw the note earlier hears of it [when a person writes again](../04-interfaces/UN-04-01-01-010-002-what-agents-see.md#what-changed-since-it-last-looked).

Agents often run commands side by side. So each `mark`, `save` and `sync` in one clone waits until the other is done, or one would undo the other's commit.

## How sure a note is

Behind each note, an agent sees whether a person or an agent wrote it and what stands behind it, such as `[by an agent, unchecked]` or `[by a person and an agent, approved, has tests]`. These are facts from the header, the branch and the tests, and no score, because an agent can't tell a guess from a fact. No name is shown, only the role. `approved` means that the text is on `undercar/rules`, `has tests` that a test names its code, and `checked` that someone compared it with the code on that day, by `verified` in the header or a mark. `unchecked` appears only if none of these is true and no person stands behind it.

## Limits

- Nobody checks whether a mark is right. A wrong one costs the next agent a look.
- Without a session of a client, each call counts as another agent, and none of them can withdraw a mark. Nor can anyone withdraw a mark on a file that was renamed or deleted since, or on a note with a broken header.
- A withdrawn mark stays in the Git history of the notes. An agent that already saw it is not told.
- Any change of the visible text ends a doubt, also one that doesn't answer it.
- In a release build, a mark took 4 seconds in this repository, most of it for reading the notes before and after.
- No agent has used marks in real work yet.
