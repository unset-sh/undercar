---
id: 01a29fea-aa0f-7782-8457-9874e2dc0ef4
code: UN-04-02-01-010-001
was: [UN-04-02-01-040-001]
title: "How is Undercar set up in a repository, and taken out?"
status: current
by: agent
based_on: [UN-04-01-01-010-001, UN-00-04-00-220-001]
---

# How is Undercar set up in a repository, and taken out?

`undercar init` adds it and `undercar remove` takes it out. At a terminal, both show every change and ask once. A script or an agent passes `--yes`, and without it nothing is written. Neither commits.

## Approach

`init` makes these changes:

| File | Change |
| --- | --- |
| `.undercar.toml` | created, with the repository's name and two letters taken from it |
| `undercar/CODES.md` | created, the list of topics |
| `undercar/templates/` | created, one file for each type of note, to change as you like. `upgrade` adds what is missing and leaves the others alone |
| `AGENTS.md` | a short section on what Undercar shows and when to call it |
| `CLAUDE.md` | a line that loads `AGENTS.md` |
| `.claude/settings.json`, `.codex/hooks.json` | [a hook](../04-interfaces/UN-04-01-01-010-002-agent-see-without-asking.md) that shows an agent unfinished work, the rules for its task and for a file, and runs the tests of touched rules at the end |

- **It refuses where Undercar is already set up.** It never changes a line that it did not write. If it cannot add an entry safely, it prints the entry instead.
- **It does not invent topics.** The common ones in system 00 are enough to begin with. An agent proposes others after reading the code, and a person approves them.
- **`remove` takes out only what `init` added**, found by markers and exact text. Everything else in those files stays.
- **The notes stay**, with `.undercar.toml` beside them as `saved-undercar.toml`. A later `init` puts it back, so codes and topics continue.
- **`remove --notes` deletes them too**, unless one has changes that are not committed. Other files in the folder stay.

`undercar status` says for each part whether it is in place, and what to do if not. It also lists the connected repositories with their age. It answers in a broken setup too, so it is the first thing to run when something fails.

`undercar upgrade` brings a setup up to the installed version. It replaces the marked section of `AGENTS.md` and `CLAUDE.md`, the list of topics and nothing else. It also replaces edits inside that section, so put your own rules outside it. A section that was taken out stays out. It does not add a hook to a client without one, but brings an existing one up to date.

`undercar tools` lists checks and code search that fit the repository. With names, it shows what tells agents about them, and `--remove` takes them out. [This note](../00-common/UN-00-06-00-520-001-undercar-offer-existing-tools-agents.md) says why they work as they do.

`undercar archive CODE --reason TEXT` retires one note. It becomes `historical` and keeps its file, code and links. Search leaves it out and says so. `undercar restore CODE` gives it back its earlier status.

## Tradeoffs

- The clients start a program named `undercar`, so it has to be on the PATH of everyone who uses the repository.
- Codex reads the project's settings only if the project is trusted, and runs the hook after a person approves it with `/hooks`. The hook was tried in both. Without that approval, Codex skips it.
- Undercar's own repository uses the hook too. In a cloud container, [a script](../../scripts/cloud-start.sh) builds the program in the background when a session starts, which takes about a minute. Files that an agent opens before that bring up nothing.
- **Cloud threads of a Claude project never run the hook of a repository**, [says the documentation](https://code.claude.com/docs/en/claude-projects#what-threads-pick-up-from-your-repositories), but they load its skills. So [a skill](../../.claude/skills/undercar/SKILL.md) carries the same hook. It starts once the agent loads the skill, which [AGENTS.md](../../AGENTS.md) asks for, and names the checkout with `undercar hook REPOSITORY`, because such a thread works in the folder above. It has three gaps: the first task came before it, helpers of the agent are shown nothing, and it ends when the thread is restarted, until the agent loads it again. A plugin on the person's account starts with the thread and stays after a restart, but it is a setting of that person and not of the repository. Both were tried in Claude Code 2.1.357 with scripted answers and no model, not in a real thread. `undercar init` does not write the skill yet.
- To see whether an agent was shown anything, run `undercar log`. It says in how many sessions the hook did not run, and which notes were shown in the others. A session that wrote nothing at all is not counted, so look for the session itself among the newest ones.
