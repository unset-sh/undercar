---
id: 01a2a1e3-7354-7047-bc49-be860bd0e83b
ata: UN-02-02-01-520-001
title: "How does undercar search rank what it finds?"
status: proposed
scope: unset-sh/undercar
related: [UN-02-00-00-520-001]
---

# How does undercar search rank what it finds?

`undercar search` ranks passages with [Shimmer](../../vendor/shimmer/PROVENANCE.md), a table of 850 KB that is part of the program. **It knows how much each piece of a word counts and which others are near it, so `delete` also finds `remove`.** Then tests and examples move down, and so does each further passage of the same file. [weigh.rs](../../src/weigh.rs) does it.

A person asked on 23 December 2026 to bring in the search of [Semble](https://github.com/MinishLab/semble), which joins this model with a larger one. Leaving the larger one out is an agent's choice, and a person has not reviewed it.

## Results

How often a right file was among the results. "First" means that it was the first one.

| Search | 400 past changes | First | 200 exact names | 24 reworded questions |
| --- | --- | --- | --- | --- |
| BM25, before | 176 | 130 | 128 | not measured |
| BM25 with the new order of files | 229 | 135 | 171 | 6 |
| **Shimmer with the new order** | **316** | **178** | **198** | **11** |
| The larger model alone, with the new order | 271 | 132 | not measured | 18 |
| Both models, with the new order | 318 | 174 | not measured | 17 |

The changes are 100 each from Django, Hugo, Nushell and Vite. The title of a change was the question, and the files that it changed were the right ones. Tests do not count for the first three columns. The names are functions and types of the same four projects. On the 19 [development questions](../../evaluations/datasets), a right file was found for 13, against 11 before.

A search takes about as long as before: half a second in the middle, and 1.3 seconds in Django.

## Choices

- **Tests stay where they are if the question names tests.**
- **If no passage has any word of the question, there is no match.** The model would find something for any text.
- **GitHub issues and the older modes keep BM25.** Nobody measured them with the model.

**Instead of:**

- **The larger model, `blink-code-16M-int8`:** it finds more for a question in entirely different words, but not for real changes. It would add 18 MB to the program and make a search about 40% slower.
- **BM25 joined with Shimmer:** 301 of 400 changes, fewer than Shimmer alone.
- **A download at installation:** the model is small enough to be part of the program, and then it works without a network.
- **Extra weight for file names that fit the question:** no clear difference.

## Limits

- The order of files was chosen on the same 400 changes. The variants differed by a few cases only, also on each half.
- An agent wrote the 24 reworded questions, so they are weak evidence. They show that a question in entirely different words often still fails.
- This shows whether the file is found, not whether an agent does better work.
- [model2vec-rs](https://github.com/MinishLab/model2vec-rs) brings 46 more packages, and the program grows by about 5 MB.
