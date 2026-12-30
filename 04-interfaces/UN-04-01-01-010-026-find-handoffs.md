---
id: 01a2c89e-52dd-705a-b839-1fd02e8f252e
code: UN-04-01-01-010-026
title: "How does an agent find work that another one left unfinished?"
status: current
by: agent
files: ["src/hook.rs#handoffs"]
based_on: [UN-04-01-01-010-002]
---

# How does an agent find work that another one left unfinished?

A handoff is a note of type 140, written with `undercar new COMPONENT handoff TITLE`. It is a file in the repository, so an agent sees it only in a checkout that has it. `undercar archive` closes it. Its age is shown, because an old one may describe work that somebody finished. At the first task, the hook shows up to 2 open handoffs from the last 30 days, each with its first sentences, what `Did not work`, and how many commits the main branch got since in files that it names.
