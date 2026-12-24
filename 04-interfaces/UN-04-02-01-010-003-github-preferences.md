---
id: 01a2a740-6be4-7090-9ac6-48e681840460
code: UN-04-02-01-010-003
title: "How does Undercar know how a person wants their repositories on GitHub?"
status: current
by: [owner, agent]
files: [src/new_repository.rs, src/collect.rs, src/personal.rs, src/templates/github.txt]
checked_by: [tests/new_repository.rs, tests/collect.rs]
tags: [security, network]
---

# How does Undercar know how a person wants their repositories on GitHub?

From one private YAML file in Undercar's folder on that computer, next to [the list of machines](UN-04-01-01-010-007-persons-machines.md). `undercar github` turns it into commands for a new repository, and `undercar collect` reads how existing ones are set up, in the same form. The owner asked for both on 24 December 2026. An agent chose the rest.

**Example:** `undercar github acme/shop --kind live` prints what to ask first, `gh` commands for the settings and rules, and how to read each one back. The agent shows them, and runs them after a yes.

- **Undercar runs no command that changes anything on GitHub.** `github` only prints, and `collect` sends only GET requests, with the person's own sign-in.
- **Settings and rulesets keep GitHub's own names,** so nothing here has to follow GitHub when it adds one, and an exported ruleset fits in. Only sections whose address differs are named in the code.
- **Tools that apply settings from a file were left out.** They need an app or a job for something that is done once, and with Probot Settings everyone who can push can make themselves an administrator.
- **Visibility is used only to create.** In the settings it could publish a repository that exists already.
- **Accepted is not applied.** GitHub takes auto-merge in a private repository on the free plan and leaves it off, and it ignores a misspelled name. Rulesets need a public repository or a paid plan. So the plan ends with commands that read everything back.
- **"Not found" is not "off".** GitHub gives 404 also to those who may not see a setting. `collect` calls a switch off only for an administrator, and names the rest as not read.
- **An older branch protection can become two rulesets,** because administrators go around most of it, but never around the ban on deleting the branch and rewriting its history.
- **YAML takes `000000` and `5319e7` for numbers,** so a color without quotes is left out and named.
- **Neither command is in the log,** because the name of a private project would be in it.

**Not this:** what agents may do alone, on any computer, stands in another file. How agents work in one repository stands in its own [guides](UN-04-01-01-010-004-task-guides.md).
