# Undercar

A Rust program that gives coding agents the rules, decisions, guides and skills of a repository.

- **Before a pull request,** run `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`.
- **One task per thread.** If a separate task comes up, offer to start it in a thread or session of its own, and finish this one first. If work here stays unfinished, write a handoff. Follow-ups and fixes that belong to this task stay here.
- **Work on a branch and open a pull request.** If you work for the owner of `unset-sh/undercar`, merge it after a fresh helper has reviewed it and the checks are green, then tell them. This also covers a changed rule, decision, design, guide or skill. Ask before a change of direction or one that is hard to undo. Everyone else leaves merging to the owner. Commits carry no AI attribution, also if your client adds it by itself.

<!-- undercar:start -->

## Undercar

The rules, decisions, guides and skills of this repository are in `undercar/`.

- **Run `undercar guide start` before you begin a task,** unless its text already appeared. A helper that only searches or reviews doesn't need it.
- **If nothing from Undercar appears when you open a file,** run `undercar links PATH` before you change it.
- **After you change a note,** run `undercar save "WHY"`. It shares notes at once. If one is about code that is not merged yet, add `--wait`, and others see it once the code is. It also says where a person has to approve a rule, decision, design, guide or skill.
- **If `undercar/` is missing,** run `undercar sync`. Without Undercar, run `git fetch origin "refs/heads/undercar/*:refs/remotes/origin/undercar/*" && mkdir -p undercar && for b in notes rules; do git archive "origin/undercar/$b" | tar -x -C undercar; done`, and read the notes that name your files. If neither works, say that you don't know the rules of this repository.

<!-- undercar:end -->
