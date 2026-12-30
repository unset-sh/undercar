---
id: 01a2c89e-739d-7030-a585-da20049d59dd
code: UN-04-01-01-520-019
title: "Why does a new agent hear which tasks other branches have?"
status: current
by: [owner, agent]
files: ["src/tasks.rs"]
checked_by: ["tests/claim.rs#a_new_agent_hears_what_others_work_on", "tests/claim.rs#an_agent_that_got_undercar_after_its_task_hears_it_with_its_first_tool"]
---

# Why does a new agent hear which tasks other branches have?

**With the first task, an agent whose branch has no task hears of up to 5 tasks that other branches have,** the last one taken first, and is asked to tell the person if one is the same work. In a trial, two agents started the same task and both were told that it was theirs. [Starting one now refuses the second](UN-04-01-01-010-009-open-tasks.md), but only for whoever knows that the task exists. The owner agreed on 30 December 2026.

The text calls itself information, because the titles come from others.

**Take it out if it never helped:** after about 20 more pull requests, count in the log how often it came (`hint` lines with `in work` in `detail`) and how often an agent then reported the same work.
