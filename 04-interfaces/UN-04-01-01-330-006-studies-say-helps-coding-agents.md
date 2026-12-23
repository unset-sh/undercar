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
---

# What do studies say helps coding agents?

A separate reviewer helps a little, and precise findings let a cheaper model repair well. Web search while coding helps little on average. None of these studies tested Undercar.

| Measure | Result | Keep in mind |
| --- | --- | --- |
| A second model reviews the work | 5.9 to 9.5 points better on terminal tasks at 1.13 to 1.25 times the cost, and 3.9 to 6.6 points on software tasks at 1.00 to 1.04 times [S1] | Seven coding models, none of them Claude or GPT |
| A checker names each broken rule | A mid-sized model with it repaired 90% of runs, and the largest model alone 45%, at about a fifth of the cost. The smallest model reached 69% with it and 26% without [S2] | The author's company makes the checker |
| Web search while coding | From 0.7 points worse to 2.6 points better, for eight models [S3] | One large gain came with an instruction to search more |
| Low-risk changes are approved without a person | Median review time 35% shorter [S4] | Meta measured its own system, without random assignment |

So Undercar asks for one review by a fresh helper, gives it places and goals but no fix, and leaves web search to the client.

**How:** read on 23 December 2026, not measured here.

**Does not show:** an effect with the models and repositories that Undercar is used with.
