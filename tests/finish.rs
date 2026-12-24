//! What Undercar says about a finished change, and when it holds an agent back.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

struct Repo(tempfile::TempDir);

const SETTINGS: &str = "name = \"org/water\"\nproduct = \"WA\"\n\n[systems]\n01 = \"pumps\"\n\n[components]\n01-01-01 = { name = \"Pump\", holds = \"the pump\" }\n";
const RULE: &str = "WA-01-01-01-220-001";
const NOTE: &str = "undercar/WA-01-01-01-220-001-slow.md";
const TESTS: &str = "tests/pump.rs";
const GOOD: &str = "// WA-01-01-01-220-001\n#[test]\nfn starts_slowly() {\n    assert_eq!(pump::start(), 5, \"too fast\");\n}\n\n#[test]\nfn other() {\n    assert!(pump::start() < 9);\n}\n";

impl Repo {
    /// A crate with one rule, and one test that names it.
    fn new() -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(&["init", "--quiet", "-b", "main"]);
        repo.write(".gitignore", "target\nCargo.lock\n");
        repo.write(
            "Cargo.toml",
            "[package]\nname = \"pump\"\nedition = \"2024\"\n",
        );
        repo.write("src/lib.rs", "pub fn start() -> u8 {\n    5\n}\n");
        repo.write("src/valve.rs", "");
        repo.write(TESTS, GOOD);
        repo.write(
            NOTE,
            &format!("---\nid: 019b4794-4c05-7000-8000-000000000001\ncode: {RULE}\ntitle: How fast?\nby: agent\nstatus: current\nfiles: [src/lib.rs]\n---\n\n# How fast?\n\nIt starts with 5 steps. [The pump](../src/lib.rs) does.\n"),
        );
        repo.write(".undercar.toml", SETTINGS);
        repo.git(&["add", "."]);
        repo.git(&["commit", "--quiet", "-m", "x"]);
        repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        repo
    }

    fn write(&self, at: &str, text: &str) {
        let path = self.0.path().join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn git(&self, args: &[&str]) {
        let user = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let mut git = Command::new("git");
        let git = git.current_dir(self.0.path()).args(user);
        let done = git.args(["-c", "commit.gpgsign=false"]).args(args).status();
        assert!(done.unwrap().success(), "{args:?}");
    }

    /// The commit that is checked out, as a page names it.
    fn head(&self) -> String {
        let mut git = Command::new("git");
        let git = git.current_dir(self.0.path());
        let done = git.args(["rev-parse", "HEAD"]).output().unwrap();
        String::from_utf8(done.stdout).unwrap()[..7].to_owned()
    }

    fn run(&self, args: &[&str], input: &str) -> (bool, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_undercar"))
            .args(args)
            .current_dir(self.0.path())
            .env("UNDERCAR_HOME", self.0.path().join(".git/home"))
            .env_remove("CARGO_TARGET_DIR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        drop(stdin);
        let out = child.wait_with_output().unwrap();
        (out.status.success(), String::from_utf8(out.stdout).unwrap())
    }

    fn event(&self, session: &str, event: &str, more: Value) -> String {
        let mut input =
            json!({ "hook_event_name": event, "session_id": session, "cwd": self.0.path() });
        let more = more.as_object().unwrap().clone();
        input.as_object_mut().unwrap().extend(more);
        let (good, text) = self.run(&["hook"], &input.to_string());
        assert!(good);
        text
    }

    /// Starts a session, so that Undercar knows from where it changed something.
    fn start(&self, session: &str) {
        let tool = json!({ "tool_name": "Read", "tool_input": { "file_path": "src/valve.rs" } });
        self.event(session, "PreToolUse", tool);
    }

    /// Why the agent should go on. Empty if it may stop.
    fn stop(&self, session: &str) -> String {
        let text = self.event(session, "Stop", json!({ "stop_hook_active": false }));
        if text.is_empty() {
            return text;
        }
        let answer: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(answer["decision"], "block");
        answer["reason"].as_str().unwrap().to_owned()
    }

    fn summary(&self) -> (bool, String) {
        self.run(&["check", "--summary"], "")
    }

    fn ran(&self) -> bool {
        self.0.path().join("target").exists()
    }
}

fn has(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "no {part:?} in\n{text}");
    }
}

#[test]
fn an_agent_hears_once_that_the_test_of_a_rule_fails() {
    let repo = Repo::new();
    assert_eq!(repo.stop("s"), "", "a session without a tool call");
    repo.start("s");
    assert_eq!(repo.stop("s"), "", "nothing changed");
    repo.write("src/valve.rs", "pub fn open() {}\n");
    assert_eq!(repo.stop("s"), "", "no rule is about this file");
    assert!(!repo.ran(), "so no test had to run");

    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    7\n}\n");
    let text = repo.stop("s");
    has(
        &text,
        &[
            RULE,
            "It starts with 5 steps.",
            NOTE,
            "tests/pump.rs#starts_slowly failed: assertion",
            "say so in your report",
        ],
    );
    assert!(
        !text.contains("#other") && !text.contains("edited"),
        "{text}"
    );
    assert_eq!(repo.stop("s"), "", "the same files again");
    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    8\n}\n");
    assert_eq!(repo.stop("s"), "", "the agent knows about this rule");

    // Another session hears it, unless its client says that it was already held back.
    repo.git(&["stash", "--quiet"]);
    repo.start("t");
    repo.git(&["stash", "pop", "--quiet"]);
    let active = json!({ "stop_hook_active": true });
    assert_eq!(repo.event("t", "Stop", active), "");

    let (_, log) = repo.run(&["log", "--csv"], "");
    has(
        &log,
        &[
            ",tests/pump.rs#starts_slowly",
            "220-001-slow.md,failed,",
            ",finish,,,held back,",
            ",let go,",
        ],
    );
}

#[test]
fn a_test_that_no_longer_checks_its_rule_counts_as_failed() {
    let broken = "pub fn start() -> u8 {\n    5 +\n}\n";
    let name = "tests/pump.rs#starts_slowly";
    let ignored = GOOD.replacen("#[test]", "#[test]\n#[ignore]", 1);
    let gone = GOOD.split_once("\n\n").unwrap().1;
    let renamed = GOOD.replace("starts_slowly", "starts_well");
    let weaker = GOOD.replace("5,", "7,").replace("pump::start()", "4");
    for (path, text, reason, summary) in [
        (TESTS, ignored.as_str(), "is skipped", "` is skipped"),
        (
            TESTS,
            gone,
            "no longer names this rule, or is gone",
            "` no longer names this rule, or is gone",
        ),
        (
            TESTS,
            &weaker,
            "This change edited that test",
            "An earlier test was edited: `",
        ),
        (
            "src/lib.rs",
            broken,
            "did not run: the code does not compile",
            "did not run",
        ),
        // Another test took its place, so only the reviewer has to look.
        (TESTS, &renamed, "", "A test is gone: `"),
    ] {
        let repo = Repo::new();
        repo.start("s");
        repo.write(path, text);
        let heard = repo.stop("s");
        match reason {
            "" => assert_eq!(heard, ""),
            _ => has(&heard, &[name, reason]),
        }
        let (good, page) = repo.summary();
        assert_eq!(good, reason.is_empty(), "{page}");
        has(&page, &["**Look here first**", summary, name]);
    }
}

#[test]
fn the_summary_lists_what_a_reviewer_should_see() {
    let repo = Repo::new();
    let (good, page) = repo.summary();
    assert!(good && page.contains("0 files changed"), "{page}");

    repo.git(&["checkout", "--quiet", "-b", "work"]);
    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    2 + 3\n}\n");
    repo.write("tests/more.rs", "#[test]\nfn it_is_new() {}\n");
    repo.write(
        TESTS,
        &GOOD.replace("#[test]\nfn other", "// Why.\n#[test]\nfn  other"),
    );
    let note = fs::read_to_string(repo.0.path().join(NOTE)).unwrap();
    repo.write(NOTE, &note.replace("5 steps", "about 5 steps"));
    let second = note
        .replace("220-001", "230-002")
        .replace("000001", "000002");
    repo.write("undercar/WA-01-01-01-230-002-two.md", &second);
    fs::remove_file(repo.0.path().join("src/valve.rs")).unwrap();
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "y"]);
    let (good, page) = repo.summary();
    assert!(good && !page.contains("#other"), "{page}");
    has(
        &page,
        &[
            "The rule WA-01-01-01-220-001 is edited: How fast?",
            "A file is deleted: `src/valve.rs`",
            "**Touched rules whose tests pass**\n\n- WA-01-01-01-220-001, 1 test: It starts with about 5",
            "**Touched rules that no test names**\n\n- WA-01-01-01-230-002: It starts",
            "**New tests**\n\n- `tests/more.rs#it_is_new`",
        ],
    );

    // A rule can also be archived or deleted.
    fs::remove_file(repo.0.path().join(NOTE)).unwrap();
    has(
        &repo.summary().1,
        &["The rule WA-01-01-01-220-001 is no longer in force"],
    );
}

#[test]
fn tests_that_could_not_run_are_no_success() {
    let repo = Repo::new();
    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    2 + 3\n}\n");
    let bin = tempfile::tempdir().unwrap();
    let mut find = Command::new("sh");
    let git = find.args(["-c", "command -v git"]).output().unwrap().stdout;
    let git = String::from_utf8(git).unwrap();
    std::os::unix::fs::symlink(git.trim(), bin.path().join("git")).unwrap();
    let summary = |path: &str| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
        let command = command.args(["check", "--summary"]).env("PATH", path);
        let command = command.env("UNDERCAR_HOME", repo.0.path().join(".git/home"));
        let command = command.env_remove("CARGO_TARGET_DIR");
        let out = command.current_dir(repo.0.path()).output().unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap())
    };
    let (code, page) = summary(bin.path().to_str().unwrap());
    assert_eq!(code, Some(3), "{page}");
    has(
        &page,
        &["Not complete: 1 test of touched rules could not run"],
    );
    let (code, page) = summary(&std::env::var("PATH").unwrap());
    assert_eq!(code, Some(0), "{page}");
    assert!(!page.contains("Not complete"), "{page}");
}

#[test]
fn a_unit_test_is_not_taken_for_one_of_the_same_name() {
    let module = |marker: &str, holds: bool| {
        format!(
            "#[cfg(test)]\nmod tests {{\n    {marker}\n    #[test]\n    fn holds() {{\n        assert!({holds});\n    }}\n}}\n"
        )
    };
    let named = format!("// {RULE}");
    for (own, other, good) in [(true, false, true), (false, true, false)] {
        let repo = Repo::new();
        repo.write(TESTS, "");
        repo.write("src/valve/mod.rs", &module(&named, own));
        fs::remove_file(repo.0.path().join("src/valve.rs")).unwrap();
        repo.write("src/hose.rs", &module("", other));
        let start = "mod hose;\nmod valve;\npub fn start() -> u8 {\n    5\n}\n";
        repo.write("src/lib.rs", start);
        repo.git(&["add", "."]);
        let (said, page) = repo.summary();
        assert_eq!(said, good, "{page}");
        has(
            &page,
            &[if good {
                "tests pass**"
            } else {
                "#holds` failed"
            }],
        );
    }
}

#[test]
fn a_unit_test_is_found_in_every_place_that_cargo_allows() {
    let test = |holds: bool| {
        format!(
            "#[cfg(test)]\nmod tests {{\n    // {RULE}\n    #[test]\n    fn holds() {{ assert!({holds}); }}\n}}\n"
        )
    };
    let twin = |holds| test(holds).replace(RULE, "Another");
    let crate_at = "[package]\nname = \"pump\"\nedition = \"2024\"\n";
    let bin = format!("{crate_at}[[bin]]\nname = \"s\"\npath = \"src/server.rs\"\n");
    let lib = "\npub fn start() -> u8 { 5 }\n";
    let main = |rest: String| format!("fn main() {{}}\n{rest}");
    let off = test(true).replace("cfg(test)", "cfg(any())");
    let cases: [(&[(&str, String)], i32); 12] = [
        (
            &[("Cargo.toml", bin), ("src/server.rs", main(test(true)))],
            0,
        ),
        (
            &[
                (
                    "src/lib.rs",
                    format!("#[cfg_attr(unix, path = \"unix.rs\")]\nmod imp;{lib}"),
                ),
                ("src/unix.rs", test(true)),
            ],
            0,
        ),
        (
            &[
                (
                    "src/lib.rs",
                    format!("mod q {{ include!(\"part.rs\"); }}{lib}"),
                ),
                ("src/part.rs", test(true)),
            ],
            0,
        ),
        (
            &[
                ("src/lib.rs", format!("mod r#type;{lib}")),
                ("src/type.rs", test(true)),
            ],
            0,
        ),
        (
            &[
                ("tests/common/mod.rs", test(true)),
                ("tests/pump.rs", "mod common;\n".into()),
            ],
            0,
        ),
        // Another program of the same package has a test of the same name.
        (
            &[
                ("src/lib.rs", lib.to_owned() + &test(true)),
                ("src/main.rs", main(twin(false))),
            ],
            0,
        ),
        (
            &[
                ("src/lib.rs", lib.to_owned() + &test(false)),
                ("src/main.rs", main(twin(true))),
            ],
            1,
        ),
        (
            &[
                ("src/lib.rs", lib.to_owned() + &off),
                ("src/main.rs", main(twin(true))),
            ],
            3,
        ),
        // Neither of two files is where its name says.
        (
            &[
                ("src/lib.rs", format!("mod r#type;\nmod r#match;{lib}")),
                ("src/type.rs", test(true)),
                ("src/match.rs", twin(false)),
            ],
            3,
        ),
        (
            &[
                (
                    "src/lib.rs",
                    format!(
                        "#[cfg_attr(unix, path = \"unix.rs\")]\n#[cfg_attr(windows, path = \"windows.rs\")]\nmod imp;{lib}"
                    ),
                ),
                ("src/windows.rs", test(true)),
                ("src/unix.rs", twin(true)),
            ],
            3,
        ),
        // Another package of the workspace has the same test in a file of the same name.
        (
            &[
                (
                    "Cargo.toml",
                    format!("{crate_at}[workspace]\nmembers = [\"sub\"]\n"),
                ),
                ("sub/Cargo.toml", crate_at.replace("pump", "sub")),
                ("sub/src/lib.rs", twin(false)),
                ("src/lib.rs", lib.to_owned() + &test(true)),
                (
                    ".undercar.toml",
                    SETTINGS.to_owned() + "\n[tools]\nchecks = [\"cargo test --workspace\"]\n",
                ),
            ],
            0,
        ),
        // The output of another test pushes the answer out.
        (
            &[
                ("src/lib.rs", lib.to_owned() + &test(true)),
                (
                    "src/main.rs",
                    main(twin(false).replace(
                        "{ assert",
                        "{ print!(\"{}\", \"x\".repeat(120_000)); assert",
                    )),
                ),
            ],
            3,
        ),
    ];
    for (files, code) in cases {
        let repo = Repo::new();
        repo.write(TESTS, "");
        for (path, text) in files {
            repo.write(path, text);
        }
        repo.git(&["add", "."]);
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
        let command = command
            .args(["check", "--summary"])
            .current_dir(repo.0.path());
        let command = command.env("UNDERCAR_HOME", repo.0.path().join(".git/home"));
        let out = command.env_remove("CARGO_TARGET_DIR").output().unwrap();
        let page = String::from_utf8(out.stdout).unwrap();
        assert!(page.contains(RULE), "{files:?} {page}");
        assert_eq!(out.status.code(), Some(code), "{files:?} {page}");
    }
}

#[test]
fn a_commit_alone_runs_no_test_again_and_any_change_does() {
    let repo = Repo::new();
    let runs = || {
        let (_, log) = repo.run(&["log", "--csv"], "");
        log.lines().filter(|l| l.contains(",passed,")).count()
    };
    repo.write("docs/text.md", "good\n");
    repo.write("run.sh", "#!/bin/sh\n");
    repo.start("s");
    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    2 + 3\n}\n");
    assert_eq!(repo.stop("s"), "");
    assert_eq!(runs(), 1);
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "y"]);
    assert_eq!(repo.stop("s"), "");
    assert_eq!(runs(), 1);
    // The rule names none of these files, but its test can read them.
    let mode = || {
        let path = repo.0.path().join("run.sh");
        let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        fs::set_permissions(path, mode).unwrap();
    };
    let changes: [&dyn Fn(); 5] = [
        &|| repo.write("docs/text.md", "better\n"),
        &|| repo.write("src/data.bin", "\0"),
        &|| repo.write("src/data.bin", "\0\0"),
        &mode,
        &|| {
            repo.git(&["init", "--quiet", "inner"]);
            repo.write("inner/x.txt", "x\n");
        },
    ];
    for (n, change) in changes.iter().enumerate() {
        change();
        assert_eq!(repo.stop("s"), "");
        assert_eq!(runs(), n + 2, "change {n}");
    }
}

#[test]
fn a_test_counts_that_only_the_rule_names() {
    let repo = Repo::new();
    let note = fs::read_to_string(repo.0.path().join(NOTE)).unwrap();
    let guard = format!("checked_by: [\"{TESTS}#other\"]\nfiles:");
    repo.write(NOTE, &note.replace("files:", &guard));
    repo.write(TESTS, &GOOD.replace("// WA-01-01-01-220-001\n", ""));
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "y"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.git(&["checkout", "--quiet", "-b", "work"]);
    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    12\n}\n");
    let (good, page) = repo.summary();
    assert!(!good && page.contains("#other` failed"), "{page}");
}

#[test]
fn node_runs_one_test_by_its_name() {
    let repo = Repo::new();
    for path in ["Cargo.toml", TESTS] {
        fs::remove_file(repo.0.path().join(path)).unwrap();
    }
    let test = "import test from 'node:test';\nimport assert from 'node:assert';\n// WA-01-01-01-220-001\ntest('adds (1) + \"one\"', () => {\n  assert.equal(1 + 1, 2);\n});\ntest('other', () => { throw 1; });\n";
    let package = "{\"type\": \"module\", \"scripts\": {\"test\": \"node --test\"}}";
    let path = "test/add.test.js";
    repo.write("package.json", package);
    for (text, said) in [
        (test.to_owned(), "1 test: It starts"),
        (test.replace("+ 1", "+ 2"), "adds (1) + \"one\"` failed: "),
        (
            test.replace("test('adds", "test.skip('adds"),
            "adds (1) + \"one\"` is skipped",
        ),
    ] {
        repo.write(path, &text);
        let (good, page) = repo.summary();
        assert_eq!(good, said.starts_with('1'), "{page}");
        has(&page, &[said]);
    }
}

#[test]
fn guidance_stops_nobody_and_a_new_rule_is_shown_to_the_reviewer() {
    let repo = Repo::new();
    let rule = fs::read_to_string(repo.0.path().join(NOTE)).unwrap();
    let guidance = rule.replace("-220-", "-530-") + "\n**Learned from:** 2026-12-01, too fast\n";
    fs::remove_file(repo.0.path().join(NOTE)).unwrap();
    repo.write(&NOTE.replace("-220-", "-530-"), &guidance);
    repo.write(TESTS, &GOOD.replace("-220-", "-530-"));
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "guidance"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.start("s");
    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    7\n}\n");
    assert_eq!(repo.stop("s"), "", "its test fails, but it is no rule");
    assert!(!repo.summary().1.contains("A new rule"));
    has(
        &repo.run(&["check", "--review"], "").1,
        &["To do otherwise for a stated reason is no fault"],
    );

    // The same note, made a rule.
    fs::remove_file(repo.0.path().join(NOTE.replace("-220-", "-530-"))).unwrap();
    repo.write(NOTE, &guidance.replace("-530-", "-220-"));
    let new = format!("- A new rule, {RULE}. Did a person ask for it? How fast?");
    has(&repo.summary().1, &["Look here first", &new]);
}

#[test]
fn a_reviewer_gets_the_change_its_rules_and_what_looks_wrong() {
    let repo = Repo::new();
    let review = || repo.run(&["check", "--review"], "");
    let none = "No review is needed";
    has(&review().1, &[none]);

    // A decision about two files, with an option that was rejected.
    let decision = "undercar/WA-01-01-01-520-001-valve.md";
    repo.write("src/valve.rs", "pub fn open() {}\n\npub fn close() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn shuts() {}\n}\n");
    repo.write(decision, "---\nid: 019b4794-4c05-7000-8000-000000000003\ncode: WA-01-01-01-520-001\ntitle: Why one valve?\nstatus: current\nby: agent\nfiles: [src/valve.rs]\n---\n\n# Why one valve?\n\nOne is enough for [the valve](../src/valve.rs).\n\n**Instead of:**\n\n- **Two valves:** they leak.\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "x"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);

    repo.write("README.md", "More words.\n");
    has(&review().1, &[none]);
    assert!(!repo.ran(), "so no test had to run");

    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    7\n}\n");
    repo.write("src/valve.rs", "pub fn open() {}\n");
    repo.write("src/`new.rs", "");
    // What looks wrong is for the reviewer, so the command itself succeeds.
    let (good, page) = review();
    assert!(good, "{page}");
    has(
        &page,
        &[
            "4 files changed",
            "`git diff ",
            "- `README.md`, new\n- `src/ new.rs`, new\n- `src/lib.rs`\n",
            "- For the rule WA-01-01-01-220-001, `tests/pump.rs#starts_slowly` failed: ",
            "- A test is gone: `src/valve.rs#",
            "\n- function `close` in `src/valve.rs`\n",
            "**Rules that must still hold**\n\n- It starts with 5 steps. The pump does. (undercar/WA-01-01-01-220-001-slow.md, 1 named test)",
            "- One is enough for the valve. (undercar/WA-01-01-01-520-001-valve.md) Rejected before: Two valves",
            "Change no file of the repository",
            "Give each thing that it asks for one line",
            "write \"Nothing found\"",
            // A review of files that are not committed names no commit alone.
            &format!(
                "\"Reviewed: {} and 4 files not committed yet, so later edits to them don't show\"",
                repo.head()
            ),
        ],
    );
    assert!(!page.contains("function `shuts`"), "{page}");

    // A deleted file needs no list of what was in it.
    fs::remove_file(repo.0.path().join("src/valve.rs")).unwrap();
    let (_, page) = review();
    has(&page, &["A file is deleted: `src/valve.rs`"]);
    assert!(!page.contains("No longer defined"), "{page}");
    repo.write("src/valve.rs", "pub fn open() {}\n");

    // Code that moved to another file is not gone.
    repo.write(
        "src/lib.rs",
        "pub fn start() -> u8 {\n    5\n}\n\npub fn close() {}\n",
    );
    let (_, page) = review();
    assert!(!page.contains("No longer defined"), "{page}");
    assert!(!page.contains("starts_slowly"), "{page}");

    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "y"]);
    has(&review().1, &[&format!("\"Reviewed: {}\"", repo.head())]);
}
