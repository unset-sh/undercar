<h1 align="center">
  <picture>
    <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/readme/undercar-mobile-dark.png">
    <source media="(max-width: 600px)" srcset="docs/readme/undercar-mobile-light.png">
    <source media="(prefers-color-scheme: dark)" srcset="docs/readme/undercar-dark.png">
    <img src="docs/readme/undercar-light.png" width="100%" alt="undercar">
  </picture>
</h1>

<p align="center"><strong>Rules, decisions and lessons about a repository, shown to an agent when it opens the file they are about.</strong></p>
<p align="center">
  <a href="#set-up-a-repository">Set it up</a> ·
  <a href="#ask-from-an-agent">Use it from an agent</a> ·
  <a href="#agent-guidance">Agent guidance</a>
</p>

Undercar keeps notes beside the code, in Git. It says which notes are about a file. If a note cites lines at a commit, it also says whether they have changed since.

## Set up a repository

```sh
cargo install --locked --git https://github.com/unset-sh/undercar   # once
undercar install tools             # once: ripgrep, ast-grep, gh, jq and prek, where they are missing
undercar init                      # in your repository: shows the changes and asks. It commits nothing
undercar status                    # whether everything works
undercar upgrade                   # after a new version of Undercar: shows what changes and asks
undercar tools                     # checks, code search and other tools, with one line for agents on when to use each
undercar hooks                     # what runs by itself, such as before a commit
undercar import hooks REPOSITORY   # hooks of another repository, each with your yes
undercar remove                    # shows what takes it out again, and asks. The notes stay
```

The settings of a repository are in `.undercar.toml`. What you can choose comes first, each with a line on what it does, and what is off or usual stands there as an example. The names of topics follow. `undercar upgrade` puts older files in this order, once you agree, and changes no value.

After the first setup, `undercar init` offers one exploration. `undercar skill explore-repository` tells an agent how: it installs what the project needs, runs the tests on a copy of the unchanged code, notes which fail and why, and asks you at most three questions. You see every text before it is saved.

Whoever starts an agent in a repository with Undercar, but has not installed it, gets one message with the command above. `git config undercar.notice false` turns it off, and with `--global` for every repository. `undercar status` lists what is missing or broken, with the fix.

At a terminal, a command that changes your setup shows the changes and asks once. In a script, add `--yes`. Without it, nothing changes. `import` always needs a person.

[This note](https://github.com/unset-sh/undercar/blob/undercar/notes/04-interfaces/UN-04-02-01-010-001-setup-and-removal.md) lists what each one changes. `undercar archive CODE` moves a note that no longer matters to `undercar/archive/` instead of deleting it. Links to it still work in Undercar, because they follow its code. [Another](https://github.com/unset-sh/undercar/blob/undercar/rules/00-common/UN-00-06-00-520-001-existing-tools.md) explains the tools, and [a third](https://github.com/unset-sh/undercar/blob/undercar/rules/00-common/UN-00-06-00-520-003-git-hooks.md) the hooks. [A fourth](https://github.com/unset-sh/undercar/blob/undercar/rules/00-common/UN-00-06-00-520-004-import-hooks.md) explains `import`, and [a fifth](https://github.com/unset-sh/undercar/blob/undercar/rules/00-common/UN-00-06-00-520-005-install-programs.md) `install`.

## Ask from an agent

An agent runs these as commands. `undercar init` tells it about `search`, `links` and `check`:

```sh
undercar overview                                  # the topics, and what is out of date
undercar search "why is a note left out?"          # notes, documents and code
undercar read UN-00-04-00-220-001                  # or a path, lines, function or PATH@COMMIT
undercar links src/find.rs                         # what is known about a file
undercar check --since origin/main                 # what your change made out of date
undercar check --summary                           # prints how the pull request should begin, and runs the tests for it
```

`check --summary` runs code of your repository: the tests that name a rule that your change touches. The hook does the same when an agent finishes. It ends with 0 if all of them passed, with 1 if something is wrong, and with 3 if some could not run, for example because a program is missing.

It also runs new and changed tests on the code before your change, in a temporary copy. A test that fails there and passes now shows that the change works, and one that passes in both shows nothing. A test that stops before one of its assertions fails is no proof either, because the old code may only lack what it calls. Tests there get a home folder of their own and only a few variables, so one that needs a database or a key from your environment is listed as not tried. The copy has no links that lead out of it, and Cargo, uv, pip, npm and Git are told to stay offline. That is no locked room: a test that writes to a fixed place outside, or opens a connection itself, still does so. The page says which is which, and links to the lines that need eyes, such as a removed test or a new package. The first run builds a Rust project once more, which can take minutes and gigabytes of disk until it ends. With `--reviewed COMMIT` the page names what changed after a review.

They need no setup or path list, and they include uncommitted files. [The design](https://github.com/unset-sh/undercar/blob/undercar/notes/04-interfaces/UN-04-01-01-010-001-how-agents-ask.md) explains what an answer promises.

An agent rarely has to call anything. A hook that `undercar init` adds shows unfinished work and the rules for a task when an agent starts, and the rules, decisions and planned work about a file when it first opens that file. A note that names a function, as in `files: [src/pump.rs#drain]`, comes when the agent is about to change that function. A shell script that changes the file says too little for that. The hook also says when another branch changed the same file. [This note](https://github.com/unset-sh/undercar/blob/undercar/notes/04-interfaces/UN-04-01-01-010-002-what-agents-see.md) says when it stays silent.

### Compare a plan with the code

A plan is easily ticked off while the old helper still has callers, or while the work waits on a branch. So a task or a decision can say what has to be true of the code, in the list under `**Done when:**`:

```md
**Done when:**

- no file `src/old_queue.ts`
- no text `oldQueue` in `src/**`
- text `"bullmq"` in `apps/api/package.json`
- file `packages/db/**`
- no package `old-queue`
- package `bullmq`
- test `keeps its jobs` in `apps/api/src/queue.test.ts`
- [ ] The queue survives a restart.
```

`undercar check` compares all but the last with your files and with the main branch at the last fetch, whatever is ticked off. It names the places that are left, and work that is only on your branch. `undercar check --since origin/main` says what your change finished, and what it undid. An agent whose task names the note gets only what is really left.

Words are found where they stand alone, in upper and lower case as written, and in comments too. Without `in`, Undercar looks everywhere but in the notes. A package is gone when no list of packages asks for it and no code imports it. It is there when both are so. Undercar reads `package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod` and `requirements.txt`, and says so where a list can't be read or the name still stands somewhere else. Some packages have another name in code, such as `PyYAML` and `import yaml`: then add a line `no text` with that name. In a path, `*` stays in one folder and `**` does not, and brackets mean themselves. Lines of this form count anywhere below the label. Other points belong in the first list, or need a box `[ ]`, because further down a list may be only text. A line that looks like these but has another form is reported. So is a path to be gone that no commit here ever had. After you write a plan, `undercar check` should call its lines "not yet". One that already holds may have a slip in its words, which nothing can notice. This can't tell whether somebody wrote the same logic again under another name. That needs a reviewer. It also doesn't run a test that the list names, but [`undercar task done`](#keep-track-of-tasks) does.

### Keep track of tasks

A task is a note, too, so it lies beside the decisions it carries out and every agent finds it.

```sh
undercar new 00-00-00 task "Replace the old queue" --by Kim --done-when "no package \`old-queue\`"
undercar task                       # which can start, who has the others, and what they wait for
undercar task start UN-00-00-00-120-004    # you work on it, on the branch you are on
undercar task done UN-00-00-00-120-004     # puts it away if all under "Done when" holds
```

- **Who has it** is a branch, because Git knows whether somebody still works there. `start` refuses a task that another branch has, and says when that one took it and had its last commit. `--take-over` takes it anyway, once a person said that it was given up, but not from a branch that took it since you last looked. Only a task whose branch is merged is free again.
- **What it waits for:** each open task or question under `based_on`, which `--based-on` fills in, and whatever stands behind `**Waits for:**` in its text. Once the other one is done or answered, the list says that the task can start. If the other was put away without that, or can't be found, the list says so.
- **Done needs a proof.** `done` compares the lines with your files and runs the tests they name. A tick counts only where nothing else can tell. A test that Undercar can't run needs the tick and `--proof`. The test can also stand in a sentence, such as ``The pump stops: test `NAME` in `PATH` ``, if the sentence marks nothing else as code. Then it runs, and the sentence needs a tick as well, because Undercar can't tell whether the test shows what the sentence says. A task without a list needs `--proof` with what shows it. The note keeps the commit and how many lines were checked or ticked off. `undercar archive` puts away a task that was given up.
- **A task that an agent thought of is a suggestion.** It can start once a person agrees: `undercar task start CODE --by Kim`. One made with `--by` and a person's name can start at once.
- **A task has no copy of an issue.** `--issue LINK` leads there, and what people say about it stays there. Undercar doesn't ask GitHub whether the issue is closed.

- **Others see at once that you started it,** if the notes have a branch of their own. `start` fetches them and shares only that one line, so other edits of the note stay yours. If two agents start the same task together, the Git server takes one, and the other hears who has it. If the server doesn't answer, `start` changes nothing and says so, because nobody can tell whether the task is free. If the notes have no branch of their own, others see it after your next push, and until then two agents can start the same one.
- **The list doesn't ask the server.** So `undercar task` says when the notes and branches were fetched, and whether the last try failed. Unless the notes just came, it tells you to run `undercar sync notes` and then `undercar task` again before you choose.

An agent whose branch has no task hears once per session how many can start, and up to five that others work on. Work that nobody wrote down as a task stays invisible, and so does a new task until `undercar save`.

### See how far a change reaches

`undercar check --since origin/main` names up to eight files that are connected with your change and not part of it. `undercar links FILE` does the same for one file or function. Four sources are joined, and each line says which one speaks:

- **[code]:** a file uses a name that you changed or removed, or the other way round.
- **[git]:** both changed in the same commits.
- **[record]:** a note, decision or other page in Markdown names both.
- **[guess]:** their text is alike, or a name could mean two places.

It is a list to look through and no alarm. On 168 past changes of Django, Svelte and Vite, it named a file that had really been forgotten or left out in 6 of 10 cases, and about 1 of 12 names was such a file. For [code], Undercar follows each import to a file of the repository, also through files that pass names on. It runs no compiler and doesn't read the path settings of a project, such as `@/` in TypeScript, so the count of files that use something is a lower limit. Before you delete something, also search for its name. Code is read in Rust, Python, JavaScript and TypeScript. The other three sources work for every language.

`check --since` and `check --summary` also say how large the change is: lines of code and of tests that were added and really removed, new files, names that are gone from the changed files and packages that no list asks for any more. Lines that only went to another place are counted apart. A file that only got another path counts as moved with all its lines, and otherwise a line needs at least 12 letters or digits, because shorter ones are everywhere. Empty lines don't count. A line that was edited counts as one removed and one added.

### Several agents on one computer

Agents don't see each other's test runs. If the load of the last minute is at least twice the number of processor cores, the hook tells each agent that runs a command or opens a file, and again after 15 minutes. Nothing is blocked, and nothing about the computer goes into the log.

```sh
undercar computer                     # load, processor, memory, disk and the busiest programs
undercar computer --wait; COMMAND     # begins once there is room, or after 10 minutes at the latest
```

Those that wait begin one after the other as room appears. If the computer stays busy, they go on after 10 minutes anyway. There is room when less than 75% of the processor and 95% of the memory is in use. Load and processor are always those of the whole computer, so neither notices a container that only reached its own limit. The hook stays silent on Windows, which has no such load.

### Your own files

What you write for yourself is in one folder on your computer. It holds in all your projects, and Undercar never shares it. Every file is optional:

```text
~/.config/undercar/
  work.yaml            how agents may work for you      undercar work --new
  environment.yaml     your machines and services       undercar environment --new
  github.yaml          how a new repository should be   undercar github --new
  guides/NAME.md       your lines for a kind of task    undercar guide
  skills/NAME/         your ways of working             undercar skill
```

The first three files were in `~/.local/share/undercar` before. Undercar moves each one the next time it needs it, and never replaces a file. It reads one where it is if it is a link, if the new folder can't be written or is on another disk, or if that folder is in a Git repository. If there are two different ones, it asks you to join them.

If `XDG_CONFIG_HOME` is set, the folder is there instead, and the three files are also found in `~/.config/undercar`. Undercar moves none by itself then, because a program that starts without that variable would not find it. If you set `UNDERCAR_HOME`, the three files stay in that folder. What Undercar writes for itself, such as logs, stays in `~/.local/share/undercar`, and nothing there is for you to edit.

### Your machines and services

No repository says where your homelab is, how to get into the cloud account or what runs in which virtual machine. Write it down once, and agents in all your projects on this computer can ask:

```sh
undercar environment --new            # makes the file from a template with instructions
undercar environment                  # every place in one line, with what to be careful with
undercar environment media-vm         # how to reach one, what runs in it, when that was last checked
```

[The template](src/templates/environment.txt) explains each field, for you or for an agent that fills it in with you. When a message of yours names a place on the list, the hook tells the agent once that the list knows it, and nothing more.

The list is `~/.config/undercar/environment.yaml`, beside [your other files](#your-own-files). It is not part of any repository, and nothing about it goes into the log. It says where a key is kept and must never hold one. If a value looks like a password in one of the common forms, Undercar leaves it out of its answer and says so. It can't know every form. `undercar save` and `undercar mark` refuse a text that holds an address from the list: every IP address of a private network, and any IP address or host name with a dot under `address`, or IP address under `reach`. They don't notice an address that only lies in a listed range. Undercar can't check what goes into code, commits or pull requests by other ways. It never connects to a machine. An agent in the cloud can't see the list.

### Secrets that agents can use

[SecretSpec](https://github.com/cachix/secretspec) is a free program that works like a lockfile for secrets. `secretspec.toml` lists what a project needs and belongs in the repository. The values stay in your keychain, 1Password, Bitwarden or another safe place, and `extends` lets several projects share a list. If a project has this file, the hook tells an agent once, with its first task, which names there are and how a command gets them:

```sh
secretspec run --reason "Run the shop's tests" -- npm test
```

The hook passes on only the names, and Undercar never starts SecretSpec, so it never gets a value from your store. A value written into `secretspec.toml` itself, as a default, is as public as the file. Version 0.22 or later also hides whole values in what the command prints. That stops accidents and not intent: in a trial with invented secrets, a password cut out of an address and an encoded key came through, and `secretspec get` prints a value to any program of yours, an agent too. So give agents keys that can do little, and keep those for production in a store that asks you before it opens. In a cloud container there is no keychain. Set the values as variables of that environment and add `--provider env`. That doesn't work for a secret whose `ref` names a field of a store.

### New repositories the way you want them

Write down once how a new repository on GitHub should be: its settings, the rules for branches, what the first commit holds and how agents work there. An agent then sets each one up without asking for it all again:

```sh
undercar github --new                 # makes the file from a template with instructions
undercar github acme/shop             # prints the commands for a new repository, and runs none
undercar github acme/shop --kind live # the same for one kind, if yours differ, such as those with a live system
```

[The template](src/templates/github.txt) explains each part. The settings and rules have GitHub's own names, so a rule exported from a repository you like fits in. The agent shows you what it will do, runs the commands with `gh` after your yes, and reads every setting back, because GitHub accepts some without applying them. Visibility is only used to create a repository, and Undercar leaves it out of the settings, so that the commands can't publish one that exists already.

The file is `~/.config/undercar/github.yaml`. An agent in the cloud doesn't have it, so give it a copy.

For projects that you use already, let an agent read how they are set up now, and tell it what you want to keep:

```sh
undercar collect ~/shop github.com/acme/site      # settings, labels and rules for branches, as GitHub has them
```

It prints them in the form of your file, with what differs from it, and says what your sign-in could not see. It only reads, with `gh`, and nothing starts it by itself. For a folder it also lists [the rules in its files](#how-you-want-agents-to-work).

### How you want agents to work

What an agent may do alone, when work is finished and how much your computer can take are not in the code either. Write it down once for all your projects, with other lines for a single one:

```sh
undercar work --new                   # makes the file from a template with instructions
undercar work                         # what holds in this project
```

[The template](src/templates/work.txt) explains each field. The file is `~/.config/undercar/work.yaml`, and nothing about it goes into the log. In a repository that uses Undercar, the hook shows each part at its moment: what an agent may do alone once in each project, and again after you changed the file or the client shortened its history, what finished means at the first commit, push or pull request, and what to do on a busy computer together with the warning about it. The numbers for helpers and heavy runs come at the first task and with that warning. A helper hears only the limits, and nothing if all it does is read files. If a line can't be read or the text gets too long, what you allow is left out first, and the agent is told.

Your projects already hold rules? `undercar skill collect-preferences` tells an agent how to turn them into a draft of this file. `undercar collect ~/code/shop` does the reading: for each folder it lists lines from `AGENTS.md`, `CLAUDE.md`, guides for contributors, permission settings and hooks, each with file and line. It reads only files that Git tracks, cuts commands before their options because a password can follow, changes nothing and names what it left out. English words choose the lines, so the agent has to sort them, and it shows you contradictions and permissions instead of deciding on them.

This is guidance. It stops no agent, and it tells each one that it gives no permission: if the client or a rule of the repository is stricter, that holds. For a real limit, use the permission settings of Claude Code or Codex, or protect the branch on the server. Undercar changes neither. A project is known by the `origin` address of its clone, so a repository can't claim in its own files to be another. Write the host too, as in `github.com/acme/shop`, if a project of the same name on another host should not count. An agent in the cloud can't see the file.

### What nobody has decided yet

Some things only a person can decide. An agent that had to guess writes the question down with `undercar new COMPONENT question "TITLE"`. The next agent that opens one of its files sees "not decided yet" and does not take the guess for a decision.

```sh
undercar interview                               # asks you one question after the other. An agent gets the list
undercar interview CODE "ANSWER" --by Kim        # keeps what a person said, for an agent that asked them
undercar interview CODE --later                  # not now: the question rests for 14 days
undercar interview --all                         # the whole list, not only the first of each part
```

The question that most work waits for comes first, with how it is today, the options and a suggested answer. Answer in your own words, with the number of an option, or with yes. You can stop at any time. An answer decides nothing yet: an agent writes it into the note that covers it, or into a new decision, and that needs your yes like any other. The list also names notes that say something is not decided, and decisions whose code or basis has changed.

### Guides for kinds of tasks

A guide is a short text for one kind of task. Undercar brings general ones for the start of any task, writing, Git, code and research. The start guide and the writing guide appear once, with the first task. The Git guide appears with the first `git add` or `git commit`, the code guide with the first file of code, and the research guide is named at the start.

```sh
undercar guide        # what there is, and where each part comes from
undercar guide git    # one of them, with everything that is added to it here
```

To add something for everyone in a repository, write it in `undercar/guides/git.md` and run `undercar save "Why"`. It keeps its history and needs a person's yes, like a rule. By itself, only what stands above the first `## ` heading appears. A header is only needed to change more than the text:

```yaml
---
when: you change the database    # needed for a guide with a new name
commands: [sqlx migrate]         # shows it when one of these runs
files: ["migrations/**"]         # shows it when one of these is opened, or [code] for any code
at: task                         # shows it once, with the first task
replaces: true                   # leaves out the general text
status: archived                 # switches the guide off
---
```

Lines only for you go in `~/.config/undercar/guides/git.md`. They hold in every repository on your machine and are never shared.

For example, the writing guide asks agents to put the main point first, then the reasons, then the details of each. This is known as the pyramid principle. If you want another way, write yours in `undercar/guides/writing.md` with `replaces: true`, or switch the guide off with `status: archived`. The same file in `~/.config/undercar/guides/` does it for you alone, except that what the repository wrote there stays.

If you work for several organizations, say in the header which one a file is for. `status: proposed` tells agents that you have not agreed to it yet:

```yaml
---
status: proposed
scope: acme          # or acme/shop for one repository, with its host if you use several
when: you begin any task
at: task
---
```

Undercar compares `scope` with the address that Git has for `origin`, not with what a repository calls itself. A shared guide whose `scope` names a whole organization fails `undercar check`, because others may read that repository.

### The need behind a branch

Whoever goes on with the work of a branch should know why it exists. `undercar new 00-00-00 task "Why does the login wait?" --branch` makes a note with a few lines for that: the need, when the result is good, and what must stay. Its `scope` names the branch, as in `acme/shop@fix/login`. The next agent on that branch gets it with its first task, a reviewer with `undercar check --review`, and `undercar check` names those whose branch is merged with a merge commit or is not here, so that `undercar task done` can put them away. After a squash, that shows only once the branch is deleted. Undercar asks an agent for one only when work goes on over several sessions or a long one.

### Skills for kinds of tasks

A skill is a longer instruction for one way of working, such as finding the cause of a bug. An agent names the kind of its task and gets a short list, so it reads only what it needs.

```sh
undercar skill                              # the kinds of tasks, and the skills of this repository and yours; --all names every skill
undercar skill bug                          # what a good result is, and the few skills that help
undercar skill diagnose-bug src/pump.rs     # one skill, with the rules, changes and failures of this file
```

A repository keeps its own in `undercar/skills/NAME/SKILL.md`, in the [format](https://agentskills.io/specification) that agents' clients share. The same name as a general skill adds to it. What a good result is can be extended in `undercar/skills/bug.md`. Both need a person's yes, like a rule, and scripts can lie beside a skill. What only Undercar reads stands under `metadata`:

```yaml
---
name: try-pump
description: See a change work on the test pump.
metadata:
  tasks: test, bug              # the kinds that list it, the main one first
  context: rules, failures      # also unfinished, changes, findings, others and runbooks
  next: describe-pr             # skills that often follow
  files: "pumps/**"             # listed only where such files exist
  replaces: "true"              # leaves out the general text
  status: archived              # switches the skill off
---
```

To choose the list for a kind yourself, name the skills in `.undercar.toml`, best first:

```toml
[skills]
bug = ["try-pump", "diagnose-bug"]
```

Skills only for you go in `~/.config/undercar/skills/`.

## See what agents do, and improve it

```sh
undercar watch                                     # what agents do here, as it happens
undercar log                                       # which notes they were shown, what they lacked, what failed
undercar log --last 5                              # only the 5 sessions that started last, such as after a change. Also with --csv
undercar log --csv                                 # every event, for a spreadsheet or another program
undercar sync                                      # also collects the logs of other machines, once that is on
```

The hook writes one CSV file per session, on your machine. It names files, notes and programs, and leaves out code, prompts, whole commands and output. To collect the logs of several machines and of agents in the cloud, add this to `.undercar.toml`. It is off by default:

```toml
[log]
share = "github.com/OWNER/PRIVATE-REPOSITORY"      # or "origin", which everyone can read if this repository is public
```

They go to the branch `undercar/logs` there. `undercar sync` asks you once in each clone before the first log leaves it. A script agrees with `undercar sync logs --yes`. [This note](https://github.com/unset-sh/undercar/blob/undercar/notes/04-interfaces/UN-04-02-01-010-002-usage-log.md) says exactly what is in them.

## Choose what is sent and fetched

```sh
undercar sync                     # everything that is on
undercar sync notes repos         # only these. The parts are notes, repos, github and logs
undercar sync --fetch             # send nothing
undercar sync --dry-run           # list what would be sent and fetched, and where. Asks no server
```

Set the defaults for everyone in `.undercar.toml`. They also hold for what the hook does by itself. These are the values without the section:

```toml
[sync]
notes = "both"                    # or "fetch", or "off"
logs = "both"                     # only if [log] names a place and you agreed
repos = "fetch"                   # or "off"
github = "fetch"
```

One machine can do less than that, never more. Add `--global` for all your clones:

```sh
git config undercar.sync.logs off
git config undercar.sync.notes fetch    # undercar save then keeps notes here too
```

The `.undercar.toml` of the checked-out branch counts, so an old branch can say something else. The Git settings hold on every branch.

If you name a part that is off, it is fetched once, and still nothing is sent.

## See what a file is linked to

From any folder of a Git repository, with no setup:

```sh
cargo run --locked -- links src/find.rs            # or PATH:START-END, PATH#function, a note's code
cargo run --locked -- check --since origin/main    # broken links and outdated citations
cargo run --locked -- repin                        # follow cited text that only moved
```

`links` shows what cites a file and what it cites, with uncommitted files included. It leaves archived notes that cite the file out and says how many there are, and `--tag outdated` shows them. A citation pinned to a commit is labeled exact, moved, changed, gone or unverified. An agent is warned about old code only by such a citation with lines, such as `https://github.com/OWNER/REPOSITORY/blob/COMMIT/src/find.rs#L10-L14`. A plain link to a file, or `files` in the header, says nothing about its text. Cite lines where a rule or decision depends on the exact code, and nowhere else, because each change of them then needs a look. [This note](https://github.com/unset-sh/undercar/blob/undercar/notes/03-collection/UN-03-02-01-010-002-link-index.md) explains the labels. `check` exits with 1 only for broken names and links. `repin` edits notes and never commits. It leaves tests, results and old notes alone unless you name the file. Add `--at COMMIT` to `links` or `check` to read a commit instead of the checkout.

`links` ends with facts from Git and from reports that your tools wrote: how often the code changed, whether tests run it, what fails there, and what a security or lint tool found. Undercar finds `coverage.lcov`, `coverage.json`, `junit.xml`, `results.sarif` and [a few more](src/reports.rs). Name others in `.undercar.toml`, such as `reports = ["build/coverage.lcov"]`. [This note](https://github.com/unset-sh/undercar/blob/undercar/notes/03-collection/UN-03-03-01-010-002-code-facts.md) explains the facts. It also names the closest tests of a file, and the command that runs them.

`check --since COMMIT --before FOLDER` compares the reports of tests and lint tools with those of an earlier run, and says which problems are new, which are gone and which nobody can compare. The folder is a second checkout of the version before (`git worktree add --detach ../before COMMIT`) where you ran the same tools, or a folder with the reports that CI kept. A line that only moved keeps its problem. A check that failed, was skipped, was silenced or did not run does not count as a repair, and neither does a problem whose line is still there or whose tool got other settings. A report from before the last edit of a file is not compared, and one that may be from before a deletion repairs nothing. Run each tool on the same files both times: Undercar cannot see that a tool was asked about fewer. A new problem makes this check fail. `check --summary --before FOLDER` puts the same in the text of the pull request, and does not fail for it. Reports of coverage are not compared.

```sh
undercar links src/find.rs --dot                   # a small graph around it, with calls
undercar links src/main.rs --to src/find.rs        # how one place reaches another
undercar links src/find.rs --tag cites,outdated    # only some links
undercar links --dot | dot -Tsvg > links.svg       # the whole repository, with Graphviz
```

[This note](https://github.com/unset-sh/undercar/blob/undercar/notes/03-collection/UN-03-04-01-010-001-link-graph.md) explains the graph and its tags.

### Connect other repositories

Undercar reads only this repository until a person connects another one:

```sh
undercar connect ../agent-kit                    # a clone you already have
undercar connect github.com/unset-sh/agent-kit   # or a copy that Undercar keeps
undercar connect github                          # issues and pull requests of this repository, through gh
undercar status                                  # what is connected, and how old it is
undercar sync                                    # fetch all of them
```

`links` and `check` then follow citations into them. In a connected repository, `sync` updates only what Git knows of its server, never a branch or a file. In your own repository it also fetches the notes into `undercar/`, and shares saved notes and logs as [chosen](#choose-what-is-sent-and-fetched). [The design](https://github.com/unset-sh/undercar/blob/undercar/notes/03-collection/UN-03-05-01-010-001-other-repositories.md) explains the limits.

## Create and move notes

`undercar codes` lists the components and types, and [the naming standard](https://github.com/unset-sh/undercar/blob/undercar/rules/00-common/UN-00-01-00-230-001-naming-standard.md) explains the names. Search first. If a note already answers the question, update it.

```sh
undercar new 02-03-01 design "How should code search rank test files?" \
  --name rank-test-files --based-on UN-02-02-01-520-001 --file src/find.rs
undercar move UN-02-03-01-040-001 02-00-00
undercar codes --write
```

- `new` creates a note with the next free number from the template of its type in [undercar/templates](https://github.com/unset-sh/undercar/tree/undercar/rules/templates), which you can change. `--name` gives two to four words for its file name. Without it they come from the title. `--file` names what the note is about: a path, a folder, a pattern or `PATH#NAME`. `--based-on` needs the code of an existing note. `--by` names who decided, if not whoever runs the command. `--branch` makes a task about [the branch you are on](#the-need-behind-a-branch). `--done-when` and `--issue` are for [tasks](#keep-track-of-tasks).
- `move` gives a note a new code, renames its files and updates every mention. Links to old commits and recorded CSV or JSON data stay as they are, and the command lists what it left.
- `mark CODE wrong "WHY"` tells the next agent that a note may be wrong, before anyone has corrected it. `useless "WHY" --file PATH` says that it doesn't help with this file, and `right "HOW YOU CHECKED"` ends a doubt. `mark CODE withdraw` takes back a mark that the same session made by mistake. A mark counts until the words of the note change. Shared notes carry it to everyone at once.
- `list` prints the notes, and `list --tag security` or `--type 220` only some of them. A new tag needs one line under `[tags]` in `.undercar.toml`.
- `codes` prints the list of components, types and tags. Use `--write` after changing `.undercar.toml`.

The commands edit files in the checkout, print what they changed and never commit. Review the result with `git diff`. `cargo test` checks every note against the rules that stop a merge.

## Give the notes a branch of their own

This keeps the history of the code free of notes. It is off by default. This repository uses it.

```sh
undercar branch                          # moves the folder to undercar/notes and undercar/rules, on this machine only
undercar save "Why the note changed"     # shares notes, and puts a changed rule on a branch for a person's yes
undercar save --wait "Why"               # keeps a new text safe, and shows it to others once the code of this branch is merged
undercar approve                         # shows changed rules and asks you, where there is no GitHub pull request
undercar read 'CODE#Heading'             # one section of a note
undercar read CODE --history             # every version of a note, with its reason
```

A text that waits is a file in `undercar/waiting/BRANCH/`, and the note stays as it was until the main branch has the code of your branch. Then the next `undercar sync` or session of anyone puts the text in its place, together with what others changed in the note since. After a squash or rebase nobody can tell from Git, so `undercar save --merged=BRANCH` does it. `undercar save --drop=BRANCH` throws a text away, and `undercar status` lists what waits.

`undercar branch` prints what to push and which protection to set on the server. After that, `undercar sync` or the first tool call of an agent creates the folder in a fresh clone. [This note](https://github.com/unset-sh/undercar/blob/undercar/notes/01-notes/UN-01-02-01-010-001-notes-branches.md) explains how this works without GitHub or without a server, which notes need a person's yes, and what the move does not solve.

## Work on Undercar itself

Use the pinned Rust toolchain. A partial clone needs Git 2.45 or newer.

```sh
undercar sync                                    # the tests read the notes
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

## Agent guidance

Start at [AGENTS.md](AGENTS.md). How to work here comes from the guides and skills of Undercar itself, and from this repository's own lines in `undercar/guides/`.

The [development questions](evaluations/datasets) were written for the first search. Their CSV files name lines at commit [`4dba147`](https://github.com/unset-sh/undercar/tree/4dba147eedc59431905e892733faa046d8339215).

The first design and plan, for a shared server with PostgreSQL, were dropped. [Their last version](https://github.com/unset-sh/undercar/tree/22db1ecfaf52ccbeb38b42a954476f4821984a8b/docs) is in Git.

The guide for code takes ideas from [Ponytail](https://github.com/DietrichGebert/ponytail/tree/c01848810e995f356b91dfcf5d1d24fa8c5dda67) (MIT). The earlier copy of its text, the first guidance and their installer [are in Git](https://github.com/unset-sh/undercar/tree/7265d725bdb446db41fb8a2c72a8ef731a8b3e92/guidance).

## License

Undercar is under the [MIT license](LICENSE). The two search models keep their own, also MIT: [Blink](vendor/blink/PROVENANCE.md) and [Shimmer](vendor/shimmer/PROVENANCE.md).
