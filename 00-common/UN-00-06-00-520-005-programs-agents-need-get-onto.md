---
id: 01a2a0dd-3c4a-7454-9c6c-e74f12611b0a
code: UN-00-06-00-520-005
title: "How do the programs that agents need get onto a machine?"
status: current
by: agent
files: [src/install.rs, src/templates/install]
checked_by: [tests/install.rs]
based_on: [UN-00-06-00-520-001, UN-00-04-00-220-001]
tags: [security, network]
---

# How do the programs that agents need get onto a machine?

`undercar install tools` downloads what is missing and links it beside `undercar`. **[mise](https://github.com/jdx/mise) does the downloading, at exact versions and with a checksum for each file. A program that is already there stays as it is.** It shows the list and asks a person at a terminal once. A setup script passes `--yes`. `undercar init` offers the same at its end. [install.rs](../../src/install.rs) does it.

A person asked on 23 December 2026 for the tools to be there once Undercar is installed. The choices below were an agent's. A person accepted them with this note.

## Choices

- **Five programs for every repository:** ripgrep, ast-grep, gh, jq and prek. Programs that belong to a project, such as coverage.py, stay with that project. Betterleaks and the pull request checks come through [prek](UN-00-06-00-520-003-hooks-undercar-set-up-runs.md).
- **mise, because one tool covers all five on macOS and Linux.** pip, npm and cargo each lack some of them. Homebrew installs the newest version and not a chosen one.
- **mise is fetched for the job and deleted afterwards.** It takes about 250 MB. Undercar checks its installer against a checksum, and that installer checks mise. A mise that a person uses is not touched.
- **[mise.lock](../../src/templates/install/mise.lock) names each file and its checksum.** So mise asks no other server, and it works where only GitHub can be reached.
- **The links go where `undercar` is**, because the shell of an agent finds that folder already.
- **It runs once for a machine, outside any repository too**, such as in the setup script of a container.

## Limits

- Tried on Linux with x86-64 only. The files for macOS and ARM have the right checksums, and nobody has run them.
- ast-grep publishes no checksums. They were taken from its files on 23 December 2026.
- New versions come only with a new Undercar. `undercar install tools` then offers them, and the old files stay until `undercar install tools --remove`.
- The programs take about 120 MB.
