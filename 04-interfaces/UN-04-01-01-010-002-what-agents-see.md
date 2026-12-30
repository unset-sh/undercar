---
id: 01a2a007-9776-7351-99a3-8edd68f3c9d8
code: UN-04-01-01-010-002
was: [UN-04-01-01-040-003]
title: "What does an agent see without asking?"
status: current
by: agent
files: [src/hook.rs, src/remind.rs, src/since.rs, src/others.rs, src/computer.rs, src/related.rs, src/ran.rs, src/built.rs, src/work.rs, src/need.rs, src/plan.rs]
based_on: [UN-04-01-01-010-001, UN-04-02-01-010-001, UN-01-02-01-010-002]
---

# What does an agent see without asking?

What an earlier agent left unfinished, the rules and requirements that its task names, and the rules, decisions and planned work about a file when it first opens that file. The agent calls nothing for this. Everything it sees is certain, because it cannot tell a guess from a fact. [This decision](UN-04-01-01-520-001-hook-stays-quiet.md) gives the reasons.

## Approach

`undercar init` adds a hook to `.claude/settings.json` and `.codex/hooks.json`. It runs `undercar hook` at the moments below, which reads the client's JSON and answers in JSON.

| Moment | What the agent sees |
| --- | --- |
| A person gives the first task | Up to 2 open handoffs from the last 30 days, each with its first sentences, what `Did not work`, and how many commits the main branch got since in files that it names. Then a line that says how many rules and decisions about files there are, and that they appear by themselves. If the branch has no task, also how many [open tasks](UN-04-01-01-010-009-open-tasks.md) can start, and up to 5 that other branches have. An agent that gets Undercar only after its task, as in a cloud session that builds it first, hears this line about tasks with its own first tool |
| A task names a file or a note | Up to 3 rules, decisions or tasks for each of up to 3 files, and up to 3 named notes. For each file also the lines about its runbook, findings and tests, as below. Last, what a named task (type 120) still has to meet, from its list under `**Done when:**`, and who has it or how to start it |
| A person writes again and something changed | [What changed since](#what-changed-since-it-last-looked) among the files and notes that the agent saw |
| The first task or tool on a branch, also after a change of branch | [The need behind the branch](#the-need-behind-a-branch), if somebody wrote it down |
| Once in each project, at the first task or before the first tool that is not `Read` | [How the person wants agents to work](#how-the-person-wants-agents-to-work), if they wrote it down |
| Before a file is read or changed | Up to 3 notes that name the file under `files`, best first, each with [how sure it is](../01-notes/UN-01-02-01-010-002-marks-on-notes.md#how-sure-a-note-is), its title and first sentences, any doubt that another agent left, and the options that a decision rejected (`**Instead of:**`). Then one line with [its runbook and what was dropped there](#its-runbook-and-what-was-dropped-there). Then one line with the number of findings about the file, the title of the newest and how to open it. For code, then [its closest tests](#its-closest-tests). Then the newest change of the file that was taken back within 12 months. For code without any of these notes, one line that says so. Last, whether the file is newer on the main branch, and up to 2 other branches that changed it |
| Before a command that a guide names, such as `git add` | [The guide](UN-04-01-01-010-004-task-guides.md) for that kind of task, once. Guides that no command or file brings up are named with the first task |
| Before `git commit`, after a review led to repairs | [A text that asks for the lesson](#the-lesson-after-a-review), once |
| Before `git commit`, after at least 20 lines of repairs | [A text that asks for a second look](#a-second-look-at-repairs), once |
| Before `git commit`, if rules about the changed files are untested | [Up to 2 rules and 2 lists of situations](#rules-that-no-test-covered), each once |
| Before a command or a file, while the computer is overloaded | [One line](#an-overloaded-computer) with the load, and how to let a large run wait |
| After a command | That it [ran no test, or used a built file that is out of date](#a-check-that-proves-nothing) |
| After the client shortened its history | Up to 5 rules that the agent saw, first those for files that it changed, what its task still has to meet, and the need behind the branch |
| `.undercar.toml` cannot be read | One warning, at whatever moment comes first, because no rule or note appears until it is repaired |
| The agent finishes | Nothing, unless a test that names a touched rule did not pass, or its commits conflict with the main branch |

- **Only what the code cannot show.** These are the types 120 (task), 210, 220 and 230 (rules), and 510 and 520 (decisions). Of a runbook (110), a finding (410), a concept (010) and a code note (030), only the title appears. `undercar links` lists the other notes about a file.
- **The best notes come first:** rules, then what no agent called useless here, then what is about few files, then what nobody doubts and whose code did not change, then the newest or last checked.
- **How to object is said once,** below the first notes that an agent sees.
- **Each note once per session**, however many of its files are opened. Calls that run at the same time wait for each other, so only one of them shows it. A test counts as a file of the rule that names it under `checked_by`. Opening the note itself counts too. A subagent sees it again, because it did not see what its parent saw.
- **Silent without news.** Archived and superseded notes bring up nothing. A repository without notes brings up only changes that were taken back.
- **A task names a file or note only by its path, its name or its code.** A name that fits two files names none. Undercar does not guess from other words: in 400 past changes of four repositories, the first guess for the right file was right in 42% and the test for it in 27%.
- **If the cited code has changed,** only the title of a decision or task appears, with "cites code that has changed since". A rule appears whole, because the change may be what breaks it. The mark comes on every way to a note: a file, a task, a shortened history, `undercar search` and what changed since. If the file with those lines is gone, or the citation cannot be checked here, it says that instead. Only a link to exact lines at a commit can bring the mark. A link to a whole file at a commit is a version kept on purpose, so nothing is said when that file is changed or removed.
- **"No revert" is said only if it is sure.** In a shallow clone, or if a change was taken back and returned, that part is missing.
- **A shell command counts too.** If it names a file that exists, such as `sed -n 1,20p src/lib.rs`, that file is being opened. Text after `<<` is data and is skipped.
- **It cannot block a tool call.** The answer never contains a permission decision. If `undercar` is not installed, the hook does nothing.
- **CI and `undercar check` report broken links and outdated notes**, not the hook.

## Its runbook and what was dropped there

`practice` in [hook.rs](../../src/hook.rs) writes one line about a file, such as:

```text
For src/pump.rs. Runbook: How do I try the pump? [by an agent, checked 2026-01-01] undercar read CODE. Tried before and dropped: Does a cache help? [by an agent, unchecked] undercar read CODE. Explained in: How does the pump start? [by an agent, unchecked] undercar read CODE
```

- **The runbook** (110) has to name the file under `files`. If several do, the one that names the fewest files comes first, then the one that was checked last. One that agents called useless here or doubted comes later.
- **What was dropped** is the newest finding (410) that names the file and has a reason under `**Dropped because:**`. An empty label from the template does not count. The line about findings then leaves it out, but still counts it.
- **What explains the file** is the concept (010) or code note (030) that names it under `files`, chosen like the runbook. Of 11 logged sessions that changed the hook, 10 never opened the note about it. Whether this line changes that is open.
- **Only titles,** with [how sure each note is](../01-notes/UN-01-02-01-010-002-marks-on-notes.md#how-sure-a-note-is). A doubt that another agent left comes below. A file gets this line once per session, also if a task named it before.

## Its closest tests

`testing` in [hook.rs](../../src/hook.rs) says how to try a change of a code file, such as:

```text
Tests closest to src/log.rs: cargo test --lib --bins --test log --test hook --test branch
CODE says: cargo test --locked --test log      # tests/log.rs, seconds
```

- **It comes when the file is opened,** once per session, and not at the change. Three watched agents all changed files with a shell script that also ran the tests, so at the change it would have been too late.
- **The second line** is the line of the runbook that names one of these tests, for example with how long it takes. Each test brings one line, once. If the agent did not see the runbook yet, its title comes first.
- **With Bun, the import in a test chooses the program,** `bun:test` or `vitest`, and `bun` in [related.rs](../../src/related.rs) the folder: that of the package whose `test` script runs Bun's tests or Vitest, or that has settings for them. If the script loads a file, sets a variable or allows more time, the command goes through the script. If that is not safe, only the names appear.
- **The command never says what a test needs first,** such as a database or a build. An agent considered such a line and left it out, because it would be needless in most runs.
- **In a repository with several Cargo packages** the command names the manifest of one package, such as `cargo test --manifest-path crates/tank/Cargo.toml --test level`, so it runs from the root. It takes the package of the file, or else that of the closest test, and names the tests of other packages after it. Features that a test needs come with it. A helper such as `tests/common/mod.rs`, and a file with data, is not named as a test. A file that may hold tests, because of an unknown attribute or macro, comes after the sure ones.
- **A path in a shell command can belong to another repository,** as after `cd` or `git -C`. Each path is looked up in the folder that the shell is in by then, and it brings no notes if the file there belongs to another repository. Another worktree of this repository keeps them. A folder that only the shell can work out, such as `cd "$(command)"`, stays unknown, and then the notes of this repository appear. The repository's own guide for Git still comes for a commit elsewhere.
- **A note that names more than 3 tests** does not decide which test is close.
- **Nothing appears** for a test, for a note, or if no test is known.
- **How good it is:** a right test was among the three for 93 of 112 past changes of this repository. No agent has been watched with it yet, so whether it saves time is not known.

## What changed since it last looked

An agent that goes on after a break works from what it read before. [since.rs](../../src/since.rs) remembers in the log which commits of the main branch, the notes and the approved rules the agent has seen. When a person writes and one of them has moved, the agent hears once, and only about what it saw:

- that the main branch took in the commits of its own branch
- up to 3 files that it opened and that the main branch changed since, without what its own branch has too
- up to 3 notes that it saw and that others changed or archived, new ones about files that it opened, and new doubts about a note that it saw. What it saved itself is no news until someone else changes it, but a person's yes to its rule is

If the last line of the log is more than 10 minutes old, the hook first fetches the notes and the branches at the same time. It waits at most 10 seconds for the notes and 5 for the branches. Otherwise it uses what is there, and the check takes 0.06 seconds. After a pause it took 1.4 seconds in a copy of this repository with the server on the same machine. A squash merge of its own branch is not recognised. Helpers hear nothing, because they start fresh. No agent has used this in real work yet.

## The lesson after a review

`lesson` in [hook.rs](../../src/hook.rs) asks to save the situation that broke a change: what the next agent should try, not how it was repaired. It names the findings about the changed files and the commands. It comes once per session, when the main agent runs `git commit` and a code file that a helper had opened after a change was changed again after the helper's last call. It holds nothing back.

- **Silent** once the session saved or wrote a finding, and with `finish = false`.
- **It misses** a reviewer that opened none of the changed files, such as after only `git diff`, a reviewer that wrote or changed a code file itself, a new file that was written only through a shell command, and a fault that only a late test found.
- **It comes without need** if a helper only read a file that an earlier, committed task of the session had changed, or changed a file with a script.

No agent has used it in real work yet.

## A second look at repairs

`second_look` in [hook.rs](../../src/hook.rs) asks for a second look when the agent commits at least 20 changed lines in code that a helper had looked at. It names the files and gives `undercar check --review --since COMMIT`. It comes once per session and holds nothing back, so repairs of repairs can't go round in circles.

- **Each file is compared with the last look at it.** `edited` in [others.rs](../../src/others.rs) counts the lines, without what merges and the main branch brought and without what was taken back.
- **A helper that opens one repaired file counts as having seen all of them,** because it may have read the others with `git diff`.
- **Silent** for work that was not committed when the helper opened it, with `--amend`, during a merge, after history was rewritten, and with `finish = false`. If Git fails, only this text is missing.
- **It comes without need** if the helper only searched, or if another branch than the main one brought the lines without a merge commit.

No agent has used it in real work yet.

## Rules that no test covered

`before_commit` in [remind.rs](../../src/remind.rs) names what the agent should look at once more before it commits: rules (220, 230) about files that the session changed and has not committed, and findings (410) with at least three points to try. The agent read them when it opened the first file, before it knew what its change would do.

- **Silent about a note** if one of its test files changed: a test that the note names under `checked_by`, or one that names the note.
- **Each note comes once for each agent,** also for helpers, because they can commit too. With more than 2 of a kind, the next commits bring the rest.
- **It holds nothing back,** and `finish = false` turns it off.
- **It cannot tell** whether a changed test covers what is new, and a test inside a source file does not count.

On the four changes that the comparison of 30 December 2026 had shown, it named the rule that all agents had broken and the two lists that would have shown other faults, and nothing else. No agent has used it in real work yet.

## When an agent finishes

A test belongs to a rule (210, 220 or 230) when it names the rule's code, in a comment above it or inside it. The note itself stores nothing, so test and code always move together. [finish.rs](../../src/finish.rs) finds the rules that the session touched: a changed file links to the rule or the rule links to it, or the rule or its test changed. [named.rs](../../src/named.rs) runs only their tests, for Rust, pytest, vitest, jest and `node --test`.

- **It holds the agent back** if such a test fails, is skipped, did not run, or if no test names the rule any more. Each rule is said once per session, and never twice in a row. Then the agent may finish and explain.
- **It stays silent** if everything passes, if no test names a touched rule, if no file changed since the last check, or if Undercar cannot tell what the test said. The log says which. A commit alone changes no file.
- **Tests that passed run again only if something changed that can matter to them:** the rule, a file that it names, its tests, or any file that is neither code nor text for people, such as settings and data. If a test did not pass, any change runs it again. So a break in code that the rule does not name can pass here, and CI has to find it.
- **It cannot see everything.** A change of files that Git ignores is not noticed.
- **Two minutes at most.** A test that takes longer counts as one that Undercar could not run.

`undercar check --summary` does the same for a whole branch and prints how its pull request should begin: Why, What changed, Look here, Checked and Not certain. The agent writes the first two. The rest is folded away, and a list there ends after 8 lines and says how many are missing. [page.rs](../../src/page.rs) writes the page.

- **Look here** links to the exact lines that need eyes: edited rules, weakened, removed or switched-off tests, deleted files, stored data, packages from outside, what runs by itself and the settings of checks.
- **Checked** says which new and changed tests failed on the old code and pass on the new. [proof.rs](../../src/proof.rs) runs both in a temporary copy. Only an assertion that failed counts, because the old code may lack what a test calls. A test that stopped earlier, such as at `expect` in Rust, is listed under Not certain with what it said, because that can be the bug. A test that passes on both is named under Not certain.
- **The copy keeps ordinary tests away from the real files:** they get their own home folder and a short list of variables, and no link or Git setting leads out. It is no locked room. A test that names a fixed place, or opens a connection itself, still reaches it. A test that needs a database, a key or installed JavaScript packages is listed as not tried.
- **`--reviewed COMMIT`** lists what changed after that review.

It ends with 0 if all is well, with 1 if a test failed, was skipped or is missing, and with 3 and "Not complete" if a test gave no clear answer. So a check that could not run never looks like a success. `undercar check --review` prints [a page for a second agent](UN-04-01-01-010-003-second-reviewer.md) instead.

Cargo names a test only by its module and program. If that fits no test or more than one, for example with `#[path]`, the answer counts as unclear instead of passed. Two cases still go wrong: `#[path]` that puts a file under the name of an existing one, and a test of the same name that a macro writes.

A test that passes does not show that it would notice a broken rule. In a trial with 26 rules that were broken on purpose, the named test noticed 18.

## What others changed

An agent hears that a file also changed elsewhere before it writes its own version, and not at the merge. [others.rs](../../src/others.rs) asks Git, so this works without GitHub.

- **When a file is opened,** once per session: "src/hook.rs also changed on the branch claude/start-brief, 16 minutes ago", with the subject of that commit and a command that shows the change. The command is left out if a name in it holds characters that a shell would act on. If the main branch has a newer version, the line says so first.
- **When the agent finishes,** Git merges its last commit with the main branch in memory. If files conflict, the agent is held back once for each of them. This happens only if the session made a commit. Uncommitted changes are not compared.
- **A quiet branch,** without a commit for more than 12 hours, is named once per session and not at every file. One line says that it may be dropped, and how to see all of its files, without a command for the single file. It comes up again after any new commit, and after the client shortened its history. Branches where work goes on come first.
- **Silent** for branches without a commit in the last 2 days, for changes that the agent's own work or the main branch already has, also after a squash, and for what its own branch once pushed.
- **The branches are fetched in the background,** at the start of a session and then at most every 10 minutes. Only after a pause does the agent [wait for them](#what-changed-since-it-last-looked). They go to `refs/undercar/heads/*`, because moving `origin/*` unseen would change what a rebase or `git push --force-with-lease` does.
- **`file_open = false` and `finish = false`** under `[hooks]` turn off the two moments, and both together the fetch.

It knows only what somebody pushed, as of the last fetch. A change that arrives after the file was opened is noticed only at the end, and only if it is on the main branch. In a shallow clone all of this is silent, because Git would fetch each branch there with its whole history. The check at the end is silent with a Git before 2.38. Asking Git adds about a quarter of a second to the first opening of a file, measured here with Git 2.43.

Replayed on the branches of this repository from 22 and 23 December 2026, 111 of 855 changed files would have brought up a line, and in 57 of them the two versions conflicted. That replay did not leave out closed or forgotten branches. In the logs of 22 to 24 December, 205 of 307 names were branches that nobody continued, all quiet for more than 12 hours. Every branch that was merged later had rested for less. With the line only once per session, 79 of the 205 would remain, because each helper hears it for itself, and all 102 names of work that went on. Whether agents act on the lines is not known.

## An overloaded computer

Several agents on one computer don't see each other's test runs. [computer.rs](../../src/computer.rs) compares the load of the last minute with the number of processor cores. If it is at least twice as high, the hook tells the agent to run only the tests for its change, and to put `undercar computer --wait;` in front of a large run.

- **Once for each agent,** and again after 15 minutes. It blocks nothing.
- **The line arrives with the result of the call,** and nothing reaches an agent while a command runs. So it helps with the next command, not with this one.
- **`undercar computer --wait; COMMAND`** ends once less than 75% of the processor and 95% of the memory is in use, or after 10 minutes. Those that wait go on one after the other. `undercar computer` alone shows load, processor, memory, disk and the busiest programs.
- **None of it goes into the log,** because the log can be public. A value that the system does not give is left out.
- **Silent on Windows,** which has no such load. A container that only reached its own processor limit is not noticed either.
- **What it brings:** six runs of the tests of date-fns took about 110 seconds in total on 4 cores, all at once or two at a time. Two at a time, a run ended after 74 seconds on average instead of 109. No test timed out in either case, so whether false time-outs become rarer is not known. One agent has been watched with it, under a pretended load, and it followed the line.

`file_open = false` under `[hooks]` turns the line off too.

## How the person wants agents to work

A person can write down in one private file, for all their projects, what agents may do alone, when work is finished and what the computer can take. [work.rs](../../src/work.rs) shows each part only at its moment:

| Moment | Part |
| --- | --- |
| Once in each project, and again after a shortened history | `never`, `ask`, `may`, and the numbers for helpers and heavy runs |
| The first `git commit`, `git push` or `gh pr create` | `finished` |
| With the line about an overloaded computer | `busy` and the numbers |

- **It gives no permission,** and says so each time. It never changes the settings of a client.
- **What allows goes first when something is wrong.** If a line can't be read, `may` is left out. If the text is too long, the last lists are cut, over all projects together.
- **A helper gets no `may`,** because the person talks to another agent. One that only uses `Read` gets nothing.
- **A project is known by its `origin` address,** never by a file in it, or a stranger's repository could claim what the person allows elsewhere.
- **None of it goes into the log,** not even the length of the text.
- **A cloud container has no such file,** because it stays on the person's computer.

`task = false` and `file_open = false` under `[hooks]` turn these off with the other lines of those moments.

## A check that proves nothing

A command can end well and still say nothing about a change. The hook looks at each shell command after it ran, and says one of two things, once per agent. It never blocks.

- **It ran no test,** or skipped every test. [ran.rs](../../src/ran.rs) knows the last lines of about 20 test programs. It speaks only if the command has exactly one test run, and everything beside it surely runs no tests. More known wordings did not make it safe: nearly all false alarms in three reviews came from a second run that said nothing, or said it in unknown words.
- **A built JavaScript or CSS file is out of date.** [built.rs](../../src/built.rs) compares a source with its copy inside the source map. The built file must be unknown to Git, and the source known. This also appears when an agent opens such a file.
- **Other generated files are left out,** because nothing dependable was found. A checkout gives files new times. The order of commits would have flagged 143 of 279 generated files in four public Go projects, almost surely wrongly.
- **Missed:** commands in the background, `make test` and other scripts of a project, and commands that fail in Claude Code, which calls this hook only after success.
- **Tried** on the output of 168 commands from about 20 public projects: 45 right warnings, 0 false, 8 missed. Whether agents act on it is not known.

`file_open = false` under `[hooks]` turns both off.

## Corrections

When a person corrects an agent, the agent offers to save it as guidance, and saves it after a yes. That is a note of the type guidance (530) with a list under `**Learned from:**`, one line for each time. [This decision](UN-04-01-01-520-003-corrections-become-guidance.md) says why it is not a rule.

- **The hook adds one line to it:** it is guidance and not a rule, and an agent whose situation differs does otherwise and says why.
- **Linked guidance comes with it:** up to 2 other pieces that link to it or that it links to, each with its title, first sentences and the words "In another situation". One link in either note is enough. They come in full once the agent opens a file of that situation.
- **It never holds an agent back,** because the check at the end looks only at rules. The page for a second reviewer says that leaving it for a stated reason is no fault.
- **`undercar log` lists it** with how often the same correction came. A second time means that the text did not help, and the person decides what to do with it.
- **`undercar check --summary` shows every new rule first,** so a correction cannot become a rule without a person seeing it.

## The need behind a branch

A task whose `scope` names a branch, as in `acme/shop@fix/login`, says why that branch exists: the need, when the result is good, and what must stay. `undercar new 00-00-00 task "Why ...?" --branch` makes it. An agent gets what stands above its first section, at most 1,000 bytes, and a reviewer gets it with `undercar check --review`.

- **Undercar asks for a missing one once in a session,** and only when work goes on: after a shortened history, or at the first task on a branch that already has commits of its own. A small change is never asked for one.
- **Before the merge it goes away again:** its need belongs in the pull request, and `undercar task done` puts the note away. Undercar does not ask again for that branch.
- **`undercar check` names one that was left,** if a merge commit names its branch, or if no remote has the branch. Commits alone cannot tell a merged branch from a new one, so a squash or a fast-forward is not named while the branch exists.

Whether it helps is not shown. In six finished branches, a record written at the start would have prevented no detour. It can help whoever goes on with the work. After ten more branches somebody should count, and take it out if it helped nobody.

## What is really left of a task

A list under `**Done when:**` can hold lines about the code, such as ``no text `oldQueue` in `src/**` `` or ``file `packages/db/**` ``. [plan.rs](../../src/plan.rs) compares them with the files, so a tick is no proof. An agent whose task names the note gets the lines that do not hold, each with the places that are left, and the number of those that do. Only `undercar task done` runs a test that the list names.

- **`undercar check` compares every current note with such lines,** here and on the main branch at the last fetch. So work that waits on a branch shows. It also asks the history whether a path to be gone was ever there. The hook does not, because that can take seconds.
- **`undercar check --since` names only what the change finished or undid,** measured from where it began.
- **It holds nothing back.** The notes are shared by all branches, so an older branch would fail for work that it never had.
- **It cannot tell** whether a word was misspelled, or whether the same logic came back under another name.

Eight decisions of another project were compared by hand in the same way: four things that they rule out were still in the code, and one of them had come in a day before the decision. No agent has used it in real work yet.

## Handoffs

A handoff is a note of type 140, written with `undercar new COMPONENT handoff TITLE`. It is a file in the repository, so an agent sees it only in a checkout that has it. `undercar archive` closes it. Its age is shown, because an old one may describe work that somebody finished.

What the hook has said is kept outside the repository, in [the log](UN-04-02-01-010-002-usage-log.md) in Undercar's own folder, for 90 days.

## Differences between the clients

| | Claude Code | Codex |
| --- | --- | --- |
| Reading a file | `Read`, `Bash` or Serena | `Bash` or Serena. It has no tool of its own for reading |
| Changing a file | `Edit`, `Write`, `Bash` or Serena | `apply_patch`, `Bash` or Serena |
| Before the hook runs | The folder has to be trusted. Version 2.1.356 also ignored it with `claude -p` in a folder nobody had trusted, although its documentation says otherwise | A person approves the hook once with `/hooks` |

This comes from [the documentation of Claude Code](https://code.claude.com/docs/en/hooks) and [the source of Codex](https://github.com/openai/codex/tree/acf9ff2/codex-rs/hooks), read on 22 December 2026.

## Tradeoffs

- Claude Code 2.1.356 and Codex 0.179.0 ran the hook and passed its text on, with a scripted stand-in for the model. `codex exec` skipped a hook that nobody had approved and gave no warning in the output that was checked. The Codex run used `--dangerously-bypass-hook-trust` in a throwaway copy.
- The first tool call of a session takes about 0.4 seconds in a debug build here, and a call that names no new file 0.03 seconds. With 13,000 files the first one takes about 2 seconds.
- In a cloud session that added the repository after it had started, the hook of the repository did not load. It loads if the session starts in the repository. Tried with Claude Code 2.1.357, which can be [tested without a model](UN-04-01-01-110-001-test-the-hook.md).
- A note appears only for a file that it names. A rule for many files has to link to each of them.
- After a client shortens a long conversation, decisions are not shown again.
- Claude Code 2.1.357 passed on the text for a task, a file and a shortened history, with a scripted stand-in for the model. In Codex these three were not tried.
- Only changes whose message says that they take something back count as such.
- Tests inside a Rust macro such as `proptest!`, and helpers of tests, are not compared. A test that a rule needs has to be an ordinary one.
- The check at the end was tried in Claude Code only as a separate trial script, and in Codex not at all.
- Notes in connected repositories are not shown. `links` lists them.
