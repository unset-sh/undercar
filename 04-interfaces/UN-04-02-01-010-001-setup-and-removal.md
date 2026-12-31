---
id: 01a29fea-aa0f-7782-8457-9874e2dc0ef4
code: UN-04-02-01-010-001
was: [UN-04-02-01-040-001]
title: "How is Undercar set up in a repository, and taken out?"
status: current
by: agent
files: [src/setup.rs, src/layout.rs, plugin/hooks/hook.sh, scripts/cloud-start.sh]
based_on: [UN-04-01-01-010-001, UN-00-04-00-220-001]
---

# How is Undercar set up in a repository, and taken out?

`undercar init` adds it and `undercar remove` takes it out. At a terminal, both show every change and ask once. A script or an agent passes `--yes`, and without it nothing is written. Neither commits.

## Approach

`init` makes these changes:

| File | Change |
| --- | --- |
| `.undercar.toml` | created, with the repository's name and two letters taken from it. Below them stands every choice with a line on what it does, and the names of topics come last |
| `undercar/CODES.md` | created, the list of topics |
| `undercar/templates/` | created, one file for each type of note, to change as you like. `upgrade` adds what is missing and leaves the others alone |
| `AGENTS.md` | a short section: run `undercar guide start` if its text did not appear, and what to do if the notes folder is missing |
| `CLAUDE.md` | a line that loads `AGENTS.md` |
| `.claude/settings.json`, `.codex/hooks.json` | [a hook](UN-04-01-01-010-002-what-agents-see.md) that shows an agent unfinished work, the rules for its task and for a file, and runs the tests of touched rules at the end |

- **It refuses where Undercar is already set up.** It never changes a line that it did not write. If it cannot add an entry safely, it prints the entry instead.
- **It does not invent topics.** The common ones in system 00 are enough to begin with. An agent proposes others after reading the code, and a person approves them.
- **It offers one exploration at the end,** if it found no earlier notes: `undercar skill explore-repository`. Nothing starts by itself. The agent waits for a yes, because it installs and runs the project's code. It replaced the advice to propose topics, because a trial on three public repositories found most by running the tests on unchanged code. `init` doesn't look at notes on branches of their own, so after `remove` it can offer again.
- **`remove` takes out only what `init` added**, found by markers and exact text. Everything else in those files stays.
- **The notes stay**, with `.undercar.toml` beside them as `saved-undercar.toml`. A later `init` puts it back, so codes and topics continue.
- **`remove --notes` deletes them too**, unless one has changes that are not committed. Other files in the folder stay.

`undercar status` says for each part whether it is in place, and what to do if not. It also lists the connected repositories with their age. It answers in a broken setup too, so it is the first thing to run when something fails.

`undercar upgrade` brings a setup up to the installed version. It replaces the marked section of `AGENTS.md` and `CLAUDE.md`, the list of topics and nothing else. The one exception is the order of `.undercar.toml`: an older file is sorted once, so that the choices come before the names. Values and comments of a person stay, and it is left alone if sorting would change a value ([layout.rs](../../src/layout.rs)). The owner chose this over two files on 31 December 2026, because no repository has to be converted for it. It also replaces edits inside that section, so put your own rules outside it. A section that was taken out stays out. It does not add a hook to a client without one, but brings an existing one up to date.

`undercar tools` lists checks and code search that fit the repository. With names, it shows what tells agents about them, and `--remove` takes them out. [This note](../00-common/UN-00-06-00-520-001-existing-tools.md) says why they work as they do.

`undercar archive CODE --reason TEXT` retires one note. It becomes `historical` and keeps its file, code and links. Search leaves it out and says so. `undercar restore CODE` gives it back its earlier status.

## Tradeoffs

- The clients start a program named `undercar`, so it has to be on the PATH of everyone who uses the repository. Who lacks it gets one message when a session starts: the person sees how to install it, and the agent is sent to `AGENTS.md`. The hook in the settings prints that itself, because no program is there to do it. `git config undercar.notice false` turns it off. Tried in both clients with a stand-in for the model.
- `undercar status` uses no network. It says when the last fetch of the notes failed, because the hook or `undercar sync` left the reason in the Git folder.
- Codex reads the project's settings only if the project is trusted, and runs the hook after a person approves it with `/hooks`. The hook was tried in both. Without that approval, Codex skips it.
- Undercar's own repository uses the hook too. In a cloud container, [a script](../../scripts/cloud-start.sh) downloads the program before the agent begins. [A workflow](../../.github/workflows/program.yml) builds that program from `main` and replaces the one file in the release `program`. It runs only when someone starts it by hand, because the file is public and the owner decides when to publish. So the download can be older than the checkout. The script then builds the checkout in the background and replaces the program after about five minutes. If the download fails, it builds first, which takes about a minute and a half, and tells the agent to wait. Files that an agent opens before that bring up nothing.
- **Cloud threads of a Claude project never run the hook of a repository**, [says the documentation](https://code.claude.com/docs/en/claude-projects#what-threads-pick-up-from-your-repositories). So until something else runs it, an agent there has to run `undercar links`. For this repository, [a plugin](../../plugin/hooks/hook.sh) runs it, once a person adds the folder `plugin/` to their Claude account. It works as `undercar hook REPOSITORY`, because such a thread starts in the folder above the checkout. It loads in all sessions of that person but acts only for this repository, because it runs code of the checkout. A skill with the same hook was rejected: tried in a real thread on 23 December 2026, Claude Code did not register its hook, because the folder is not trusted there. `undercar init` offers no plugin yet.
- To see whether an agent was shown anything, run `undercar log`. It says in how many sessions the hook did not run, and which notes were shown in the others. A session that wrote nothing at all is not counted, so look for the session itself among the newest ones.
