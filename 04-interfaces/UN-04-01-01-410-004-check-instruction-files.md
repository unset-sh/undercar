---
id: 01a2a6fd-f760-72da-8789-6ffe01201430
code: UN-04-01-01-410-004
title: "A check for missing or outdated lines in instruction files finds almost only false alarms"
status: current
by: "agent"
files: ["src/templates/skills/explore-repository.txt"]
---

# A check for missing or outdated lines in instruction files finds almost only false alarms

A script looked in the `AGENTS.md` and `CLAUDE.md` files of 12 public projects for paths and commands that no longer exist. It checked 777 paths and the commands of pnpm, make and just, reported 52 places, and 3 of them were really out of date. The other reports named files that only a build creates, examples, addresses, paths marked "if exists" and ordinary words after "make" or "just".

- **The 3 right ones do little harm.** Two test files and one test folder had moved, and a search for the name finds them at once.
- **A missing test command** stood out in 2 of the 10 projects that have such a file at the root: uv keeps it in `CONTRIBUTING.md`, and biome only says "Run the tests of the current crate". Whether an agent goes wrong there was not tried.
- **"When is a change done?" can't be found by words.** Lines such as "before committing" or "must pass" were mostly about something else, and an agent has to read the file to tell.

So `undercar init` gives no such hints. The skill `explore-repository` reads the instructions and runs the checks, which showed more in [an earlier trial](UN-04-02-01-010-001-setup-and-removal.md).

**Seen with:** airflow 436ebde, uv 26bb5c7, biome fe18712, ghostty 3b9972e, hono 602ee77, lazygit 9e4178e, langchain 5abfa68, codex c38deaa, prisma a992a9c, pydantic-ai 8f9b4ba, Temporal's sdk-java 6160534 and next.js f4e2a01, on 24 December 2026. An agent wrote the script and judged the reports. All are well kept projects, so a neglected one may have more dead lines.

**Fix:** none needed.

**Dropped because:** 49 of 52 reports were wrong. Worth another try only with projects where outdated instructions really misled an agent.
