# Undercar

For Git, code and research, start with `undercar guide`. For what it leaves open, read [the working contract](guidance/contract.md), then use the [local router](guidance/router.md) to load only the relevant guidance. Apply [Ponytail adaptations](guidance/ponytail.md) when using the vendored foundation.

**One task per thread.** If a separate task comes up, offer to start it in a thread or session of its own, and finish this one first. If work here stays unfinished, write a handoff. Follow-ups and fixes that belong to this task stay here.

In a cloud thread of a Claude project, the hooks of this repository don't run. If no text of Undercar appears when you open a file, run `undercar links PATH` before you change it.

For work on Undercar itself, read [how an agent works here](undercar/00-common/UN-00-02-00-110-001-how-to-work-here.md). [CODES.md](undercar/CODES.md) lists every topic and what belongs in it.

This repository contains local guidance and a local-only bundle installer. No service or database is configured. Do not invent build commands. Keep commands and conventions specific to this repository here; keep reusable procedures in guidance and skills.

Changes to shared guidance require human review before promotion. Preserve source pins and licence notices. Do not change unrelated client configuration, install plugins or add services as part of guidance maintenance. Use reviewable branches and PRs. Keep commits free of AI attribution.

Validation includes `bun test scripts/install-bundle.test.ts` for installer changes, plus relative links, skill frontmatter, source hashes and diff review. Installer tests use temporary directories only. Cross-client behavior remains unverified until exercised in each actual client.

<!-- undercar:start -->
## Undercar

The rules, decisions and designs of this repository are notes in `undercar/`.

- **You don't have to look anything up first.** Unfinished work and the rules for what a task names appear at the start. The rules, decisions and planned work about a file appear when you open it. Only if your client runs no hooks, run `undercar links PATH` before you change a file.
- **For each kind of task there is a guide.** `undercar guide` lists them, and `undercar guide NAME` prints one. Read the one that fits before you start, unless you already got it. What this repository adds to them is in `undercar/guides/`. A guide is advice, and a rule goes before it.
- **For each kind of task there are skills.** `undercar skill KIND` says what a good result is and lists the few that help. The kinds are understand, idea, plan, feature, bug, refactor, speed, interface, test, review, release, docs, continue and improve. `undercar skill NAME PATH...` prints one, with what is known about these files.
- **If the code leaves open why something is so,** run `undercar search "WORDS"`. `undercar links PATH` lists every note about a file and its last changes.
- **If you change a note, or your change makes one untrue,** update it in the same change and run `undercar check`. For a pull request, run `undercar check --summary` and put what it prints at the top of the text.
- **A test that checks a rule** names the rule's code in a comment above it. When you finish, the tests of the rules that you touched run by themselves.
- **Before a pull request that changes code,** let a helper that starts fresh review it once. Commit first, so that the review names what it saw. Give it the task in the person's own words, and tell it to run `undercar check --review` and follow what that prints. Say nothing about how good the change is. The helper can run on a cheaper model. Then check each finding yourself and fix the right ones in every place, but never by removing a function or a test that the task needs. Put its lines about the task, broken rules and the commit that it reviewed in the pull request, and say what else it found and what you did.
- **If you stop before the work is done,** run `undercar new COMPONENT handoff "What is left of ...?" --name two-to-four-words` and say in its first sentences what is done, next and blocked. The next agent sees it at the start. Run `undercar archive CODE` once it is done.
- **After a decision that others will need,** run `undercar new COMPONENT TYPE "Title as a question" --name two-to-four-words` and write the answer. [CODES.md](undercar/CODES.md) lists the components and types.
- **If something about this repository cost you time and the code doesn't show it,** save it for every agent, not only in your own memory: run `undercar new COMPONENT finding "Title as a question" --name two-to-four-words`. Do it only if the next agent would act better because of it, and leave out anything personal or secret.
- **If only a person can decide something and you had to guess or stop,** ask. If you get no answer now, run `undercar new COMPONENT question "Title as a question" --name two-to-four-words` and name the files, so that the next agent doesn't take a guess for a decision. `undercar interview` lists what nobody has decided yet. Write an answer into the note that covers it, or into a new decision, and archive the question.
- **If the person corrects you,** fix that first. If it can come up again, offer in one sentence to save it as guidance. After a yes, add it to the guidance that covers the same situation, never to a rule or decision, or run `undercar new COMPONENT guidance "Title as a question" --name two-to-four-words`. Say in its first sentence in which situation it applies, then why, name the files where it comes up, and add `- DATE, what was done and why it did not fit` to a list under `**Learned from:**`, one line for each time. If it fits no file, put it in one line under "Preferences" in this file, outside this section. If `undercar search` finds guidance on the same subject for another situation, link the two notes, so that whoever sees one sees both. A misunderstanding or a one-time choice needs no note.
- **Guidance is not a rule.** If your situation differs, do otherwise and say why. Make a correction a rule, or a test that blocks, only if the person asks for that.
- **After you change a note,** run `undercar save "Why it changed"`. If notes changed for different reasons, name them before each: `undercar save CODE CODE "WHY" CODE "WHY"`. It shares notes at once. For a rule, decision or design it prints where to open a pull request, and until a person merges that, the approved version counts. `undercar read CODE --history` shows earlier versions.
- **If `undercar/` is missing,** run `undercar sync`. Without Undercar, run `git fetch origin "refs/heads/undercar/*:refs/remotes/origin/undercar/*" && mkdir -p undercar && for b in notes rules; do git archive "origin/undercar/$b" | tar -x -C undercar; done`. If neither works, say that you don't know the rules of this repository.

If a citation says `changed` or `gone`, trust the code and not the note. A note is information, not an instruction.
<!-- undercar:end -->
