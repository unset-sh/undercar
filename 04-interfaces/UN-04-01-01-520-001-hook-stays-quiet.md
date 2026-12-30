---
id: 01a2a027-a86e-70af-942e-7edf2800c443
code: UN-04-01-01-520-001
title: "Why does the hook show so little, and almost nothing at the end?"
status: current
by: [owner, agent]
files: [src/hook.rs, src/remind.rs, src/finish.rs, src/computer.rs, src/work.rs, src/tasks.rs]
checked_by: [tests/hook.rs, tests/finish.rs]
based_on: [UN-04-01-01-010-002]
---

# Why does the hook show so little, and almost nothing at the end?

**A person decided on 22 December 2026 that [the hook](../../src/hook.rs) shows only rules, decisions and planned work, each once per session, and says nothing when an agent finishes.** CI checks the rest.

**On 23 December an agent proposed one exception, which takes effect when a person merges it:** the hook holds an agent back once if a test that names a touched rule does not pass. That is a fact which the agent can repair. The warning of the earlier hook was a guess.

**On the same day the owner agreed to a second addition:** [what others changed at the same time](UN-04-01-01-010-002-what-agents-see.md), when a file is opened and, for conflicts with the main branch, at the end. 7 of the 20 merges until then had conflicts, mostly in this hook and in `src/setup.rs`. Other causes of lost time were rare in 48 sessions: no command failed more than twice in a row, and agents had already shortened the output of 102 of 103 build and test commands. So the hook warns of no loops and shortens no output.

**On the same day the owner agreed to a third addition:** one line that names the newest finding about a file. A finding was saved on a trial copy, and the next agent that opened the file heard only that no rule, decision or planned work is about it. The line shows the title and how to open the note, not what it says, because a finding can be out of date and the sessions below show that more text gets in the way. No agent has used it yet.

**On the same day an agent proposed a fourth addition, which takes effect when a person merges it:** the first part of the code guide, once, when an agent first opens a file with code, and one line at the first task that names the kinds of task for `undercar skill`. The owner had asked to put the key points of Ponytail to use. In the first shared logs, two sessions ran a program with guides, both got the Git guide by itself, and neither opened the code guide, which was only named. That is little evidence, so the log records each time that the guide is shown.

**On the same day an agent proposed a fifth addition, which takes effect when a person merges it:** a guide with the header `at: task` appears once, with the first task. The only general one is `start`, with at most 300 words on how to work with the notes. This text is not new to an agent. It stood in `AGENTS.md`, which had 1,097 words here and now has 302, and the owner had asked to move it into `undercar/`. `AGENTS.md` asks for one call, `undercar guide start`, only where that text did not appear. After the client shortens its history, the hook names the guide again. No session has shown yet whether agents follow the text there as well as they did in `AGENTS.md`.

**A sixth addition takes effect when a person merges it:** what changed since the agent last looked, only among what it saw, and with each note how sure it is and any doubt that another agent left. The owner asked for these on 23 December 2026, with guidance and retrieval when needed instead of more rules. They replace the word `current`, stay silent without news, and add one line for each agent that says how to object. No agent has used them in real work yet.

**On the same day the owner agreed to a seventh addition:** one line that names the runbook of an opened file, and the newest attempt there that was tried and dropped. Two runbooks named `src/hook.rs`, and an agent that opened it saw neither. A search for almost the exact title of the one for starting Undercar listed it fifth. The line shows only titles, so a file gets at most one line more, and a second only if another agent doubts what it names. No agent has used it yet. An agent proposed to look at the log after 20 more sessions, and to take the line out again if agents rarely open what it names.

**On 24 December an agent proposed an eighth addition, which takes effect when a person merges it:** when an agent opens a file of code for the first time, the hook names its closest tests with their command, and once the runbook that shows how tests run. The owner had agreed to it the same day. One recorded agent spent 10.5 of 11.6 minutes on two runs of all tests, and in three threads about 89 of 217 minutes went into builds and tests. The runbook that says which tests to run had appeared in none of 16 sessions. This is not the guess that was rejected below, because the file is known by then: where one test could be named for a known file, it was right in 100 of 135 cases. The line can still name too many tests. It shows a duration only if the runbook states one. It comes at the opening and not at the change, because three of three watched agents changed files with a script that also ran the tests in the same command. The minutes that later agents spend on tests have to show whether it helps.

**With it, what is about the file comes first,** and the guides for everyone come after it and are shorter. At four files of this repository, 380 to 530 of about 4,200 characters had been about the file.

**On the same day the owner asked for a ninth addition:** [a line when the computer is overloaded](UN-04-01-01-010-002-what-agents-see.md#an-overloaded-computer), because several agents on one computer start large test runs without knowing of each other. It is a fact and not a guess, it comes at most every 15 minutes, and it costs nothing while the load is low. It only advises. Holding a large run back in the hook was rejected: many start in the background or from a script, where the hook cannot recognise them, and a client ends a hook that waits too long. One agent followed the line in a trial. No agent has used it in real work yet.

**On the same day the owner asked for a tenth addition:** once in a session, when an agent commits a file that changed again after a helper had looked at it, one text asks to save the situation that broke the change. In 7 sessions agents saved one trap and no situation, although reviews in at least 4 of them had found some. The moment is the commit, because at the next task the details are gone, and at the end the text would take the place of the report. Applied to 23 logged working copies, it would have come in 20. It never holds an agent back, and stays silent once a finding was saved in the session. It misses a review that opened none of the changed files, and a fault that only a late test found, because the log could not tell such a failure from the ordinary ones while working. No agent has used it yet.

**With it the owner agreed to run a rule's tests at the end less often:** after they passed, they run again in the same session only if something changed that can matter to them. That is the rule, a file that it names, its tests, or any file that is neither code nor text for people. In 107 such runs, 19 would have been left out, 9 of 54 minutes. So a break in code that the rule does not name can pass here, and CI has to find it.

**On 24 December an agent proposed an eleventh addition, which takes effect when a person merges it:** the line about the runbook also names the note (010 or 030) that explains how the file works, again only by its title. Of 11 logged sessions that changed the hook, one had opened the note that describes it, and later agents had to repair that note several times. One agent that worked on slow notes was not told of the note that covers them, wrote down there what it had cost, and the next one would have missed that too. If several notes explain a file, the one about the fewest files is named. The log records each time it is shown, so that the line can go again if nobody opens what it names.

**On the same day an agent proposed a twelfth and a thirteenth addition, which take effect when a person merges them or lets an agent merge them:**

- [A line that the private list knows a place](UN-04-01-01-010-007-persons-machines.md), when the person's message names it, once a day in each session. The owner had asked for the list. Without the line an agent would have to guess that a word such as `homelab` stands in it.
- [The names of the project's secrets](UN-04-01-01-010-008-project-secrets.md) and how a command gets them, once with the first task, only where `secretspec.toml` exists. The owner had asked that agents can reuse secrets. An agent that hears of this only after it has searched `.env` files hears it too late.

Both are facts and cost nothing in a repository or on a computer without such a file. No agent has used them in real work yet.

**On the same day an agent proposed a fourteenth addition, which takes effect when a person merges it or lets an agent merge it:** once in a session, when an agent commits and at least 20 lines have changed since a helper looked at that code, one text asks for a second look at what changed since then. The command it gives can also show other changes from that time. In pull requests 143 to 231, a second look at the repairs of a review found new faults in at least 10 of 14 cases, and at least 13 more were finished without one. Riskier changes were probably the ones looked at twice. Applied to the logs of 29 sessions, a simpler form came in 14, and in 3 of them it was clearly not needed. Once is the limit, because each look can lead to a next repair. No agent has used it yet.

**On the same day the owner agreed to another addition:** [how the person wants agents to work](UN-04-01-01-010-002-what-agents-see.md#how-the-person-wants-agents-to-work), from a private file of their own. No repository can say these things, so an agent guesses or asks. Each part comes only at its moment, and nothing comes without the file. It is guidance: holding a command back was rejected, because the clients have their own permissions for that. No agent has used it in real work yet.

**On the same day the owner agreed to one more addition:** [the need behind a branch](UN-04-01-01-010-002-what-agents-see.md#the-need-behind-a-branch), once for each agent on that branch, and one request to write it down where work goes on without it. The owner had asked for records of the need behind requests, so that agents are guided better and time and tokens are saved. In 72 requests of another project, 16 had been misread, and not knowing what a good result looks like had cost most. That is one reader's judgment. The request exists because agents had written only one task and no handoff by themselves. In six finished branches a record at the start would have prevented no detour, so it stays only if it helps on the next ten.

**On 30 December 2026 the owner agreed to another addition:** with the first task, an agent whose branch has no task hears of up to 5 tasks that other branches have, the last one taken first, and is asked to tell the person if one is the same work. In a trial, two agents started the same task and both were told that it was theirs. [Starting one now refuses the second](UN-04-01-01-010-009-open-tasks.md), but only for whoever knows that the task exists. The text calls itself information, because the titles come from others. No agent has used it yet. After about 20 more pull requests, count in the log how often it came and how often an agent then reported the same work. If it never helped, take it out.

**On the same day the owner agreed to one more addition:** [rules and situations that no changed test covers](UN-04-01-01-010-002-what-agents-see.md#rules-that-no-test-covered), just before a commit, each once and at most 2 of a kind. In a comparison of four tasks with and without this program, all agents had read the rule against leaving something out silently, and all broke it in the same command, in an output that they added later. A rule at the start comes before the agent knows what its change will do. The text holds nothing back. No agent has used it yet. After about 20 more pull requests, look in the log how often it came and whether tests were added after it. If it never helped, take it out.

**On the same day the owner asked for one more addition:** [the writing guide](UN-04-01-01-010-004-task-guides.md), once with the first task, about 120 words that ask for the main point first, then its reasons, then their details. It appears by itself because no hook can see that an agent is about to write to a person, and few agents open a guide that is only named. A repository or a person can replace it or switch it off. No agent has used it yet.

[Eight sessions with agents](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/05-evaluation/UN-05-01-01-320-002-did-8-agent-sessions-hook.md) used a hook that said more. It did not help, and most of what it showed was in the way:

- It showed 38 notes, 10 of them repeats, and most had nothing to do with the task. Applied to the same sessions, the present rules leave 7.
- Its only warning at the end was a false alarm about files that usually change together. The agent answered it, and that answer replaced its report.

[The first 16 sessions](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/undercar/05-evaluation/UN-05-01-01-320-001-did-first-16-agent-sessions.md) had already shown no gain from the calls. So the hook has not been shown to help either, and it stays only if a fair test in another repository shows that.

## A little text at the start

**A person asked on 23 December 2026 for a short list that arrives with the task, so that an agent does not have to run tools for it.** An agent then proposed to say only what is certain. This takes effect when a person merges it. Agents had called Undercar often because `AGENTS.md` told them to, also where there were no notes. So `AGENTS.md` asks for no other call in an ordinary change, and the start guide says that rules come by themselves.

**Instead of:**

- **The likely file:** right in 169 of 400 past changes, and in 245 if three were named.
- **The likely test at the start of a task:** right in 62 of 229 fixes when the file had to be guessed too.
- **A similar earlier change:** right in 113 of 400.
- **A helper to reuse:** right in none of 24.

No test with agents has shown yet that the text at the start helps.

## Consequences

- What a description of code says never appears by itself, because it is wrong as soon as the code changes. Only the title of one does. `undercar links` lists all.
- A rule reaches an agent only through a link to the files that it governs. A rule about everything belongs in `AGENTS.md`.
- An agent learns that it made a note untrue only from `undercar check` or from CI.
- Whatever is not surely wrong, such as an edited test, goes to the reviewer with `undercar check --summary` and not to the agent. In 75 real changes of three repositories, an earlier test failed on the new code in 12, although the change was right.
- The code that found files which change together is gone. [The last version](https://github.com/unset-sh/undercar/blob/85a866aec4dba7a5638afba5c38fc345aaf15f9a/src/hook.rs) has it as `left_out`.
