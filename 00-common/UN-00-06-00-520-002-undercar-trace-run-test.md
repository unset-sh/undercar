---
id: 01a2a0a2-b0bb-749e-b469-c7e484f28d72
ata: UN-00-06-00-520-002
title: "Why does undercar trace run a test?"
status: historical
archived: {from: proposed, reason: "Agents never used undercar trace in the test with real bugs, so it was taken out"}
scope: unset-sh/undercar
related: [UN-00-06-00-520-001]
---

# Why does undercar trace run a test?

`undercar trace -- TEST COMMAND` runs a failing test once and lists the functions that ran, the likeliest first. **Only a run shows what a test really reaches**, and no tool that agents already have prints it in a form short enough to read. Undercar still installs nothing, and it still runs no checks and no debugger.

A person asked on 23 December 2026 for whatever makes sense for an agent. The choices below are an agent's, and a person has not reviewed them.

## Why this is an exception

[Undercar only points to other tools](UN-00-06-00-520-001-undercar-offer-existing-tools-agents.md), because an agent can run those itself and read their output. A recorder is different. Its output is a report on thousands of lines, made for people who measure tests. An agent would need several commands and a script to get from there to ten functions. That step is all that `trace` adds in [trace.rs](https://github.com/unset-sh/undercar/blob/1fdad27bb32468fb3a12ec6701404d63f654975a/src/trace.rs). The recorders are coverage.py and cargo-llvm-cov.

In a [comparison on real bugs](https://claude.ai/artifact/PbA71cmoJhC2So7WGU7LBA) in Django and Nushell, this found the function to fix more often than text search. Links from SCIP, Graphify and codebase-memory-mcp were not good enough to add.

It runs only the command that an agent gives it, and an agent can run that anyway. It is not served over MCP, where a client may allow calls that only read.

## Choices

- **The answer opens with how the test ended**: failed, crashed, stopped after the time limit, passed, not found or not built. The last three list no functions, because a list would look like a finding.
- **A crash or a hang must leave a record**, because those are the failures that say least. By default LLVM writes its counters when a program exits, so a stack overflow left nothing. `trace` lets the counters live in the file from the start.
- **What ran within the test comes before what ran around it.** Django runs over a thousand functions to set up a test. Coverage tells the two apart for Python. LLVM does not for Rust.
- **The order comes from words**, with BM25 between each function and three texts: the error, the test, and the names of the test and command. Each text counts the same, however long it is. Otherwise a long test hides the few words that say what it is about. Whether a function ran decides only if it is in the list.
- **Rust gets its own build folder**, `target/undercar`. Recording needs other compiler options, and in the usual folder each switch would rebuild everything.
- **Building does not count towards the time limit.** The first build can take minutes.
- **A missing recorder is an error that says how to install it.**

## Limits

- **No test shows yet that agents fix more bugs with this.**
- It knows Rust and Python only.
- **The list is a hint.** The function to fix can be missing or far down. The answer says how many more there are.
- A Python process that a signal ends saves no full record. `trace` then shows where Python crashed, and a list by words alone that says so.
- A test that starts programs with a cleaned environment loses what ran in them.
- The second Rust build takes as much disk space as the first one without its debug information.
