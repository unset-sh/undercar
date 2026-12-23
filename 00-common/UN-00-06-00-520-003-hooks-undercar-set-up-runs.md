---
id: 01a2a0b3-62fd-7087-972c-3307a23461e8
code: UN-00-06-00-520-003
title: "Which hooks does undercar set up, and who runs them?"
status: current
by: agent
files: [src/hooks.rs]
checked_by: [tests/hooks.rs]
based_on: [UN-00-06-00-520-001]
tags: [security]
---

# Which hooks does undercar set up, and who runs them?

`undercar hooks` lists six moments at which something can run by itself: `task`, `file_open`, `finish`, `pre_commit`, `pre_push` and `pull_request`. **Undercar only adds entries. [prek](https://github.com/j178/prek) runs them, and its settings file is where a person changes them.** Only `task`, `file_open` and `finish` are Undercar's own.

A person asked on 23 December 2026 for hooks that save agents actions and follow a person's preference, and agreed to Betterleaks, actionlint, zizmor, ShellCheck and OSV-Scanner. The other choices were an agent's. A person accepted them with this note.

| Moment | Runs | Kept in |
| --- | --- | --- |
| `task` | [What an agent sees at the start](../04-interfaces/UN-04-01-01-010-002-agent-see-without-asking.md) | as for `file_open` |
| `file_open` | [Notes about a file, and rules again after the client shortened its history](../04-interfaces/UN-04-01-01-010-002-agent-see-without-asking.md) | the client's settings, and `[hooks]` in `.undercar.toml` when it is off |
| `finish` | [The tests of touched rules](../04-interfaces/UN-04-01-01-010-002-agent-see-without-asking.md), which run only if a test names a rule | the same two places |
| `pre_commit` | Betterleaks, and ast-grep where the repository has rules | `prek.toml` or `.pre-commit-config.yaml` |
| `pre_push` | The [checks](UN-00-06-00-520-001-undercar-offer-existing-tools-agents.md) that need no names filled in | the same |
| `pull_request` | actionlint, zizmor, ShellCheck and OSV-Scanner, where they fit | the same, and one workflow for GitHub |

[Hooks of another repository](UN-00-06-00-520-004-person-take-over-hooks-another.md) can be added to the same file.

## Choices

- **prek runs them, because it already does everything a hook manager must.** It reads the settings of pre-commit, installs each tool, and stashes what is not staged. In a trial it kept a Git hook that was there before and ran it first. Anyone who prefers pre-commit can use the same file.
- **Undercar never runs `prek install`.** Git does not share hooks, so each person decides that for their own clone.
- **Another hook manager stays.** With Husky, `prek install` would rewrite a committed file and put a path of one machine in it. Undercar then prints the commands to add by hand.
- **All but `task`, `file_open` and `finish` are off until someone turns them on.** A commit hook that fails without need costs an agent more than it saves.
- **Every tool is pinned to an exact commit**, with its version in a comment. `prek update --freeze` moves both. Undercar never does.
- **Tools for pull requests have the stage `manual`**, so they never slow a commit down. They look only at files that the pull request changes, except for OSV-Scanner, which reads all dependencies.
- **`undercar check` is not in the workflow.** Undercar has no released program, so each run would build it for minutes.

## Limits

- No agent has used these hooks yet.
- The first run of Betterleaks or OSV-Scanner builds it, which takes one to two minutes.
- `git commit --no-verify` skips the hooks. Betterleaks does not run on pull requests, because its hook reads only what is staged.
- zizmor runs without network access, so it leaves out the checks that ask GitHub.
- OSV-Scanner also reports old problems, and can fail a pull request that did not cause them. Its answer could not be tried here, because its server was not reachable.
- The workflow was checked with actionlint and zizmor. It has not run on GitHub.
