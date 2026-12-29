---
id: 01a2be5f-2358-71b6-88d3-49c5d97ed44c
code: UN-03-04-01-010-002
title: "How does Undercar find the files that a change reaches?"
status: current
by: "agent"
files: [src/near.rs, src/imports.rs]
verified: 2026-12-28 at 1de08d9
---

# How does Undercar find the files that a change reaches?

It joins four sources, because each one alone misses about half. `undercar check --since BASE` names files that a change leaves alone although they are connected with it, and `undercar links FILE` does the same for one file or function. The owner asked for it on 28 December 2026, so that the true reach of a change shows.

| Source | How | On 731 past changes, a forgotten file was among its first ten |
| --- | --- | --- |
| Code | [imports.rs](../../src/imports.rs) follows import statements to the file that has the name | 50 to 57% |
| History | files that changed in the same commits | 50 to 56% |
| Alike text | the model of the search | 55 to 58% |
| Records | Markdown files that name both | 1 to 17% |
| All four | their places in the lists are added up | 64 to 73% |

The changes are from Django, Svelte and Vite.

- **Each line names its source.** `[code]` is a fact, and `[guess]` is a hint that explains nothing if something better does.
- **It is a list to look through and no alarm.** About 1 of 12 names is a file that was forgotten. So nothing blocks because of it.
- **"Used by at least" is a lower limit.** Against the TypeScript compiler it covered 75% of the files in Zod and 92% in Effect. In Undercar's own Rust code it covered 97% for functions, against rust-analyzer, and never named one too many. Methods are mostly only "perhaps used", because `x.save()` doesn't say whose it is. Never delete code because no user is named.
- **Who uses only other names of a changed file** stands in one line at the end. As entries of their own, such files were half of the list in Undercar and right in 3% of the cases. The line stays, because a changed private part can still reach them.
- **An answer reads at most 30 MB of code,** and says how many files it did not look at.
- **Files that change together are a source here, but no link in [the graph](UN-03-04-01-010-001-link-graph.md).** One alone is mostly wrong. Together with the others it helps to sort.

## Tradeoffs

- For Svelte and Vite, one file was taken out of a finished change. That is easier to find than what people really forget.
- Imports are read for TypeScript, JavaScript, Python and Rust. Other languages have the other three sources.
- Nothing is stored between calls. That costs one to three seconds in these projects.
- **In a small repository it is weak.** In 22 of Undercar's own pull requests, the first commit had left files out. The first eight names held one of them in 9 cases. Always naming the files that change most often does it in 12. With one file taken out of 166 finished changes, both find it about equally often: 111 against 95. In Vite, Svelte and Django it is 67, 60 and 54% against 31, 25 and 19%.
- No agent has used it in real work yet.
