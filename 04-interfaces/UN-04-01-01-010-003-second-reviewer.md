---
id: 01a2a198-96fb-752b-b9fd-b18af0b3b096
code: UN-04-01-01-010-003
was: [UN-04-01-01-040-004]
title: "How does a second agent review a change?"
status: current
by: agent
files: [src/review.rs]
based_on: [UN-04-01-01-010-002]
---

# How does a second agent review a change?

The agent that made the change starts one helper with a fresh view. The helper gets the task in the person's words and runs `undercar check --review`, which prints what it needs for the review. An agent proposed this on 23 December 2026. A person merged it, and the answer for the task (pull request 175), on the same day.

## Approach

`undercar check --review` compares the checkout with the main branch, or with `--since`. [review.rs](../../src/review.rs) prints:

- **How to see the change:** the `git diff` command and the changed files. The helper reads the change itself, so the page stays short.
- **What already looks wrong:** what [the check at the end](UN-04-01-01-010-002-what-agents-see.md) finds, such as a failing test of a rule, or a test or file that is gone.
- **Notes that a changed test leaves behind.** If a test that belongs to a note was rewritten or removed and the text of the note was not changed, the note is named. `undercar check --since` says the same to the author. It takes the text that the note had when the work started, because both versions have the notes of today. [A study](https://arxiv.org/abs/2612.40537) found that about 10% of its pairs of requirement and test contradicted each other. Whether naming the note helps here isn't known yet.
- **What is no longer defined** in the changed files, such as a function. Agents sometimes remove a feature to settle a complaint about it.
- **Rules and decisions** about the changed files, with the options that a decision rejected.
- **First the task alone:** one line for each thing that it asks for, done, partly or missing, with its place in the code. Then what the change does that nobody asked for. One list for everything hid a missing part behind small faults.
- **How to report the rest:** broken rules first, then other faults. Each has the place, what goes wrong and what must hold afterwards, but no fix. "Nothing found" is a good answer.
- **New code that only tests use** is a finding too. A test can pass although the program never gets there.
- **What the helper couldn't check,** in every review, so that nobody takes it for fine.
- **Which state was reviewed:** the last line names the commit, so a later change is visibly not reviewed. With uncommitted files it says that later edits don't show, so the author commits first.

It prints "No review is needed" if only documents changed. Undercar starts no helper and calls no model. The agent does one round, checks each finding and puts the lines about the task, the broken rules, what stayed unchecked and the commit in the pull request, with what came of the rest.

The helper isn't told what the author thinks of the change. The author passes on only the task.

## Why this form

- [A study of 17 designs with 7 models](https://arxiv.org/abs/2610.34577) found a separate reviewer worth 5.9 to 9.5 points on one set of tasks and 3.9 to 6.6 on another, at 1.00 to 1.25 times the cost. The best form had a fresh context, saw the task and the change, could run code and could not edit. One cheap model reviewed for all the others.
- [A study of 30 pull requests](https://arxiv.org/html/2611.29162) gave agents findings with a place and a goal, but no fix. A mid-sized model with findings then repaired more than the strongest model without them, at about a fifth of the cost. Without a check for removed code, removed features rose from 9 to 65 of 375 runs. The author's company sells such a checker.
- The two points about unused and unchecked code were proposed by an agent on 29 December 2026, after it read [Decepticon](https://github.com/BitterSecurity/Decepticon/tree/4a2fe170dc0569b2229fe95cee30b06531297c57). A finish check there is written and tested, but no agent in that repository is given it. Nothing measured yet shows that the points help.
- Four reviewers instead of one added 3.1 points for a third more cost in the first study. One is enough here.

## Tradeoffs

- No agent has used this yet, and no test shows that it helps in this repository.
- An agent can skip it. Nothing holds it back, because the hook can't see whether a review was good.
- A name that was only renamed is listed as no longer defined. In 148 past changes of three repositories, that list appeared in 9.
- A list ends after 8 lines, and the list of files after 40. The page says how many are missing.
- The tests of touched rules run first, which can take minutes if they have to be built.
