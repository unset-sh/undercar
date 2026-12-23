---
id: 01a2a0ee-3fd9-74e3-bf19-dea227860524
code: UN-03-04-01-040-001
title: "How do links between code, notes and tests form a graph?"
status: archived
archived: {from: proposed, reason: "It is built. A concept describes it now"}
replaced_by: UN-03-04-01-010-001
by: agent
based_on: [UN-03-02-01-010-002, UN-03-03-01-040-002]
---

# How do links between code, notes and tests form a graph?

`undercar links` can answer three more questions than what points to a place. It is made for agents, so each answer is short, and a person can draw it with Graphviz.

| Command | Answers |
| --- | --- |
| `undercar links PATH#function --dot` | what is around a place, with up to 40 places. `--depth 2` goes further |
| `undercar links A --to B` | the shortest way from one place to another |
| `undercar links --dot` | how the parts of the whole repository depend on each other |

Alex asked on 23 December 2026 for generated graphs in DOT, for tags on links, and for the tests of a file in the same answer. The choices below are an agent's, and a person has not reviewed them.

## Approach

- **Every graph is made for one answer and never stored.** Notes, code and reports stay the source. A small diagram that explains something in a note is written in Mermaid.
- **Each link has three tags, which nobody writes by hand.** `--tag` filters by them.

| Tag | Values |
| --- | --- |
| Kind | `calls`, `tests`, `cites`, `enforces` for an ast-grep rule and its note, and from the header of a note `governs` (`files`), `checked-by`, `based-on` and `replaced-by` |
| Source | `code`, `note`, `page`, `tool`, `test-run` |
| State | `current`, `outdated`, or `unchecked` for a citation without a commit |

- **A link in the text of a note is only `cites`.** Guessing more from the types of two notes was right for about 6 of 20 links, so the author says the rest in the header.
- **A call counts only if names and imports leave one possible place.** [graph.rs](../../src/graph.rs) does not run a compiler. The answer names the calls that it could not place.
- **A way follows the direction of the links if it can.** If not, the answer says that it shows a connection and not that one place runs the other. If it finds none, it says that this proves nothing.
- **The whole repository is shown in folders.** The folder that hides the most links is opened first, while the answer stays within 40 places.
- **`links` names the three closest tests of a file**, with the reason for each and the command that runs them: tests that a note names with it, tests that ran it, two that changed with it in Git, one with its name, and then tests that import it. [related.rs](../../src/related.rs) does this. The hook does not show them.

## Tradeoffs

- In Django, 115 of 118 calls agreed with [jedi](https://github.com/davidhalter/jedi). Of 71 guesses for methods of an unknown object 36 were right, so there are no guesses. That leaves out most method calls in Python.
- Calls are known for Rust, Python, JavaScript and TypeScript. Calls in Rust macros are not seen.
- A graph takes 2.6 seconds in Django with 5,700 files, and 0.3 here. The normal answer does not need it, and only says that calls exist.
- On 229 fixes in Django and Nushell, the choice of two tests from history and one by name held a test that the fix changed in 66% and 82% of cases. It was chosen on these fixes, so another repository can differ. Source files that often change together were mostly unrelated, so that is no link.
