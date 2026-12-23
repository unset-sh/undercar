//! What `undercar hook` says to an agent's client, and when it stays silent.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

struct Repo(tempfile::TempDir);

const ID: &str = "019b4794-4c05-7000-8000-00000000000";

impl Repo {
    /// A repository with `pump.rs`, one note that cites its second line, and a file without notes.
    fn new() -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(&["init", "--quiet"]);
        repo.git(&[
            "remote",
            "add",
            "origin",
            "https://github.com/org/water.git",
        ]);
        repo.write("src/pump.rs", "// pump\nfn start() { run(5) }\n// end\n");
        repo.write("src/valve.rs", "fn open() {}\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "--quiet", "-m", "x"]);
        repo.cite(1, "current", "220");
        repo
    }

    fn cite(&self, n: u8, status: &str, kind: &str) {
        let commit = self.git(&["rev-parse", "HEAD"]);
        let commit = commit.trim();
        let code = format!("WA-01-01-01-{kind}-00{n}");
        self.write(
            &format!("undercar/{code}-slow.md"),
            &format!(
                "---\nid: {ID}{n}\nata: {code}\ntitle: Why does the pump start slowly?\nscope: org/water\nstatus: {status}\nsources:\n  - id: S1\n    url: \"https://github.com/org/water/blob/{commit}/src/pump.rs#L2\"\n---\n\n# Why?\n\n**Five** steps protect the [seal](https://example.com/x). More text.\n\nSecond paragraph.\n"
            ),
        );
    }

    fn write(&self, at: &str, text: &str) {
        let path = self.0.path().join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn git(&self, args: &[&str]) -> String {
        let user = [
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
        ];
        let mut git = Command::new("git");
        let out = git
            .current_dir(self.0.path())
            .args(user)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn hook(&self, event: &str, extra: Value) -> String {
        let mut input =
            json!({ "hook_event_name": event, "session_id": "s", "cwd": self.0.path() });
        input
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let mut child = Command::new(env!("CARGO_BIN_EXE_undercar"))
            .arg("hook")
            // A hook also runs when the client was started in another folder.
            .current_dir(std::env::temp_dir())
            .env("UNDERCAR_HOME", self.0.path().join(".git/home"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.to_string().as_bytes()).unwrap();
        drop(stdin);
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        if out.stdout.is_empty() {
            return String::new();
        }
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        let out = &v["hookSpecificOutput"];
        assert_eq!(out["hookEventName"], event);
        assert!(out.get("permissionDecision").is_none());
        out["additionalContext"].as_str().unwrap().to_owned()
    }

    fn tool(&self, input: Value) -> String {
        self.hook(
            "PreToolUse",
            json!({ "tool_name": "x", "tool_input": input }),
        )
    }
}

#[test]
fn a_file_brings_its_notes_once() {
    let repo = Repo::new();
    let file = json!({ "file_path": repo.0.path().join("src/pump.rs") });
    let text = repo.tool(file.clone());
    assert!(
        text.starts_with("1 Undercar note about src/pump.rs:\n- WA-01-01-01-220-001 [current] Why does the pump start slowly? Five steps protect the seal. More text. (undercar/"),
        "{text}"
    );
    assert!(
        !text.contains("Second") && !text.contains("changed"),
        "{text}"
    );
    assert_eq!(repo.tool(file.clone()), "");
    // A subagent starts without what its parent was told.
    let sub = json!({ "agent_id": "a1", "tool_input": file });
    assert!(repo.hook("PreToolUse", sub).contains("WA-01"));
}

#[test]
fn every_way_to_name_a_file_works_and_the_rest_is_silent() {
    for input in [
        json!({ "relative_path": "src/pump.rs" }),
        json!({ "command": "cd /tmp && sed -n '1,9p' ./src/pump.rs | head" }),
        json!({ "command": "*** Begin Patch\n*** Update File: src/pump.rs\n@@\n*** End Patch" }),
    ] {
        assert!(Repo::new().tool(input.clone()).contains("WA-01"), "{input}");
    }
    let repo = Repo::new();
    for input in [
        json!({}),
        json!({ "command": "cargo test" }),
        json!({ "command": "cat > new.txt <<EOF\nsrc/pump.rs\nEOF" }),
        json!({ "command": "*** Begin Patch\n*** Add File: b\n+src/pump.rs\n*** End Patch" }),
        json!({ "file_path": "src/valve.rs" }),
        json!({ "file_path": "src/missing.rs" }),
        json!({ "file_path": "/etc/hostname" }),
        json!({ "file_path": "undercar/WA-01-01-01-220-001-slow.md" }),
    ] {
        assert_eq!(repo.tool(input.clone()), "", "{input}");
    }
    let remote =
        json!({ "tool_target_is_remote": true, "tool_input": { "relative_path": "src/pump.rs" } });
    assert_eq!(repo.hook("PreToolUse", remote), "");
    assert_eq!(repo.hook("SessionStart", json!({})), "");
}

#[test]
fn only_rules_decisions_and_planned_work_are_shown() {
    let repo = Repo::new();
    for (n, kind) in (2..).zip(["040", "030", "110", "140", "240", "320", "410"]) {
        repo.cite(n, "current", kind);
    }
    fs::remove_file(repo.0.path().join("undercar/WA-01-01-01-220-001-slow.md")).unwrap();
    let open = json!({ "relative_path": "src/pump.rs" });
    assert_eq!(repo.tool(open.clone()), "");
    for kind in ["120", "210", "220", "230", "510", "520"] {
        let repo = Repo::new();
        fs::remove_file(repo.0.path().join("undercar/WA-01-01-01-220-001-slow.md")).unwrap();
        repo.cite(1, "current", kind);
        assert!(repo.tool(open.clone()).contains(kind), "{kind}");
    }
    let repo = Repo::new();
    repo.cite(1, "superseded", "220");
    assert_eq!(repo.tool(open), "");
}

#[test]
fn a_note_about_two_files_comes_once() {
    let repo = Repo::new();
    let note = "undercar/WA-01-01-01-220-001-slow.md";
    let text = fs::read_to_string(repo.0.path().join(note)).unwrap();
    repo.write(note, &(text + "\n[The valve](../src/valve.rs) too.\n"));
    let valve = json!({ "relative_path": "src/valve.rs" });
    let both = repo.tool(json!({ "command": "cat src/pump.rs src/valve.rs" }));
    assert_eq!(both.matches("WA-01-01-01-220-001 ").count(), 1, "{both}");
    assert_eq!(repo.tool(valve.clone()), "");
    let sub = json!({ "agent_id": "a1", "tool_input": valve });
    assert!(repo.hook("PreToolUse", sub).contains("about src/valve.rs"));

    // Whoever read the note itself does not need it again.
    let repo = Repo::new();
    assert_eq!(repo.tool(json!({ "file_path": note })), "");
    assert_eq!(repo.tool(json!({ "relative_path": "src/pump.rs" })), "");
}

#[test]
fn an_agent_that_is_done_is_left_alone() {
    let repo = Repo::new();
    repo.write("src/pump.rs", "// pump\nfn start() { run(1) }\n");
    let text = repo.tool(json!({ "relative_path": "src/pump.rs" }));
    assert!(text.contains("cites code that has changed since"), "{text}");
    repo.write("README.md", "[x](nowhere.md)\n");
    let stop = json!({ "stop_hook_active": false });
    assert_eq!(repo.hook("Stop", stop), "");
}

#[test]
fn an_open_handoff_comes_with_the_first_call() {
    let repo = Repo::new();
    let note = |n: u8, id: String, status: &str| {
        let code = format!("WA-00-00-00-140-00{n}");
        repo.write(
            &format!("undercar/{code}-x.md"),
            &format!("---\nid: {id}\nata: {code}\ntitle: What is left of job {n}?\nscope: org/water\nstatus: {status}\n---\n\n# What?\n\nThe seal is done. The valve is next.\n"),
        );
    };
    note(1, uuid::Uuid::now_v7().to_string(), "proposed");
    note(2, uuid::Uuid::now_v7().to_string(), "historical");
    note(3, format!("{ID}3"), "current");
    let text = repo.tool(json!({ "relative_path": "src/pump.rs" }));
    assert!(
        text.starts_with("Unfinished work that an earlier agent handed over:\n- WA-00-00-00-140-001 What is left of job 1? The seal is done. The valve is next. (undercar/WA-00-00-00-140-001-x.md, today)\n1 Undercar note"),
        "{text}"
    );
    assert_eq!(repo.tool(json!({ "command": "true" })), "");
}

impl Repo {
    fn commit(&self, message: &str) {
        self.git(&["add", "."]);
        self.git(&["commit", "--quiet", "-m", message]);
    }

    /// A repository where `tests/pump.rs` usually changes with `src/pump.rs`.
    fn tested() -> Self {
        let repo = Self::new();
        repo.write("Cargo.toml", "[package]\nname = \"water\"\n");
        for n in 0..3 {
            repo.write("src/pump.rs", &format!("fn start() {{ run({n}) }}\n"));
            if n > 0 {
                repo.write("tests/pump.rs", &format!("// {n}\n"));
            }
            repo.commit(&format!("Step {n}"));
        }
        repo
    }

    /// What an agent sees after a shell command that names no file.
    fn ran(&self) -> String {
        self.after(json!({}))
    }

    fn after(&self, extra: Value) -> String {
        let mut input = json!({ "tool_name": "Bash", "tool_input": { "command": "./x.sh" } });
        let more = extra.as_object().unwrap().clone();
        input.as_object_mut().unwrap().extend(more);
        self.hook("PostToolUse", input)
    }

    fn start(&self) {
        assert_eq!(self.tool(json!({ "command": "true" })), "");
    }
}

#[test]
fn a_changed_file_brings_its_test_once() {
    let repo = Repo::tested();
    // Work that somebody left here before the session is not news.
    repo.write("src/valve.rs", "fn open() { }\n");
    repo.start();
    assert_eq!(repo.ran(), "");
    repo.write("src/pump.rs", "fn start() { run(9) }\n");
    assert_eq!(
        repo.ran(),
        "src/pump.rs has changed. 2 of the last 3 commits that changed it also changed tests/pump.rs.\nRun: cargo test --test pump\nMore tests: undercar links src/pump.rs\n"
    );
    assert_eq!(repo.ran(), "");
    repo.write("src/pump.rs", "fn start() { run(10) }\n");
    assert_eq!(repo.ran(), "");
}

#[test]
fn a_change_says_nothing_when_the_agent_knows_or_did_not_make_it() {
    let edit = |repo: &Repo| repo.write("src/pump.rs", "fn start() { run(99) }\n");
    let repo = Repo::tested();
    repo.tool(json!({ "file_path": "tests/pump.rs" }));
    edit(&repo);
    assert_eq!(repo.ran(), "", "the agent opened the test");

    let repo = Repo::tested();
    repo.start();
    let test = json!({ "command": "./x.sh && cargo test" });
    assert_eq!(repo.tool(test.clone()), "");
    edit(&repo);
    let sub = repo.after(json!({ "agent_id": "a1" }));
    assert!(sub.contains("tests/pump.rs"), "a subagent ran none: {sub}");
    repo.write("src/pump.rs", "fn start() { run(98) }\n");
    assert_eq!(repo.ran(), "", "the agent runs tests by itself");

    let repo = Repo::tested();
    repo.start();
    edit(&repo);
    repo.write("tests/pump.rs", "// new\n");
    assert_eq!(repo.ran(), "", "the agent changed the test");

    let repo = Repo::tested();
    repo.start();
    edit(&repo);
    for n in 0..3 {
        repo.write(&format!("src/a{n}.rs"), "// new\n");
    }
    assert_eq!(repo.ran(), "", "a program changed many files");

    let repo = Repo::tested();
    repo.start();
    repo.git(&["reset", "--quiet", "--soft", "HEAD~1"]);
    assert_eq!(repo.ran(), "", "another commit is checked out");

    let repo = Repo::tested();
    edit(&repo);
    assert_eq!(repo.ran(), "", "nothing is known about the state before");

    let repo = Repo::tested();
    repo.write(
        ".undercar.toml",
        "name = \"org/water\"\nproduct = \"WA\"\n[hooks]\nfile_open = false\n",
    );
    repo.start();
    edit(&repo);
    assert_eq!(repo.ran(), "", "the hook is off");
}

#[test]
fn a_test_that_seldom_changes_with_a_file_is_not_named() {
    let repo = Repo::tested();
    for n in 0..8 {
        repo.write("src/pump.rs", &format!("fn start() {{ stop({n}) }}\n"));
        repo.commit("Alone");
    }
    repo.start();
    repo.write("src/pump.rs", "fn start() { run(9) }\n");
    assert_eq!(repo.ran(), "", "2 of 11");
    // Once is chance.
    let repo = Repo::new();
    repo.write("src/pump.rs", "fn start() {}\n");
    repo.write("tests/pump.rs", "// 1\n");
    repo.commit("Once");
    repo.start();
    repo.write("src/pump.rs", "fn start() { run(9) }\n");
    assert_eq!(repo.ran(), "");
}

#[test]
fn a_change_that_was_taken_back_is_shown_until_it_returns() {
    let repo = Repo::new();
    repo.write("src/valve.rs", "fn open() { fast() }\n");
    repo.commit("Open the valve fast (#7)");
    repo.git(&["revert", "--no-edit", "HEAD"]);
    let open = json!({ "file_path": "src/valve.rs" });
    let text = repo.tool(open.clone());
    let commit = repo.git(&["rev-parse", "HEAD"]);
    let want = format!(
        "\": \"Open the valve fast (#7)\". Why: git show {}\n",
        &commit[..7]
    );
    assert!(text.starts_with("Reverted in src/valve.rs on 20"), "{text}");
    assert!(text.ends_with(&want[1..]), "{text}");
    assert_eq!(
        repo.tool(json!({ "file_path": "src/pump.rs" }))
            .matches("Reverted")
            .count(),
        0
    );

    let other = json!({ "agent_id": "a", "tool_input": open });
    repo.git(&["revert", "--no-edit", "HEAD"]);
    assert_eq!(repo.hook("PreToolUse", other), "", "the change is back");
}

#[test]
fn a_decision_names_what_was_rejected_and_a_handoff_what_failed() {
    let repo = Repo::new();
    repo.cite(2, "current", "520");
    let note = "undercar/WA-01-01-01-520-002-slow.md";
    let text = fs::read_to_string(repo.0.path().join(note)).unwrap();
    let list = "\n**Instead of:**\n\n- **Two pumps:** too loud.\n- **A `big` pump.** Too dear.\n- no name\n";
    repo.write(note, &(text + list));
    let id = uuid::Uuid::now_v7();
    repo.write("undercar/WA-00-00-00-140-001-x.md", &format!("---\nid: {id}\nata: WA-00-00-00-140-001\ntitle: What is left?\nscope: org/water\nstatus: current\n---\n\nThe seal.\n\n**Did not work:** Glue, because it\nmelts.\n"));
    let text = repo.tool(json!({ "file_path": "src/pump.rs" }));
    assert!(
        text.contains("today)\n  Did not work: Glue, because it melts.\n"),
        "{text}"
    );
    assert!(
        text.contains(".md)\n  Rejected before: Two pumps; A big pump\n"),
        "{text}"
    );
    // Rules come before decisions.
    assert!(text.find("220-001 ") < text.find("520-002 "), "{text}");
}

#[test]
fn an_agent_gets_little_text_at_once_and_in_a_session() {
    let repo = Repo::new();
    let long = "A sentence with some words. ".repeat(20);
    let note = |code: &str, id: usize, file: &str| {
        repo.write(
            &format!("undercar/{code}-x.md"),
            &format!("---\nid: 019b4794-4c05-7000-8000-{id:012}\nata: {code}\ntitle: Why?\nscope: org/water\nstatus: current\n---\n\n{long}\n\n[x](../{file})\n"),
        );
    };
    for file in 0..9 {
        let path = format!("src/f{file}.rs");
        repo.write(&path, "fn a() {}\n");
        for n in 1..4 {
            note(
                &format!("WA-01-01-0{file}-520-00{n}"),
                100 + file * 10 + n,
                &path,
            );
        }
        note(&format!("WA-01-01-0{file}-230-001"), 500 + file, &path);
    }
    let mut sizes = Vec::new();
    for file in 0..9 {
        let text = repo.tool(json!({ "file_path": format!("src/f{file}.rs") }));
        assert!(
            text.contains(&format!("WA-01-01-0{file}-230-001")),
            "{text}"
        );
        assert!(
            text.contains("more: undercar links") == text.contains("-520-"),
            "{text}"
        );
        assert!(text.chars().count() <= 1200, "{text}");
        sizes.push((text.chars().count(), text.contains("-520-")));
    }
    let free: usize = sizes.iter().filter(|s| s.1).map(|s| s.0).sum();
    assert!(free <= 4000 && free > 2000, "{sizes:?}");
    assert!(!sizes[8].1, "{sizes:?}");
}
