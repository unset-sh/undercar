---
id: 01a2a1e3-7354-7047-bc49-be860bd0e83b
code: UN-02-02-01-520-001
title: "How does undercar search rank what it finds?"
status: current
by: agent
files: [src/weigh.rs, src/find.rs, vendor/shimmer, vendor/blink]
based_on: [UN-02-00-00-520-001]
---

# How does undercar search rank what it finds?

`undercar search` makes two lists of passages and joins them by the places in each. **One list goes by words, with [Shimmer](../../vendor/shimmer/PROVENANCE.md), a table that knows `delete` is near `remove`. The other goes by meaning, with [blink-code](../../vendor/blink/PROVENANCE.md).** Then tests and examples move down, and so does each further passage of the same file. Both models are part of the program and run on this machine. [weigh.rs](../../src/weigh.rs) does it.

A person asked on 23 December 2026 to bring in the search of [Semble](https://github.com/MinishLab/semble), which joins the same two models, and decided the same day to use both. The other choices were an agent's. A person accepted them with this note.

## Results

How often a right file was among the results.

| Search | 400 past changes | Among the first three | 200 exact names | 24 reworded questions |
| --- | --- | --- | --- | --- |
| BM25, before | 176 | 173 | 128 | not measured |
| BM25 with the new order of files | 229 | 197 | 171 | 6 |
| Shimmer with the new order | 316 | 248 | 198 | 11 |
| **Both models with the new order** | **319** | **268** | **198** | **15** |

The changes are 100 each from Django, Hugo, Nushell and Vite. The title of a change was the question, and the files that it changed were the right ones. Tests do not count for the first two columns. The names are functions and types of the same four projects. On the 19 [development questions](../../evaluations/datasets), a right file was found for 14, against 11 before.

A search in Django takes 0.8 seconds, against 0.5 with Shimmer alone.

## Choices

- **A question of one word uses only Shimmer.** It is mostly a name. With both models the right file was found for 193 of the 200 names.
- **Only the first 50 of each list count when they are joined**, as in Semble. Otherwise a passage that is mediocre in both comes before one that is good in one.
- **A question that asks what to do, what is allowed or why prefers notes.** Such a question starts with words like "how do I", "may" or "why". The title of a note then counts for all of its passages, and a note passes code that is a few places ahead. Of 24 questions that a note answers, the right one came first for 16 instead of 10. The 16 questions about code kept their order. Of the 19 development questions, a right file came first for 2 instead of 4, and was among the first three for 7 as before. An agent wrote the 40 questions, so this is weak evidence. The same question in other words can still give another order.
- **Filters apply before the ranking**, so that the first 50 are all of the kind asked for.
- **Tests stay where they are if the question names tests.**
- **If no passage has any word of the question, there is no match.** The models would find something for any text.
- **GitHub issues and the older modes keep BM25.** Nobody measured them with the models.

**Instead of:**

- **Shimmer alone:** it is faster and 18 MB smaller, but finds less for a question in entirely different words.
- **BM25 joined with Shimmer:** 301 of 400 changes, fewer than Shimmer alone.
- **A download at installation:** Hugging Face is blocked in some containers, and a program that holds the models works without a network.
- **Extra weight for file names that fit the question:** no clear difference.

## Limits

- The order of files was chosen on the same 400 changes. The variants differed by a few cases only, also on each half.
- An agent wrote the 24 reworded questions, so they are weak evidence. Many such questions still fail.
- This shows whether the file is found, not whether an agent does better work.
- The program grows from about 29 to 52 MB, and [model2vec-rs](https://github.com/MinishLab/model2vec-rs) brings 46 more packages. Every clone downloads the models, about 19 MB.
