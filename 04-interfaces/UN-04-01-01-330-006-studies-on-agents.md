---
id: 01a2a43b-1da4-7658-b4c1-e253a91ae5ee
code: UN-04-01-01-330-006
title: "What do studies say helps coding agents?"
status: current
by: "agent"
sources:
  - {id: S1, url: "https://arxiv.org/abs/2610.34577", read: 2026-12-23, version: v1}
  - {id: S2, url: "https://arxiv.org/html/2611.29162", read: 2026-12-23, version: v1}
  - {id: S3, url: "https://arxiv.org/html/2603.03194", read: 2026-12-23, version: v2}
  - {id: S4, url: "https://arxiv.org/html/2605.30208v1", read: 2026-12-23, version: v1}
  - {id: S5, url: "https://arxiv.org/html/2602.11988", read: 2026-12-24, version: v3}
  - {id: S6, url: "https://arxiv.org/html/2601.20404", read: 2026-12-24}
  - {id: S7, url: "https://arxiv.org/pdf/2605.10039", read: 2026-12-24}
  - {id: S8, url: "https://arxiv.org/html/2606.13449", read: 2026-12-24, version: v1}
  - {id: S9, url: "https://code.claude.com/docs/en/best-practices", read: 2026-12-24}
---

# What do studies say helps coding agents?

A separate reviewer helps a little, and precise findings let a cheaper model repair well. Web search while coding helps little on average. None of these studies tested Undercar.

| Measure | Result | Keep in mind |
| --- | --- | --- |
| A second model reviews the work | 5.9 to 9.5 points better on terminal tasks at 1.13 to 1.25 times the cost, and 3.9 to 6.6 points on software tasks at 1.00 to 1.04 times [S1] | Seven coding models, none of them Claude or GPT |
| A checker names each broken rule | A mid-sized model with it repaired 90% of runs, and the largest model alone 45%, at about a fifth of the cost. The smallest model reached 69% with it and 26% without [S2] | The author's company makes the checker |
| Web search while coding | From 0.7 points worse to 2.6 points better, for eight models [S3] | One large gain came with an instruction to search more |
| Low-risk changes are approved without a person | Median review time 35% shorter [S4] | Meta measured its own system, without random assignment |
| Instruction files such as `AGENTS.md` | No significant change in solved tasks. Up to 23% more cost with files that a model wrote, and up to 19% with those of developers, which did better. Overviews did not help agents find files. A tool that the file names is used far more often [S5] | ETH Zurich and LogicStar.ai, not Anthropic, to whom the result is often credited |
| The same, on small pull requests | 29% less time and 17% less output at the median [S6] | One agent, and success was not measured |
| Length, place in the file, a contradiction in a second file | No effect found on whether one instruction was followed, from 25 to 500 lines [S7] | One simple instruction, 1,650 runs. The task and the length of the session mattered more |
| Pull requests before and after a project got such a file | The share that was merged rose by at least 20% in 28% of 148 projects, and fell by at least 20% in 26% [S8] | Only a before and after |

So Undercar asks for one review by a fresh helper, gives it places and goals but no fix, and leaves web search to the client.

A line in an instruction file stays if an agent could not find it by reading the code, or would not look for it [S9]. That is advice of a maker and not a measurement.

**How:** read on 23 and 24 December 2026, not measured here. Parts of S5 and S7 were read only in a summary.

**Does not show:** an effect with the models and repositories that Undercar is used with.
