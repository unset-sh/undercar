---
id: 01a2a4c3-a685-77e9-a037-3de5bf07bda7
code: UN-00-03-00-110-002
title: "How do I start Undercar and see it work?"
status: current
by: "agent"
files: ["src/main.rs","src/hook.rs","src/setup.rs"]
verified: 2026-12-23 at 792f9b3
---

# How do I start Undercar and see it work?

Run your build in a small repository that is thrown away afterwards, and look at what a person and an agent get. Tests don't show that the text reads well or that the parts fit together. It takes a second, needs no model and no network, and leaves your settings and the shared notes alone.

**Needs:** Rust, Git and a Bash shell. If the build fails, [how to build Undercar](UN-00-03-00-110-001-build-and-test.md) helps.

1. Build it from the repository root with `cargo build --locked`.
2. Save this as `try.sh` outside the repository. Put the command that you changed in place of the last lines, or beside them.

```sh
set -eu
bin=$PWD/target/debug; try=$(mktemp -d)
# A home of its own, so that nothing of yours is read or sent.
export HOME=$try/home PATH=$bin:$PATH
export GIT_AUTHOR_NAME=Try GIT_AUTHOR_EMAIL=try@example.com
export GIT_COMMITTER_NAME=Try GIT_COMMITTER_EMAIL=try@example.com
mkdir -p "$HOME" "$try/repo/src" && cd "$try/repo"
git init -q -b main . && git init -q --bare ../origin.git && git remote add origin ../origin.git
echo 'pub fn open() -> u8 { 5 }' > src/valve.rs
git add . && git commit -qm "A valve" && git push -q -u origin main

undercar init --yes
git add . && git commit -qm "Add Undercar"
undercar new 00-00-00 decision "Why does the valve open to 5?" --name valve-opens-to-five --file src/valve.rs
note=$(ls undercar/00-common/*valve-opens-to-five.md)
printf '%s\n\nThe pump breaks above 5.\n' "$(sed '/^# /q' "$note")" > "$note"

undercar links src/valve.rs
echo '{"session_id":"try","hook_event_name":"PreToolUse","tool_name":"Read","cwd":"'"$PWD"'","tool_input":{"file_path":"'"$PWD"'/src/valve.rs"}}' | undercar hook
undercar status
echo "Look around in $try/repo"
```

3. Run it from the repository root with `bash PATH/try.sh`. You must see:
   - `links` names the note, with the sentence "The pump breaks above 5."
   - The answer of the hook is one line of JSON. Its `additionalContext` names the same note. This is what an agent gets when it opens the file.
   - `status` says `ok` on every line that starts with a state.
4. Try the case that you changed in the folder that the last line names, also with a wrong input. Then delete that folder.

**If it fails:**

- The hook prints nothing: it says each note once per session. Use another `session_id`. It is also silent for an event that it has nothing to say about, such as `PostToolUse` for `Read`.
- `undercar: command not found`, or your change is not there: the script did not start in the repository root. Without `target/debug` it takes an installed Undercar, if there is one.

To see the hook inside Claude Code, use [the test without a model](../04-interfaces/UN-04-01-01-110-001-test-the-hook.md).
