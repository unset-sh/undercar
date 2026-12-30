//! What Undercar says about a finished change, and when it holds an agent back.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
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
        (TESTS, ignored.as_str(), "is skipped", ") is skipped"),
        (
            TESTS,
            gone,
            "no longer names this rule, or is gone",
            ") no longer names this rule, or is gone",
        ),
        (
            TESTS,
            &weaker,
            "This change edited that test",
            "**An earlier test was changed,**",
        ),
        (
            "src/lib.rs",
            broken,
            "did not run: the code does not compile",
            "did not run",
        ),
        // Another test took its place, so only the reviewer has to look.
        (TESTS, &renamed, "", "**A test was removed,**"),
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
        has(&page, &["## Look here", summary, "starts_slowly`"]);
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
            "- **A rule was edited,** and every agent follows it: `WA-01-01-01-220-001: How fast?` (`undercar/",
            "- **A file was deleted**: `src/valve.rs`\n",
            "- **The tests of the rules it touches pass:** 1 test for 1 rule.",
            "- **1 rule that it touches has no test,**",
            "- **No review is named.**",
            "**Touched rules whose tests pass**\n\n- WA-01-01-01-220-001, 1 test: `It starts with about 5",
            "**Touched rules that no test names**\n\n- WA-01-01-01-230-002: `It starts",
            "**New tests**\n\n- `tests/more.rs#it_is_new`",
        ],
    );

    // A rule can also be archived or deleted.
    fs::remove_file(repo.0.path().join(NOTE)).unwrap();
    has(
        &repo.summary().1,
        &["**A rule no longer counts,** so agents stop following it: `WA-01-01-01-220-001: How"],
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
        &["**Not complete:** 1 test of touched rules could not run"],
    );
    let (code, page) = summary(&std::env::var("PATH").unwrap());
    assert_eq!(code, Some(0), "{page}");
    assert!(!page.contains("Not complete"), "{page}");
}

#[test]
fn a_test_whose_program_ends_too_early_is_no_success() {
    // It is still running when the first one has answered.
    let slow = "\n#[test]\nfn starts_slowly_too() {\n    std::thread::sleep(std::time::Duration::from_secs(5));\n}\n";
    for end in ["abort()", "exit(101)", "exit(0)"] {
        let repo = Repo::new();
        // A quiet Cargo does not name its programs, and a healthy one says nothing for another.
        repo.write(
            ".undercar.toml",
            &format!("{SETTINGS}[tools]\nchecks = [\"cargo test -q\"]\n"),
        );
        let more = GOOD.replace("starts_slowly", "starts_slowly_as_well");
        repo.write(
            "tests/zed.rs",
            &more.replace("\n#[test]\nfn other", "\n#[test]\nfn last"),
        );
        let late = format!(
            "    std::thread::spawn(|| {{\n        std::thread::sleep(std::time::Duration::from_millis(100));\n        std::process::{end}\n    }});\n    assert_eq"
        );
        repo.write(TESTS, &(GOOD.replacen("    assert_eq", &late, 1) + slow));
        let (good, page) = repo.summary();
        assert!(!good, "{page}");
        has(&page, &["its program ended before all of its tests did"]);
    }
}

#[test]
fn a_line_that_a_test_prints_ends_no_program() {
    let repo = Repo::new();
    let print = "    use std::io::Write;\n    writeln!(std::io::stderr(), \"\\nRunning migrations\").unwrap();\n    assert_eq";
    repo.write(TESTS, &GOOD.replacen("    assert_eq", print, 1));
    let (good, page) = repo.summary();
    assert!(good, "{page}");
}

#[test]
fn pytest_that_stops_by_itself_is_no_success() {
    if lacks("pytest") {
        return;
    }
    let repo = Repo::new();
    repo.write(PYTEST.0, PYTEST.1);
    repo.write(
        "test_pump.py",
        "# WA-01-01-01-220-001\ndef test_start():\n    assert 5 == 5\n",
    );
    let (good, page) = repo.summary();
    assert!(good, "{page}");
    repo.write(
        "conftest.py",
        "def pytest_sessionfinish(session):\n    session.exitstatus = 3\n",
    );
    let (good, page) = repo.summary();
    assert!(!good, "{page}");
    has(&page, &["pytest itself stopped with an error"]);
}

#[test]
fn a_summary_without_the_rules_is_not_complete() {
    let repo = Repo::new();
    repo.git(&["rm", "--quiet", "-r", "undercar"]);
    repo.write(
        ".undercar.toml",
        &format!("branch = \"undercar\"\n{SETTINGS}"),
    );
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "Move the notes"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    2 + 3\n}\n");
    let (good, page) = repo.summary();
    assert!(!good, "{page}");
    has(&page, &["**The rules are unknown,**"]);
    has(
        &repo.run(&["check", "--review"], "").1,
        &["**The rules are unknown,**"],
    );
    // The notes alone don't say which rules a person approved.
    repo.git(&["update-ref", "refs/undercar/notes", "HEAD"]);
    let (good, page) = repo.summary();
    assert!(!good, "{page}");
    has(&page, &["**The rules are unknown,**"]);
}

#[test]
fn broken_settings_are_said_once_and_never_read_as_none() {
    let repo = Repo::new();
    let edit = json!({ "tool_name": "Edit", "tool_input": { "file_path": "src/lib.rs" } });
    repo.write(".undercar.toml", &format!("{SETTINGS}x = [\n"));
    let said = repo.event("a", "PreToolUse", edit.clone());
    has(
        &said,
        &["WARNING: .undercar.toml cannot be read", "in line"],
    );
    assert_eq!(repo.event("a", "PreToolUse", edit.clone()), "");
    assert_eq!(repo.stop("a"), "");

    // An agent that breaks them with its last edit hears it when it wants to stop.
    repo.write(".undercar.toml", SETTINGS);
    repo.start("b");
    let path = repo.0.path().join(".undercar.toml");
    fs::write(&path, [SETTINGS.as_bytes(), b"# caf\xe9\n"].concat()).unwrap();
    has(&repo.stop("b"), &["cannot be read"]);
    // A call of Undercar that fails because of it is no repair.
    let mut call = Command::new(env!("CARGO_BIN_EXE_undercar"));
    let call = call.args(["check"]).current_dir(repo.0.path());
    let call = call.env("UNDERCAR_HOME", repo.0.path().join(".git/home"));
    assert!(
        !call
            .env("CLAUDE_CODE_SESSION_ID", "b")
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(repo.stop("b"), "");
    assert_eq!(repo.run(&["check"], ""), (false, String::new()));

    // A commit that repairs them can be checked.
    repo.git(&["commit", "--quiet", "-am", "Break them"]);
    repo.write(".undercar.toml", SETTINGS);
    let since = repo.run(&["check", "--since", "HEAD"], "");
    has(&since.1, &["only what is new since"]);

    // Once repaired, the session goes on as if nothing had been. Another fault is said again.
    has(&repo.event("a", "PreToolUse", edit.clone()), &[RULE]);
    repo.write(".undercar.toml", &format!("{SETTINGS}x = [\n"));
    has(
        &repo.event("a", "PreToolUse", edit.clone()),
        &["cannot be read"],
    );
    #[cfg(unix)]
    {
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink("nowhere", &path).unwrap();
        has(&repo.event("c", "PreToolUse", edit), &["cannot be read"]);
    }
}

#[cfg(unix)]
#[test]
fn linked_settings_count() {
    let repo = Repo::new();
    repo.git(&["mv", ".undercar.toml", "settings.toml"]);
    std::os::unix::fs::symlink("settings.toml", repo.0.path().join(".undercar.toml")).unwrap();
    std::os::unix::fs::symlink("../src/lib.rs", repo.0.path().join("undercar/README.md")).unwrap();
    let (good, page) = repo.run(&["check"], "");
    assert!(
        page.contains("run undercar codes --write") && !page.contains("README.md:"),
        "{good} {page}"
    );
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
                "`holds` (`src/valve/mod.rs:3`) failed"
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
fn a_test_runs_again_only_if_something_its_rule_names_changed() {
    let repo = Repo::new();
    let runs = || {
        let (_, log) = repo.run(&["log", "--csv"], "");
        let ran = |l: &&str| l.contains(",passed,") || l.contains(",failed,");
        log.lines().filter(ran).count()
    };
    repo.write("docs/text.md", "good\n");
    repo.start("s");
    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    2 + 3\n}\n");
    assert_eq!(repo.stop("s"), "");
    assert_eq!(runs(), 1);
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "y"]);
    assert_eq!(repo.stop("s"), "");
    assert_eq!(runs(), 1);
    // The rule names none of these.
    repo.write("docs/text.md", "better\n");
    repo.write("src/valve.rs", "pub fn open() {}\n");
    assert_eq!(repo.stop("s"), "");
    assert_eq!(runs(), 1);
    // Its file, its test, its own text and what builds the test.
    let note = fs::read_to_string(repo.0.path().join(NOTE)).unwrap();
    let cargo = "[package]\nname = \"pump\"\nedition = \"2024\"\nversion = \"0.2.0\"\n";
    let changes = [
        (
            "src/lib.rs",
            "pub fn start() -> u8 {\n    1 + 4\n}\n".into(),
        ),
        (TESTS, format!("{GOOD}\n#[test]\nfn more() {{}}\n")),
        (NOTE, format!("{note}\nMore.\n")),
        ("Cargo.toml", cargo.into()),
    ];
    for (n, (path, text)) in changes.iter().enumerate() {
        repo.write(path, text);
        assert_eq!(repo.stop("s"), "", "{path}");
        assert_eq!(runs(), n + 2, "{path}");
    }
    // After a failure, any change can be the repair, and once it holds again the test rests.
    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    7\n}\n");
    assert!(repo.stop("s").contains("failed"));
    repo.write("docs/text.md", "best\n");
    repo.stop("s");
    assert_eq!(runs(), 7);
    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    5\n}\n");
    repo.stop("s");
    repo.write("docs/text.md", "last\n");
    repo.stop("s");
    assert_eq!(runs(), 8);
}

#[test]
fn a_test_runs_again_for_every_kind_of_file_that_its_rule_names() {
    let repo = Repo::new();
    let runs = || {
        let (_, log) = repo.run(&["log", "--csv"], "");
        log.lines().filter(|l| l.contains(",passed,")).count()
    };
    let note = fs::read_to_string(repo.0.path().join(NOTE)).unwrap();
    let files = "files: [src/lib.rs, docs/text.md, assets, \"src/twice.rs#same\"]";
    let named = note.replace("files: [src/lib.rs]", files);
    assert_ne!(named, note);
    repo.write(NOTE, &named);
    repo.start("s");
    repo.write("src/lib.rs", "pub fn start() -> u8 {\n    2 + 3\n}\n");
    assert_eq!(repo.stop("s"), "");
    assert_eq!(runs(), 1);
    let changes = [
        ("docs/text.md", "better\n"),
        ("assets/a.bin", "\0\u{1}"),
        ("assets/a.bin", "\0\u{2}"),
        ("src/twice.rs", "fn same() {}\nmod a { fn same() {} }\n"),
        ("src/twice.rs", "fn same() {}\nmod b { fn same() {} }\n"),
        // Whatever the rule names, these can decide how a test runs.
        ("vite.config.ts", "export default {}\n"),
        ("pytest.ini", "[pytest]\n"),
        ("data/pumps.csv", "1\n"),
    ];
    for (n, (path, text)) in changes.iter().enumerate() {
        repo.write(path, text);
        repo.stop("s");
        assert_eq!(runs(), n + 2, "{path}");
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
    assert!(
        !good && page.contains("`other` (`tests/pump.rs:6`) failed"),
        "{page}"
    );
}

#[test]
fn a_rewritten_test_names_the_note_that_it_checks() {
    let repo = Repo::new();
    let decision = NOTE.replace("-220-", "-520-");
    let note = fs::read_to_string(repo.0.path().join(NOTE)).unwrap();
    // The code of the rule stands in one test, and the decision names the other one.
    let other = note
        .replace("220-001", "520-001")
        .replace("000001", "000002")
        .replace("How fast?", "Why so slow?")
        .replace(
            "files:",
            &format!("checked_by: [\"{TESTS}#other\"]\nfiles:"),
        );
    repo.write(&decision, &other);
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "y"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let check = || repo.run(&["check", "--since", "HEAD"], "").1;
    let review = || repo.run(&["check", "--review"], "").1;
    let silent = |why: &str| {
        for text in [check(), review(), repo.summary().1] {
            assert!(!text.contains("that it checked"), "{why}:\n{text}");
        }
    };
    silent("nothing changed");

    let rewritten = GOOD.replace("5,", "7,").replace("< 9", "> 9");
    repo.write(TESTS, &rewritten);
    has(
        &check(),
        &[
            "\nTEST CHANGED OR GONE, but not the note that it checked. ",
            &format!("\n  {NOTE} (WA-01-01-01-220-001: How fast?)\n      {TESTS}#starts_slowly\n"),
            &format!("\n  {decision} (WA-01-01-01-520-001: Why so slow?)\n      {TESTS}#other\n"),
        ],
    );
    has(
        &review(),
        &[
            "the note that it checked is as before",
            &format!("WA-01-01-01-220-001: How fast? ({TESTS}#starts_slowly)"),
        ],
    );
    has(
        &repo.summary().1,
        &["**A test was changed or removed, but not the note that it checked.**"],
    );

    // Whoever changed the note too has thought of it.
    repo.write(NOTE, &note.replace("5 steps", "7 steps"));
    let text = check();
    assert!(!text.contains("#starts_slowly"), "{text}");
    has(&text, &["#other"]);
    repo.write(NOTE, &note);

    // Neither a comment nor one more line takes back what the test asked for.
    repo.write(
        TESTS,
        &GOOD.replace("    assert", "    // Why.\n    assert"),
    );
    silent("a comment");
    let more = "\"too fast\");\n";
    let more = GOOD.replace(more, &format!("{more}    assert!(true);\n"));
    repo.write(TESTS, &more);
    silent("one more line");

    repo.write(TESTS, &GOOD.replace("starts_slowly", "starts_calmly"));
    silent("a new name");
    repo.write(TESTS, &GOOD.replace("#[test]", "#[test]\n#[ignore]"));
    silent("only switched off");
    repo.write(
        TESTS,
        &format!("mod new {{\n#[test]\nfn other() {{}}\n}}\n{GOOD}"),
    );
    silent("another one with the same name");
    let named = [
        rewritten.replace("starts_slowly", "starts_calmly"),
        rewritten.replace("#[test]", "#[test]\n#[ignore]"),
        GOOD.replace("#[test]", "#[test]\n#[ignore]")
            .replace("    assert", "    let odd = 1;\n    assert"),
        String::new(),
    ];
    for text in named {
        repo.write(TESTS, &text);
        has(&check(), &["(WA-01-01-01-220-001: How fast?)"]);
    }

    // A note that no longer counts asks for nothing.
    repo.write(TESTS, &rewritten);
    for (path, text) in [(NOTE, &note), (decision.as_str(), &other)] {
        repo.write(path, &text.replace("status: current", "status: superseded"));
    }
    silent("old notes");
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
        (test.to_owned(), "1 test: `It starts"),
        (
            test.replace("+ 1", "+ 2"),
            "(`test/add.test.js:3`) failed: ",
        ),
        (
            test.replace("test('adds", "test.skip('adds"),
            "(`test/add.test.js:3`) is skipped",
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
    let new = "- **A new rule,** which every agent will follow. Did a person ask for it?";
    let new = format!("## Look here\n\n{new} `{RULE}: How fast?`");
    has(&repo.summary().1, &[&new]);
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
            "If only tests do, that is a finding",
            "write \"Nothing found\"",
            "name what you couldn't check",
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

#[test]
fn a_new_test_is_a_proof_only_if_the_old_code_fails_it() {
    let repo = Repo::new();
    let inside = |extra: &str| {
        format!(
            "pub fn open() -> u8 {{\n    1\n}}\n\n#[cfg(test)]\nmod tests {{\n    use super::*;\n{extra}}}\n"
        )
    };
    repo.write("src/valve.rs", &inside(""));
    repo.write(
        "src/lib.rs",
        "pub mod valve;\npub fn start() -> u8 {\n    5\n}\n",
    );
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "x"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);

    repo.write(
        "src/lib.rs",
        "pub mod valve;\npub fn start() -> u8 {\n    5\n}\npub fn stop() -> u8 {\n    0\n}\n",
    );
    let test = "    #[test]\n    fn opens_wide() {\n        assert_eq!(open(), 2);\n    }\n";
    repo.write("src/valve.rs", &inside(test).replace("    1\n", "    2\n"));
    repo.write(
        "tests/wide.rs",
        "#[test]\nfn is_wide() {\n    assert_eq!(pump::valve::open(), 2);\n}\n#[test]\nfn is_useless() {\n    assert!(true);\n}\n",
    );
    repo.write(
        "tests/stop.rs",
        "#[test]\nfn stops() {\n    assert_eq!(pump::stop(), 0);\n}\n",
    );
    // It needs a file that Git ignores, so it fails in any copy.
    repo.write(".gitignore", "target\nCargo.lock\nlocal.txt\n");
    repo.write("local.txt", "x");
    repo.write(
        "tests/local.rs",
        "#[test]\nfn reads() {\n    assert!(std::path::Path::new(\"local.txt\").exists());\n}\n",
    );
    let status = || {
        let mut git = Command::new("git");
        let git = git.current_dir(repo.0.path());
        let out = git.args(["status", "--porcelain"]).output().unwrap();
        let refs = Command::new("git")
            .current_dir(repo.0.path())
            .args(["for-each-ref"])
            .output()
            .unwrap();
        [out.stdout, refs.stdout].concat()
    };
    let before = status();
    let (good, page) = repo.summary();
    assert!(good && status() == before, "{page}");
    has(
        &page,
        &[
            "- **2 new or changed tests failed on the old code and passed on the new:** `opens_wide` (`src/valve.rs:8`), `is_wide` (`tests/wide.rs:1`). Undercar ran both.",
            "- **1 new or changed test passed on the old code too,** which is no proof that this change works: `is_useless` (`tests/wide.rs:5`).",
            "- **1 new or changed test could not be tried on the old code,** because it may lack something that they need: `stops`",
            "- `tests/local.rs#reads`: `in a copy it does not pass with the new code: ",
        ],
    );
    assert!(!page.contains("No test is new"), "{page}");

    // Without a change of the code there is nothing to prove.
    repo.git(&["checkout", "--quiet", "src"]);
    fs::remove_file(repo.0.path().join("tests/stop.rs")).unwrap();
    assert!(!repo.summary().1.contains("old code"));
    // And code without a test is no proof either.
    fs::remove_file(repo.0.path().join("tests/wide.rs")).unwrap();
    fs::remove_file(repo.0.path().join("tests/local.rs")).unwrap();
    repo.write("src/valve.rs", &inside("").replace("    1\n", "    2\n"));
    has(&repo.summary().1, &["**No test is new or changed,**"]);
}

#[test]
fn what_needs_eyes_links_to_its_lines_and_later_changes_are_named() {
    let repo = Repo::new();
    let web = "https://github.com/org/water";
    repo.git(&["remote", "add", "origin", &format!("{web}.git")]);
    repo.write(
        "package.json",
        "{\n  \"dependencies\": {\n    \"left\": \"1\"\n  }\n}\n",
    );
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "x"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let full = || {
        let mut git = Command::new("git");
        let git = git.current_dir(repo.0.path()).args(["rev-parse", "HEAD"]);
        let out = String::from_utf8(git.output().unwrap().stdout).unwrap();
        out.trim().to_owned()
    };
    let base = full();

    // One test is gone, and one only checks more.
    let text = GOOD.split("#[test]\nfn other").next().unwrap();
    repo.write(TESTS, &text.replace(";\n}", ";\n    pump::start();\n}"));
    repo.write(
        "Cargo.toml",
        "[package]\nname = \"pump\"\nedition = \"2024\"\n\n[target.'cfg(windows)'.dependencies]\nwin = \"1\"\n",
    );
    repo.write(
        "package.json",
        "{\n  \"dependencies\": {\n    \"left\": \"2\",\n    \"@org/right\": \"1\"\n  }\n}\n",
    );
    repo.write("db/migrations/1 a.sql", "drop table x;\n");
    repo.write(".github/workflows/ci.yml", "on: push\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "y"]);
    let head = full();
    let (_, page) = repo.summary();
    let at = format!("{web}/blob/{head}");
    has(
        &page,
        &[
            // The first is the path as SHA-256, as GitHub names a file in a comparison.
            &format!(
                "**A test was removed,** so nothing may notice if this breaks: [`other`]({web}/compare/{base}...{head}#diff-"
            ),
            "L7-L10)",
            &format!(
                "**Stored data changes,** which can be hard to undo: [`db/migrations/1 a.sql`]({at}/db/migrations/1%20a.sql)"
            ),
            &format!(
                "**New code from outside** comes in: [`win`]({at}/Cargo.toml#L6), [`@org/right`]({at}/package.json#L4)"
            ),
            &format!(
                "**What runs by itself** was changed: [`.github/workflows/ci.yml`]({at}/.github/workflows/ci.yml)"
            ),
            "**Earlier tests that only got more lines**\n\n- `tests/pump.rs#starts_slowly`",
        ],
    );
    assert!(!page.contains("**An earlier test was changed"), "{page}");

    let reviewed = |commit: &str| {
        repo.run(&["check", "--summary", "--reviewed", commit], "")
            .1
    };
    let short = &head[..7];
    has(
        &reviewed(&head),
        &[&format!(
            "- **Reviewed at {short},** and no code changed since."
        )],
    );
    // Both sides changed a file, and nobody edited it here after the review.
    repo.git(&["checkout", "--quiet", "-b", "theirs", &base]);
    repo.write(TESTS, &format!("// Top.\n\n{GOOD}"));
    repo.git(&["commit", "--quiet", "-am", "theirs"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.git(&["checkout", "--quiet", "main"]);
    repo.git(&["merge", "--quiet", "-m", "merge", "theirs"]);
    let page = reviewed(&head);
    has(
        &page,
        &[&format!(
            "- **1 file changed after the review** of {short} only through a merge: [`tests/pump.rs`]"
        )],
    );
    assert!(!page.contains("edited after the review"), "{page}");

    repo.write("README.md", "Words.\n");
    repo.write("db/migrations/1 a.sql", "drop table y;\n");
    has(
        &reviewed(&head),
        &[
            &format!("- **1 file edited after the review** of {short}: `db/migrations/1 a.sql`.\n"),
            "- **2 files not committed,**",
        ],
    );
    assert!(
        reviewed("nothing").is_empty(),
        "an unknown commit is an error"
    );
}

#[test]
fn the_copy_reaches_nothing_outside_and_no_leftover_makes_a_proof() {
    let repo = Repo::new();
    let outside = tempfile::tempdir().unwrap();
    let kept = outside.path().join("kept.rs");
    fs::write(&kept, "precious").unwrap();
    fs::create_dir(outside.path().join("folder")).unwrap();
    let other = outside.path().join("folder/data.rs");
    fs::write(&other, "precious").unwrap();
    let link = |to: &std::path::Path, at: &str| {
        std::os::unix::fs::symlink(to, repo.0.path().join(at)).unwrap();
    };
    link(&kept, "src/a.rs");
    link(&outside.path().join("folder"), "tests/data");
    link(&outside.path().join("folder"), "src/gone");
    let two = |value: u8, first: &str, second: &str| {
        format!(
            "pub fn wide() -> u8 {{\n    {value}\n}}\n#[cfg(test)]\nmod one {{\n{first}}}\n#[cfg(test)]\nmod two {{\n    #[test]\n    fn second() {{\n        assert!(crate::two::wide() {second});\n    }}\n}}\n"
        )
    };
    repo.write("src/two.rs", &two(1, "", "> 0"));
    let lib = "pub mod two;\npub fn start() -> u8 {\n    5\n}\n";
    repo.write("src/lib.rs", lib);
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "x"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);

    for at in ["src/a.rs", "tests/data", "src/gone"] {
        fs::remove_file(repo.0.path().join(at)).unwrap();
    }
    repo.write(
        "src/a.rs",
        "#[cfg(test)]\nmod tests {\n    #[test]\n    fn in_a() {}\n}\n",
    );
    repo.write("tests/data/data.rs", "// New.\n");
    repo.write("src/gone/data.rs", "// New.\n");
    repo.write("src/lib.rs", &format!("mod a;\n{lib}"));
    let first = "    #[test]\n    fn first() {}\n";
    repo.write("src/two.rs", &two(2, first, "== 2"));
    // It fails once, whatever the code does.
    repo.write(".gitignore", "target\nCargo.lock\nmade\n");
    repo.write(
        "tests/twice.rs",
        "#[test]\nfn twice() {\n    let there = std::path::Path::new(\"made\").exists();\n    std::fs::write(\"made\", \"\").unwrap();\n    assert!(there);\n}\n",
    );
    // It only needs a file that is new, which comes with it.
    repo.write("words.txt", "x");
    repo.write(
        "tests/words.rs",
        "#[test]\nfn reads() {\n    std::fs::read(\"words.txt\").unwrap();\n}\n",
    );
    let page = repo.summary().1;
    assert_eq!(fs::read_to_string(&kept).unwrap(), "precious", "{page}");
    assert_eq!(fs::read_to_string(&other).unwrap(), "precious", "{page}");
    has(
        &page,
        &[
            "**1 new or changed test failed on the old code and passed on the new:** `second` (",
            "- `tests/twice.rs#twice`: `in a copy it does not pass with the new code: ",
            "passed on the old code too,** which is no proof that this change works: `first` (`src/two.rs:6`)",
            "#reads`: `it passes on the old code once the new files with data are there`",
        ],
    );
}

#[test]
fn a_test_that_only_calls_something_new_is_no_proof_in_other_languages() {
    if lacks("node") {
        return;
    }
    let repo = Repo::new();
    repo.write(
        "package.json",
        "{ \"type\": \"module\", \"scripts\": { \"test\": \"node --test\" } }\n",
    );
    repo.write("wide.js", "export const wide = () => 1;\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "x"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.write(
        "wide.js",
        "export const wide = () => 2;\nexport const more = () => 0;\n",
    );
    let head = "import assert from 'node:assert';\nimport { test } from 'node:test';\n";
    repo.write(
        "wide.test.js",
        &format!("{head}import * as all from './wide.js';\ntest('is wide', () => {{\n  assert.equal(all.wide(), 2);\n}});\ntest('calls', () => {{\n  all.more();\n}});\n"),
    );
    repo.write(
        "more.test.js",
        &format!(
            "{head}import {{ more }} from './wide.js';\ntest('loads', () => {{\n  more();\n}});\n"
        ),
    );
    has(
        &repo.summary().1,
        &[
            "**1 new or changed test failed on the old code and passed on the new:** `is wide` (",
            "**2 new or changed tests could not be tried on the old code,** because it may lack something that they need: `loads` (`more.test.js:4`), `calls` (`wide.test.js:7`).",
        ],
    );
}

#[test]
fn nothing_that_weakens_a_check_hides_and_nothing_breaks_the_page() {
    let repo = Repo::new();
    repo.git(&["remote", "add", "origin", "git@github.com:org/water.git"]);
    let note = fs::read_to_string(repo.0.path().join(NOTE)).unwrap();
    let odd = note.replace(
        "It starts with 5 steps.",
        "It writes `</details>` and `<!--` 5 times.",
    );
    repo.write(NOTE, &odd);
    let second = odd
        .replace("220-001", "220-002")
        .replace("000001", "000002");
    repo.write("undercar/WA-01-01-01-220-002-two.md", &second);
    let both = GOOD.replacen("// ", "// WA-01-01-01-220-002 ", 1);
    repo.write(TESTS, &both);
    repo.write("other.rs", "a\n");
    repo.write("a.bin", "\0a");
    repo.write(
        "package.json",
        "{\n  \"scripts\": {\n    \"eslint\": \"eslint .\"\n  }\n}\n",
    );
    repo.write("tsconfig.json", "{\n  \"strict\": true\n}\n");
    repo.write("go.mod", "module x\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "x"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);

    let early = both.replace("    assert_eq", "    if true { return; }\n    assert_eq");
    repo.write(TESTS, &early);
    repo.write(
        "package.json",
        "{\n  \"scripts\": {\n    \"eslint\": \"eslint .\"\n  },\n  \"devDependencies\": {\n    \"eslint\": \"1\"\n  }\n}\n",
    );
    repo.write("tsconfig.json", "{\n  \"strict\": false\n}\n");
    repo.write(
        "go.mod",
        "module x\n\nrequire (\n\texample.org/a v1.2.3\n)\n",
    );
    repo.write("other.rs", "b\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "y"]);
    let reviewed = repo.head();
    repo.write("other.rs", "a\n");
    repo.write("a.bin", "\0b");
    repo.git(&["commit", "--quiet", "-am", "z"]);
    let page = repo
        .run(&["check", "--summary", "--reviewed", &reviewed], "")
        .1;
    let (_, folded) = page.split_once("</summary>").unwrap();
    // GitHub takes nothing in a code span for a tag.
    let bare = folded.split('`').step_by(2).collect::<String>();
    assert_eq!(bare.matches("</details>").count(), 1, "{page}");
    assert!(!bare.contains("<!--"), "{page}");
    has(
        &page,
        &[
            "**An earlier test was changed,** so it may allow what it caught before: [`starts_slowly`](",
            "/package.json#L6)",
            "/go.mod#L4)",
            "**The settings of a check were changed,** so it may let more through: [`tsconfig.json`](",
            "/tsconfig.json#L2)",
            "**The tests of the rules it touches pass:** 1 test for 2 rules.",
            &format!("**2 files edited after the review** of {reviewed}: [`a.bin`]("),
            "[`other.rs`](",
        ],
    );

    repo.write(TESTS, &both.replacen("#[test]", "#[test]\n#[ignore]", 1));
    repo.git(&["commit", "--quiet", "-am", "w"]);
    has(
        &repo.summary().1,
        &[
            "- **A test of the rule WA-01-01-01-220-001 is not in order:** [`starts_slowly`](https://github.com/org/water/blob/",
        ],
    );
}

/// A repository of these files, with others as the work on top of them.
fn worked(before: &[(&str, &str)], after: &[(&str, &str)]) -> Repo {
    let repo = Repo::new();
    for (path, text) in before {
        repo.write(path, text);
    }
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "--allow-empty", "-m", "before"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    for (path, text) in after {
        repo.write(path, text);
    }
    repo
}

#[test]
fn no_program_in_the_copy_writes_through_a_link_or_into_the_checkout() {
    let repo = Repo::new();
    let root = repo.0.path().canonicalize().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("made");
    let text = "Kept.\n";
    repo.write("locks/kept", text);
    repo.write("conf/a", "a\n");
    std::os::unix::fs::symlink(root.join("locks/kept"), root.join("into")).unwrap();
    std::os::unix::fs::symlink(&target, root.join("broken")).unwrap();
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "before"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.write(
        "src/lib.rs",
        "pub fn start() -> u8 {\n    5\n}\npub fn n() -> u8 {\n    1\n}\n",
    );
    fs::remove_dir_all(root.join("conf")).unwrap();
    // A folder that is a file now.
    repo.write("conf", "b\n");
    repo.write(
        "tests/writes.rs",
        "use std::{fs, process::Command};\n#[test]\nfn writes() {\n    let _ = fs::write(\"into\", \"x\");\n    let _ = fs::write(\"broken\", \"x\");\n    let _ = Command::new(\"git\").args([\"push\", \"origin\", \"HEAD:refs/heads/copied\"]).status();\n    let _ = fs::remove_dir_all(\".git\");\n    assert_eq!(fs::read_to_string(\"conf\").unwrap_or_default(), \"b\\n\", \"no file\");\n}\n",
    );
    let page = repo.summary().1;
    assert_eq!(
        fs::read_to_string(root.join("locks/kept")).unwrap(),
        text,
        "{page}"
    );
    assert!(!target.exists(), "{page}");
    let mut git = Command::new("git");
    let refs = git
        .current_dir(&root)
        .args(["for-each-ref"])
        .output()
        .unwrap();
    assert!(!String::from_utf8(refs.stdout).unwrap().contains("copied"));
}

#[test]
fn the_copy_is_gone_and_its_programs_end_when_undercar_is_stopped() {
    let says = tempfile::tempdir().unwrap().keep().join("says");
    let test = format!(
        "#[test]\nfn slow() {{\n    std::fs::write({says:?}, std::process::id().to_string()).unwrap();\n    std::thread::sleep(std::time::Duration::from_secs(300));\n}}\n"
    );
    let repo = worked(
        &[],
        &[
            ("src/lib.rs", "pub fn start() -> u8 {\n    2 + 3\n}\n"),
            ("tests/slow.rs", &test),
        ],
    );
    let place = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_undercar"))
        .args(["check", "--summary"])
        .current_dir(repo.0.path())
        .env("UNDERCAR_HOME", repo.0.path().join(".git/home"))
        .env("TMPDIR", place.path())
        .env_remove("CARGO_TARGET_DIR")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let wait = |done: &dyn Fn() -> bool| {
        (0..1200).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            done()
        })
    };
    let id = || fs::read_to_string(&says).unwrap_or_default();
    assert!(wait(&|| !id().is_empty()), "the test never started");
    child.kill().unwrap();
    child.wait().unwrap();
    let runs = || {
        let mut kill = Command::new("kill");
        let kill = kill.args(["-0", &id()]).stderr(Stdio::null());
        kill.status().unwrap().success()
    };
    let left = || {
        let all = fs::read_dir(place.path()).unwrap().flatten();
        let names = all.map(|e| e.file_name().to_string_lossy().into_owned());
        names.filter(|n| n.starts_with("undercar-proof-")).count()
    };
    assert!(wait(&|| left() == 0), "the copy stays");
    assert!(wait(&|| !runs()), "the test goes on");
    fs::remove_dir_all(says.parent().unwrap()).unwrap();
}

#[test]
fn rust_modules_are_told_apart_by_their_whole_path() {
    let code = |value: u8, inner: &str, outer: &str| {
        format!(
            "pub mod valve {{\n    pub fn open() -> u8 {{\n        {value}\n    }}\n    #[cfg(test)]\n    mod tests {{\n        #[test]\n        fn wide() {{\n            assert!(super::open() {inner});\n        }}\n    }}\n}}\npub fn start() -> u8 {{\n    5\n}}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn wide() {{\n        assert!(crate::valve::open() {outer});\n    }}\n}}\n"
        )
    };
    let it = |value: &str| {
        format!("#[test]\nfn holds() {{\n    assert_eq!(pump::valve::open(), {value});\n}}\n")
    };
    let repo = worked(
        &[("src/lib.rs", &code(1, "> 0", "> 0"))],
        &[
            ("src/lib.rs", &code(2, "== 2", "> 1")),
            // Cargo builds these three into one program.
            ("tests/it/main.rs", "mod x;\nmod y;\n"),
            ("tests/it/x.rs", &it("2")),
            ("tests/it/y.rs", &it("1 + 1")),
        ],
    );
    has(
        &repo.summary().1,
        &["**4 new or changed tests failed on the old code and passed on the new:**"],
    );
}

#[test]
fn python_counts_only_an_assertion_that_failed() {
    if lacks("pytest") {
        return;
    }
    let head = "import os, lib\n";
    let tests = "def test_real():\n    assert lib.f(1) == 2\n\ndef test_argument():\n    lib.g(1, 2)\n\ndef test_key():\n    lib.D['new']\n\ndef test_missing():\n    lib.h()\n\ndef test_data():\n    assert os.path.exists('words.txt')\n\nclass TestReal:\n    def test_same(self):\n        assert lib.f(1) == 2\n\nclass TestUseless:\n    def test_same(self):\n        pass\n";
    let repo = worked(
        &[
            ("pyproject.toml", "[tool.pytest.ini_options]\n"),
            (
                "python/lib.py",
                "D = {}\n\ndef f(x):\n    return 1\n\ndef g(x):\n    pass\n",
            ),
        ],
        &[
            (
                "python/lib.py",
                "D = {'new': 1}\n\ndef f(x):\n    return 2\n\ndef g(x, y):\n    pass\n\ndef h():\n    pass\n",
            ),
            ("test_lib.py", &format!("{head}{tests}")),
            ("words.txt", "x\n"),
        ],
    );
    let page = repo.summary().1;
    if page.contains("no pytest command is known") {
        panic!("{page}");
    }
    has(
        &page,
        &[
            "**2 new or changed tests failed on the old code and passed on the new:** `test_real` (`test_lib.py:2`), `test_same` (`test_lib.py:18`)",
            "`test_lib.py#test_data`: `it passes on the old code once the new files with data are there`",
            "**1 new or changed test stopped on the old code before an assertion failed, and passed on the new:** `test_key`",
            "**2 new or changed tests could not be tried on the old code,**",
        ],
    );
}

#[test]
fn a_product_folder_named_after_tests_is_code() {
    let lib = |value: u8| format!("pub fn run() -> u8 {{\n    {value}\n}}\n");
    let manifest = "[package]\nname = \"runner\"\nedition = \"2024\"\n[workspace]\n";
    let test = "#[test]\nfn runs() {\n    assert_eq!(runner::run(), 2);\n}\n";
    let before = [
        ("test-runner/Cargo.toml", manifest),
        ("test-runner/src/lib.rs", &lib(1)),
    ];
    let repo = worked(
        &before,
        &[
            ("test-runner/src/lib.rs", &lib(2)),
            ("test-runner/tests/runs.rs", test),
        ],
    );
    has(
        &repo.summary().1,
        &["**1 new or changed test failed on the old code and passed on the new:** `runs`"],
    );
    let repo = worked(&before, &[("test-runner/src/lib.rs", &lib(2))]);
    has(&repo.summary().1, &["**No test is new or changed,**"]);
}

#[test]
fn a_longer_assertion_or_a_lost_twin_is_shown() {
    let old = "#[test]\nfn sum() {\n    assert!(\n        pump::start() == 5\n    );\n}\nmod one {\n    #[test]\n    fn twin() {\n        assert!(true);\n    }\n}\nmod two {\n    #[test]\n    fn twin() {\n        assert!(true);\n    }\n}\n";
    let new = old.replace("== 5\n", "== 5\n        || true\n");
    let new = new.split("mod one").next().unwrap().to_owned()
        + "mod two"
        + old.split("mod two").nth(1).unwrap();
    let js = "test('adds', () => {\n  assert(1);\n});\n";
    let repo = worked(
        &[
            ("tests/sum.rs", old),
            ("a.test.js", js),
            ("package.json", "{ \"jest\": { \"bail\": 1 } }\n"),
            ("pyproject.toml", "[build-system]\nrequires = []\n"),
        ],
        &[
            ("tests/sum.rs", &new),
            ("a.test.js", &js.replace("});", "}, { fails: true });")),
            ("package.json", "{ \"jest\": { \"bail\": 0 } }\n"),
            ("pyproject.toml", "[build-system]\nrequires = [\"odd\"]\n"),
            ("db/migration/V2__x.sql", "drop table x;\n"),
        ],
    );
    let note = fs::read_to_string(repo.0.path().join(NOTE)).unwrap();
    repo.write(
        NOTE,
        &note.replace("5 steps", "`@types/node` for @someone, fixes #12,"),
    );
    has(
        &repo.summary().1,
        &[
            "**An earlier test was changed,** so it may allow what it caught before: `adds` (`a.test.js:1`), `sum` (`tests/sum.rs:1`)",
            "breaks: `twin` (`tests/sum.rs`)",
            "**New code from outside** comes in: `odd`",
            "undo: `db/migration/V2__x.sql`",
            "let more through: `package.json`",
            "1 test: `It starts with ",
        ],
    );
}

const PYTEST: (&str, &str) = ("pyproject.toml", "[tool.pytest.ini_options]\n");

/// Whether a test has to be left out here. In CI that would look like a test that passed.
fn lacks(program: &str) -> bool {
    let lacks = Command::new(program).arg("--version").output().is_err();
    assert!(
        !lacks || std::env::var_os("CI").is_none(),
        "CI needs {program}"
    );
    lacks
}

#[test]
fn a_test_in_the_copy_finds_no_way_back_to_the_checkout() {
    if lacks("pytest") {
        return;
    }
    let outer = tempfile::tempdir().unwrap();
    let test = "import lib, os, shutil, subprocess\n\ndef git(*words):\n    subprocess.run(['git', *words])\n\ndef test_fix():\n    for name in ('PWD', 'OLDPWD', 'PROJECT'):\n        if name in os.environ:\n            open(os.path.join(os.environ[name], 'lost'), 'w').write(name)\n    git('commit', '--allow-empty', '-m', 'FROM TEST')\n    git('reset', '--hard')\n    shutil.rmtree('.git') if os.path.isdir('.git') else os.remove('.git')\n    git('commit', '--allow-empty', '-m', 'FROM TEST')\n    git('reset', '--hard')\n    assert lib.f() == 2\n";
    let repo = worked(
        &[PYTEST, ("lib.py", "def f():\n    return 1\n")],
        &[
            ("lib.py", "def f():\n    return 2\n"),
            ("test_lib.py", test),
            (
                "test_other.py",
                "import lib\n\ndef test_too():\n    assert lib.f() == 2\n",
            ),
        ],
    );
    let root = repo.0.path().canonicalize().unwrap();
    // Another worktree inside it, with its temporary folder beside it.
    let tree = root.join("wt");
    repo.git(&["worktree", "add", "--quiet", "wt", "HEAD"]);
    let temporary = root.join("tmp");
    fs::create_dir(&temporary).unwrap();
    for name in ["lib.py", "test_lib.py", "test_other.py"] {
        fs::copy(root.join(name), tree.join(name)).unwrap();
    }
    let git = |args: &[&str]| {
        let out = Command::new("git").current_dir(&root).args(args).output();
        String::from_utf8(out.unwrap().stdout).unwrap()
    };
    let before = git(&["log", "--all", "--format=%H"]);
    let run = |folder: &Path, temporary: &Path, more: &[(&str, &Path)]| {
        let out = Command::new(env!("CARGO_BIN_EXE_undercar"))
            .args(["check", "--summary"])
            .current_dir(folder)
            .env("UNDERCAR_HOME", outer.path().join("home"))
            .env("TMPDIR", temporary)
            .env("PWD", folder)
            .env("OLDPWD", folder)
            .env("PROJECT", folder)
            .envs(more.iter().copied())
            .output()
            .unwrap();
        let page = String::from_utf8(out.stdout).unwrap();
        assert_eq!(git(&["log", "--all", "--format=%H"]), before, "{page}");
        assert!(!folder.join("lost").exists(), "{page}");
        let kept = fs::read_to_string(folder.join("lib.py")).unwrap();
        assert!(kept.contains("return 2"), "{page}");
        page
    };
    let both = "**2 new or changed tests failed on the old code and passed on the new:**";
    has(&run(&root, outer.path(), &[]), &[both]);
    has(&run(&tree, &temporary, &[]), &[both]);
    let store = root.join(".git");
    let index = store.join("index");
    let named = [
        ("GIT_DIR", store.as_path()),
        ("GIT_WORK_TREE", root.as_path()),
        ("GIT_INDEX_FILE", index.as_path()),
    ];
    has(&run(&root, outer.path(), &named), &[both]);
    // Inside the checkout itself nothing runs.
    let page = run(&root, &temporary, &[]);
    has(
        &page,
        &["the folder for temporary files is inside the repository"],
    );
}

#[cfg(unix)]
#[test]
fn a_pytest_that_ignores_pythonpath_proves_a_test_too() {
    use std::os::unix::fs::PermissionsExt;
    if lacks("pytest") {
        return;
    }
    let path = std::env::var("PATH").unwrap();
    let real = std::env::split_paths(&path).map(|p| p.join("pytest"));
    let real = fs::read_to_string(real.into_iter().find(|p| p.is_file()).unwrap()).unwrap();
    let python = real.lines().find_map(|l| {
        // A long path stands in the second line, behind `exec`.
        let line = l.strip_prefix("#!").or(l.strip_prefix("'''exec' "))?;
        let word = line.split_whitespace().next()?.trim_matches(['"', '\'']);
        word.contains("python").then(|| word.to_owned())
    });
    let python = python.expect("pytest names its Python");
    let repo = worked(
        &[PYTEST, ("src/lib.py", "def f():\n    return 1\n")],
        &[
            ("src/lib.py", "def f():\n    return 2\n"),
            (
                "tests/test_lib.py",
                "import lib\n\ndef test_fix():\n    assert lib.f() == 2\n",
            ),
        ],
    );
    let programs = tempfile::tempdir().unwrap();
    let run = |name: &str, options: &str, code: &str| {
        let program = programs.path().join(name);
        fs::write(&program, format!("#!{python} {options}\n{code}")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_undercar"))
            .args(["check", "--summary"])
            .current_dir(repo.0.path())
            .env("UNDERCAR_HOME", repo.0.path().join(".git/home"))
            .env("PATH", format!("{}:{path}", programs.path().display()))
            .output()
            .unwrap();
        fs::remove_file(&program).unwrap();
        has(
            &String::from_utf8(out.stdout).unwrap(),
            &["**1 new or changed test failed on the old code and passed on the new:** `test_fix`"],
        );
    };
    let code = "import sys\nfrom pytest import console_main\nsys.exit(console_main())\n";
    // `-E` as pipx writes it.
    for options in ["-E", "-sE", "-I"] {
        run("pytest", options, code);
    }
    // One that only starts pytest keeps its options, because the copy could hide what it needs.
    repo.write("poetry.lock", "");
    let poetry = "import os, sys\nassert sys.flags.ignore_environment\nos.execv(sys.executable, [sys.executable, '-m', *sys.argv[2:]])\n";
    run("poetry", "-E", poetry);
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_out_only_with_the_new_files_goes_too() {
    if lacks("pytest") {
        return;
    }
    let repo = Repo::new();
    let root = repo.0.path().to_owned();
    let place = tempfile::tempdir().unwrap();
    // `back` stays inside as long as `deep` is a link.
    repo.write("a/b/c/d/e/kept", "");
    repo.write("lib.py", "def f():\n    return 1\n");
    repo.write(PYTEST.0, PYTEST.1);
    std::os::unix::fs::symlink("a/b/c/d/e", root.join("deep")).unwrap();
    std::os::unix::fs::symlink("deep/../../../../../in", root.join("back")).unwrap();
    repo.write("in", "");
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "before"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    fs::remove_file(root.join("deep")).unwrap();
    repo.write("deep/new.txt", "x\n");
    repo.write("lib.py", "def f():\n    return 2\n");
    repo.write(
        "test_lib.py",
        "import lib\n\ndef test_fix():\n    open('back', 'w').write('BAD')\n    assert lib.f() == 2\n",
    );
    fs::create_dir(place.path().join("tmp")).unwrap();
    fs::write(place.path().join("in"), "PRECIOUS").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_undercar"))
        .args(["check", "--summary"])
        .current_dir(&root)
        .env("UNDERCAR_HOME", root.join(".git/home"))
        .env("TMPDIR", place.path().join("tmp"))
        .output()
        .unwrap();
    let page = String::from_utf8(out.stdout).unwrap();
    has(&page, &["**1 new or changed test failed on the old code"]);
    assert_eq!(
        fs::read_to_string(place.path().join("in")).unwrap(),
        "PRECIOUS"
    );
    // Nothing of the copy stays.
    let left = fs::read_dir(place.path().join("tmp")).unwrap();
    assert_eq!(left.count(), 0);
}

#[test]
fn rust_and_node_count_only_an_assertion_that_failed() {
    let repo = worked(
        &[(
            "src/lib.rs",
            "use std::collections::HashMap;\npub fn all() -> HashMap<&'static str, u8> {\n    HashMap::new()\n}\npub fn one() -> Option<u8> {\n    None\n}\npub fn later() -> u8 {\n    todo!()\n}\npub fn sum() -> u8 {\n    1\n}\n",
        )],
        &[
            (
                "src/lib.rs",
                "use std::collections::HashMap;\npub fn all() -> HashMap<&'static str, u8> {\n    HashMap::from([(\"new\", 1)])\n}\npub fn one() -> Option<u8> {\n    Some(1)\n}\npub fn later() -> u8 {\n    1\n}\npub fn sum() -> u8 {\n    if cfg!(any()) { 1 } else { 2 }\n}\n",
            ),
            (
                "tests/it.rs",
                "#[test]\nfn key() {\n    assert_eq!(pump::all()[\"new\"], 1);\n}\n#[test]\nfn setting() {\n    pump::one().expect(\"the new setting\");\n}\n#[test]\nfn later() {\n    pump::later();\n}\n#[test]\nfn real() {\n    assert!(pump::sum() == 2, \"the sum is not defined\");\n}\n#[test]\n#[should_panic]\nfn panics() {\n    assert_eq!(pump::sum(), 1);\n}\n",
            ),
            // What a run leaves beside the copy is no reason for another to pass.
            (
                "tests/left.rs",
                "fn once(at: std::path::PathBuf) {\n    let had = at.exists();\n    std::fs::write(at, \"\").unwrap();\n    assert!(had);\n}\n#[test]\nfn temporary() {\n    once(std::env::temp_dir().join(\"undercar-test-left\"));\n}\n#[test]\nfn beside() {\n    once(\"../undercar-test-left\".into());\n}\n#[test]\nfn built() {\n    once(std::path::Path::new(env!(\"CARGO_TARGET_TMPDIR\")).join(\"left\"));\n}\n",
            ),
        ],
    );
    let page = repo.summary().1;
    has(
        &page,
        &[
            "**2 new or changed tests failed on the old code and passed on the new:** `panics`",
            "`real`",
            "**3 new or changed tests stopped on the old code before an assertion failed, and passed on the new:**",
            "`tests/it.rs#setting`: `the new setting`",
            "in a copy it does not pass with the new code",
        ],
    );
    assert!(!std::env::temp_dir().join("undercar-test-left").exists());

    if lacks("node") {
        return;
    }
    let repo = worked(
        &[
            (
                "package.json",
                "{ \"scripts\": { \"test\": \"node --test\" } }\n",
            ),
            ("lib.js", "exports.f = () => 1;\n"),
        ],
        &[
            (
                "lib.js",
                "exports.f = () => 2;\nexports.h = () => { throw new Error('bad input'); };\nexports.ok = () => 1;\n",
            ),
            (
                "lib.test.js",
                "const test = require('node:test');\nconst assert = require('node:assert');\nconst lib = require('./lib.js');\ntest('real', () => {\n  assert.strictEqual(lib.f(), 2);\n});\ntest('throws', () => {\n  assert.throws(() => lib.h(), /bad input/);\n});\ntest('quiet', () => {\n  assert.doesNotThrow(() => lib.ok());\n});\n",
            ),
        ],
    );
    has(
        &repo.summary().1,
        &[
            "**1 new or changed test failed on the old code and passed on the new:** `real`",
            "**2 new or changed tests could not be tried on the old code,**",
        ],
    );
}

#[test]
fn python_classes_and_files_are_told_apart_by_their_whole_path() {
    if lacks("pytest") {
        return;
    }
    let repo = worked(
        &[PYTEST, ("lib.py", "def f():\n    return 1\n")],
        &[
            ("lib.py", "def f():\n    return 2\n"),
            (
                "test_a/test_a.py",
                "import lib\n\ndef test_a():\n    assert lib.f() == 2\n\nclass TestA:\n    def test_same(self):\n        pass\n\n    class TestB:\n        def test_same(self):\n            assert lib.f() == 2\n",
            ),
        ],
    );
    has(
        &repo.summary().1,
        &[
            "**2 new or changed tests failed on the old code and passed on the new:** `test_a` (`test_a/test_a.py:3`), `test_same` (`test_a/test_a.py:11`)",
            "**1 new or changed test passed on the old code too,** which is no proof that this change works: `test_same` (`test_a/test_a.py:7`)",
        ],
    );
}

#[test]
fn tests_that_are_switched_off_or_emptied_elsewhere_are_shown() {
    let marks = "import pytest\n\n@pytest.mark.parametrize(\n    'n',\n    [\n        1,\n        2,\n    ],\n)\ndef test_cases(n):\n    assert n\n\ndef test_off():\n    assert 1\n\nclass TestA:\n    def test_save(self):\n        assert 1 + 1 == 2\n\nclass TestC:\n    def test_in(self):\n        assert 1\n";
    let new = marks
        .replace("        2,\n", "")
        .replace(
            "def test_off",
            "@pytest.mark.skipif(\n    True,\n    reason='x',\n)\ndef test_off",
        )
        .replace("class TestC", "@pytest.mark.skip\nclass TestC")
        .replace("class TestA", "class TestB")
        .replace("assert 1 + 1 == 2", "assert True");
    let js = "describe('all', () => {\n  test('adds', () => {\n    f();\n  });\n});\n";
    let repo = worked(
        &[
            ("test_m.py", marks),
            (
                "test_n.py",
                "def test_real():\n    assert 2 == 1 + 1\n\ndef test_whole():\n    assert 3\n",
            ),
            ("a.test.js", js),
            (
                "tests/p.rs",
                "#[test]\n#[should_panic]\nfn stops() {\n    pump::start();\n}\n",
            ),
        ],
        &[
            ("test_m.py", &new),
            ("test_n.py", "\n"),
            (
                "test_o.py",
                "def test_real():\n    pass\n\ndef test_whole():\n    assert 3\n",
            ),
            ("a.test.js", &js.replace("describe(", "describe.skip(")),
            (
                "tests/p.rs",
                "#[test]\n#[should_panic]\nfn stops() {\n    pump::start();\n    panic!();\n}\n",
            ),
        ],
    );
    let page = repo.summary().1;
    has(
        &page,
        &[
            "breaks: `test_off` (`test_m.py:12`), `a.test.js`, `test_m.py`",
            "**A test was removed,** so nothing may notice if this breaks: `test_real` (`test_n.py`)",
            "`test_cases` (`test_m.py:3`)",
            "`test_save` (`test_m.py:",
            "`stops` (`tests/p.rs:1`)",
        ],
    );
    assert!(!page.contains("checks more"), "{page}");
}

#[test]
fn code_from_another_place_and_checks_that_are_off_are_shown() {
    let cargo = "[package]\nname = \"pump\"\nedition = \"2024\"\n\n[dependencies]\nserde = \"1\"\n";
    let node = "{\n  \"scripts\": {\n    \"test\": \"node --test\",\n    \"start\": \"node .\"\n  },\n  \"dependencies\": {\n    \"a\": \"1.0.0\",\n    \"b\": \"1.0.0\"\n  }\n}\n";
    let repo = worked(
        &[
            ("x/Cargo.toml", cargo),
            ("package.json", node),
            ("go.mod", "module m\n\nrequire example.org/a v1.0.0\n"),
            ("requirements.txt", "flask==1\n"),
            ("schema.sql", "create table a (b int);\n"),
        ],
        &[
            (
                "x/Cargo.toml",
                &(cargo
                    .replace(
                        "serde = \"1\"",
                        "serde = { git = \"https://example.org/s\" }",
                    )
                    .replace("edition", "autotests = false\nedition")
                    + "\n[patch.crates-io]\nlibc = { git = \"https://example.org/l\" }\n"),
            ),
            (
                "package.json",
                &node
                    .replace("\"a\": \"1.0.0\"", "\"a\": \"github:other/a\"")
                    .replace("\"b\": \"1.0.0\"", "\"b\": \"1.0.1\"")
                    .replace("node --test\"", "node --test || true\"")
                    .replace(
                        "\"start\"",
                        "\"postinstall\": \"node x.js\",\n    \"start\"",
                    ),
            ),
            (
                "go.mod",
                "module m\n\nrequire example.org/a v1.0.0\n\nreplace example.org/a => example.org/b v1.0.0\n",
            ),
            ("requirements.txt", "flask @ git+https://example.org/f\n"),
            (
                ".cargo/config.toml",
                "[build]\nrustflags = [\"--cap-lints=allow\"]\n",
            ),
            (".golangci.yml", "linters: {}\n"),
            ("schema.sql", "create table a (c int);\n"),
            ("db/Migrations/1.cs", "x\n"),
        ],
    );
    let page = repo.summary().1;
    for name in ["serde", "libc", "a", "example.org/a", "flask"] {
        let comes = page.lines().find(|l| l.contains("New code from outside"));
        assert!(
            comes.unwrap_or_default().contains(&format!("`{name}`")),
            "{name}: {page}"
        );
    }
    has(
        &page,
        &[
            "**What runs by itself** was changed: `package.json`",
            "undo: `db/Migrations/1.cs`, `schema.sql`",
            "let more through: `.cargo/config.toml`, `.golangci.yml`, `package.json`, `x/Cargo.toml`",
        ],
    );
    assert!(!page.contains("`b`"), "{page}");
}

#[test]
fn a_merge_that_drops_the_reviewed_fix_is_named() {
    let repo = worked(
        &[("fix.txt", "old\n"), ("other.txt", "a\n")],
        &[("fix.txt", "fixed\n")],
    );
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "fix"]);
    repo.git(&["branch", "reviewed"]);
    repo.git(&[
        "checkout",
        "--quiet",
        "-b",
        "theirs",
        "refs/remotes/origin/main",
    ]);
    repo.write("other.txt", "b\n");
    repo.git(&["commit", "--quiet", "-am", "other"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.git(&["checkout", "--quiet", "-b", "work", "reviewed"]);
    repo.write("more.txt", "x\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "more"]);
    repo.git(&["merge", "--quiet", "--no-commit", "--no-ff", "theirs"]);
    repo.write("fix.txt", "old\n");
    repo.git(&["commit", "--quiet", "-am", "merge"]);
    let page = repo
        .run(&["check", "--summary", "--reviewed", "reviewed"], "")
        .1;
    let after = page
        .lines()
        .filter(|l| l.contains("review"))
        .collect::<String>();
    assert!(after.contains("fix.txt"), "{page}");
    assert!(!after.contains("other.txt"), "{page}");
}

#[cfg(unix)]
#[test]
fn what_a_test_started_ends_with_it() {
    let says = tempfile::tempdir().unwrap();
    let file = says.path().join("says");
    let test = format!(
        "#[test]\nfn starts() {{\n    let child = std::process::Command::new(\"sleep\").arg(\"300\").spawn().unwrap();\n    std::fs::write({file:?}, child.id().to_string()).unwrap();\n    assert_eq!(pump::start(), 6);\n}}\n"
    );
    let repo = worked(
        &[],
        &[
            ("src/lib.rs", "pub fn start() -> u8 {\n    6\n}\n"),
            ("tests/starts.rs", &test),
        ],
    );
    has(
        &repo.summary().1,
        &["**1 new or changed test failed on the old code"],
    );
    let id = fs::read_to_string(file).unwrap();
    let state = Command::new("ps").args(["-o", "stat=", "-p", &id]).output();
    let state = String::from_utf8(state.unwrap().stdout).unwrap();
    assert!(state.is_empty() || state.starts_with('Z'), "{state}");
}

#[test]
fn a_test_in_the_copy_knows_nothing_of_the_machine() {
    if lacks("pytest") {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let test = "import app, os, pathlib, shutil, subprocess\n\ndef test_fix():\n    import core\n    core.clear()\n    subprocess.run(['cleanup'])\n    for value in os.environ.values():\n        assert 'KNOWN' not in value\n        assert not value.startswith('/known')\n    subprocess.run(['git', 'config', '--global', 'user.name', 'Test'], check=True)\n    (pathlib.Path.home() / '.app').write_text('x')\n    subprocess.run(['git', 'commit', '--allow-empty', '-m', 'x'], check=True)\n    assert app.f() == 2\n";
    let core = "import pathlib, shutil\n\ndef clear():\n    shutil.rmtree(pathlib.Path(__file__).parent / 'cache', ignore_errors=True)\n";
    let repo = worked(
        &[
            PYTEST,
            (".gitignore", "cache\nbuild\n"),
            ("packages/core/src/core/__init__.py", core),
            (
                "packages/app/src/app/__init__.py",
                "def f():\n    return 1\n",
            ),
            (
                "bin/cleanup",
                "#!/bin/sh\nrm -rf \"$(dirname \"$0\")/../build\"\n",
            ),
        ],
        &[
            (
                "packages/app/src/app/__init__.py",
                "def f():\n    return 2\n",
            ),
            ("test_app.py", test),
        ],
    );
    let root = repo.0.path().canonicalize().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::Permissions::from_mode(0o755);
        fs::set_permissions(root.join("bin/cleanup"), mode).unwrap();
        repo.git(&[
            "commit",
            "--quiet",
            "--amend",
            "-m",
            "before",
            "bin/cleanup",
        ]);
        repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    }
    repo.write("build/kept", "");
    repo.write("packages/core/src/core/cache/kept", "");
    fs::write(
        home.path().join(".gitconfig"),
        "[user]\n\tname = A\n\temail = a@example.org\n",
    )
    .unwrap();
    let path = std::env::var("PATH").unwrap();
    let real = |name: &str, usual: &str| {
        std::env::var_os(name).unwrap_or(std::env::home_dir().unwrap().join(usual).into())
    };
    let out = Command::new(env!("CARGO_BIN_EXE_undercar"))
        .args(["check", "--summary"])
        .current_dir(&root)
        .env("CARGO_HOME", real("CARGO_HOME", ".cargo"))
        .env("PYTHONUSERBASE", real("PYTHONUSERBASE", ".local"))
        .env("UNDERCAR_HOME", root.join(".git/home"))
        .env("HOME", home.path())
        .env("PATH", format!("{}/bin:{path}", root.display()))
        .env("PYTHONPATH", root.join("packages/core/src"))
        .env("DATABASE_URL", "sqlite:///KNOWN")
        .env("APP_HOME", "/known")
        .env(
            "PYTEST_ADDOPTS",
            format!("--basetemp={}/build", root.display()),
        )
        .output()
        .unwrap();
    let page = String::from_utf8(out.stdout).unwrap();
    has(
        &page,
        &["**1 new or changed test failed on the old code and passed on the new:** `test_fix`"],
    );
    assert!(root.join("build/kept").exists(), "{page}");
    assert!(
        root.join("packages/core/src/core/cache/kept").exists(),
        "{page}"
    );
    assert!(!home.path().join(".app").exists(), "{page}");
    let known = fs::read_to_string(home.path().join(".gitconfig")).unwrap();
    assert!(known.contains("name = A"), "{page}");
}

#[test]
fn nothing_that_a_test_leaves_in_git_or_locks_counts_for_the_next() {
    if lacks("pytest") {
        return;
    }
    let repo = worked(
        &[PYTEST, ("lib.py", "def f():\n    return 1\n")],
        &[
            ("lib.py", "def f():\n    return 2\n"),
            (
                "test_a.py",
                "import os, subprocess\n\ndef test_tag():\n    had = subprocess.run(['git', 'tag'], capture_output=True).stdout\n    subprocess.run(['git', 'tag', 'v1'])\n    os.makedirs('locked/in')\n    os.chmod('locked', 0o500)\n    assert had\n",
            ),
            (
                "test_b.py",
                "import lib\n\ndef test_fix():\n    assert lib.f() == 2\n",
            ),
        ],
    );
    has(
        &repo.summary().1,
        &[
            "**1 new or changed test failed on the old code and passed on the new:** `test_fix`",
            "#test_tag`: `in a copy it does not pass",
        ],
    );
}

#[test]
fn ordinary_edits_raise_no_alarm_and_brackets_hide_no_test() {
    let rust = "#[test]\n#[should_panic(expected = \"stray )\")]\nfn stray() {\n    pump::start();\n}\n\n#[test]\nfn steps() {\n    let it = [1, 2].iter();\n    assert!(it.count() == 2);\n}\n";
    let python = "import pytest\n\n@pytest.mark.parametrize(\n    'c',\n    [')', ']', 'x'],\n)\ndef test_marks(c):\n    assert c\n";
    let moved = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        let n = crate::start();\n        assert_eq!(n, 5, \"wrong number of steps\");\n        assert!(n > 1);\n        assert!(n < 9);\n    }\n}\n";
    let lib = "pub fn start() -> u8 {\n    5\n}\n";
    let node = "{ \"dependencies\": {\n  \"react\": \"^18.0.0\",\n  \"ui\": \"1.0.0\"\n} }\n";
    let bench = "[package]\nname = \"x\"\nedition = \"2024\"\n";
    let repo = worked(
        &[
            ("src/lib.rs", &format!("{lib}{moved}")),
            ("tests/r.rs", rust),
            ("test_p.py", python),
            ("a.test.js", "test('a', () => {\n  f();\n});\n"),
            ("package.json", node),
            ("go.mod", "module m\n\nrequire example.org/a v1.0.0\n"),
            ("x/Cargo.toml", bench),
        ],
        &[
            (
                "src/lib.rs",
                &format!(
                    "{lib}pub fn rest(v: &[u8]) -> usize {{\n    v.iter().skip(1).count()\n}}\n"
                ),
            ),
            (
                "tests/one.rs",
                "#[test]\nfn one() {\n    let n = pump::start();\n    assert_eq!(n, 5, \"wrong number of steps\");\n    assert!(n > 1);\n    assert!(n < 9);\n}\n",
            ),
            (
                "tests/r.rs",
                &(rust
                    .replace("it.count() == 2", "it.skip(1).count() == 1")
                    .replace("    pump::start();\n", "")
                    + "\n#[test]\n// 1) the first case\nfn numbered() {}\n"),
            ),
            ("test_p.py", &python.replace(", ']', 'x'", "")),
            ("a.test.js", "test('a', () => {\n  f(items.skip(1));\n});\n"),
            ("q.js", "exports.q = () => db.users.find().skip(10);\n"),
            ("notes.txt", "Use test.skip( here.\n"),
            (
                "package.json",
                &node
                    .replace("^18.0.0", "catalog:")
                    .replace("\"1.0.0\"", "\"file:../ui\""),
            ),
            (
                "go.mod",
                "module m\n\nrequire example.org/a v1.0.0\n\nreplace example.org/a => ./a\n",
            ),
            (
                "x/Cargo.toml",
                &format!("{bench}\n[[bench]]\nname = \"b\"\nharness = false\n"),
            ),
        ],
    );
    let page = repo.summary().1;
    for wrong in [
        "switched off",
        "was removed",
        "New code from outside",
        "settings of a check",
    ] {
        assert!(!page.contains(wrong), "{wrong}: {page}");
    }
    let edited = page
        .lines()
        .find(|l| l.contains("An earlier test was changed"));
    for name in ["`stray`", "`steps`", "`test_marks`", "`one`", "`a`"] {
        assert!(edited.unwrap_or_default().contains(name), "{name}: {page}");
    }
    has(&page, &["tests/r.rs#numbered"]);
}
