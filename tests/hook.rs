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
        repo.cite(1, "current", "040");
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
        let text = match event {
            "Stop" => {
                assert_eq!(v["decision"], "block");
                &v["reason"]
            }
            _ => {
                assert_eq!(v["hookSpecificOutput"]["hookEventName"], event);
                assert!(v["hookSpecificOutput"].get("permissionDecision").is_none());
                &v["hookSpecificOutput"]["additionalContext"]
            }
        };
        text.as_str().unwrap().to_owned()
    }

    fn tool(&self, input: Value) -> String {
        self.hook(
            "PreToolUse",
            json!({ "tool_name": "x", "tool_input": input }),
        )
    }

    fn stop(&self) -> String {
        self.hook("Stop", json!({ "stop_hook_active": false }))
    }
}

#[test]
fn a_file_brings_its_notes_once() {
    let repo = Repo::new();
    let file = json!({ "file_path": repo.0.path().join("src/pump.rs") });
    let text = repo.tool(file.clone());
    assert!(
        text.starts_with("1 Undercar note about src/pump.rs:\n- WA-01-01-01-040-001 [current] Why does the pump start slowly? Five steps protect the seal. More text. (undercar/"),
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
        json!({ "file_path": "undercar/WA-01-01-01-040-001-slow.md" }),
    ] {
        assert_eq!(repo.tool(input.clone()), "", "{input}");
    }
    assert_eq!(repo.stop(), "");
    let remote =
        json!({ "tool_target_is_remote": true, "tool_input": { "relative_path": "src/pump.rs" } });
    assert_eq!(repo.hook("PreToolUse", remote), "");
    assert_eq!(repo.hook("SessionStart", json!({})), "");
}

#[test]
fn only_what_the_session_made_wrong_is_said_at_the_end_and_once() {
    let repo = Repo::new();
    repo.cite(2, "historical", "040");
    repo.cite(3, "current", "320");
    assert_eq!(repo.stop(), "", "nothing was opened");
    repo.tool(json!({ "command": "true" }));
    // Lines that only move leave the note true.
    repo.write(
        "src/pump.rs",
        "// a\n// pump\nfn start() { run(5) }\n// end\n",
    );
    assert_eq!(repo.stop(), "");
    repo.write("src/pump.rs", "// pump\nfn start() { run(1) }\n// end\n");
    assert_eq!(repo.hook("Stop", json!({ "stop_hook_active": true })), "");
    let text = repo.stop();
    assert!(
        text.contains("040-001-slow.md: changed cites src/pump.rs:2 at"),
        "{text}"
    );
    assert!(
        !text.contains("040-002") && !text.contains("320-003"),
        "{text}"
    );
    assert_eq!(
        repo.stop(),
        "",
        "an agent may decide that the note still holds"
    );
}

#[test]
fn an_edited_note_and_an_old_problem_are_left_alone() {
    let repo = Repo::new();
    repo.tool(json!({ "command": "true" }));
    repo.write("src/pump.rs", "// pump\nfn start() { run(1) }\n");
    let note = "undercar/WA-01-01-01-040-001-slow.md";
    let old = fs::read_to_string(repo.0.path().join(note)).unwrap();
    repo.write(note, &old.replace("Five", "One"));
    assert_eq!(repo.stop(), "");

    let repo = Repo::new();
    repo.write("src/pump.rs", "// pump\nfn start() { run(1) }\n");
    let text = repo.tool(json!({ "relative_path": "src/pump.rs" }));
    assert!(text.contains("cites code that has changed since"), "{text}");
    assert_eq!(repo.stop(), "");
    repo.write("README.md", "[x](nowhere.md)\n");
    assert!(repo.stop().contains("link to nowhere.md leads nowhere"));
}

#[test]
fn files_that_belong_together_are_named_at_the_end() {
    let repo = Repo::new();
    let commit = |n: usize, paths: &[&str]| {
        for path in paths {
            repo.write(path, &format!("fn v{n}() {{}}\n"));
        }
        repo.git(&["add", "src", "tests"]);
        repo.git(&["commit", "--quiet", "-m", "x"]);
    };
    for n in 0..5 {
        commit(n, &["src/valve.rs", "tests/valve.rs", "src/gone.rs"]);
    }
    commit(5, &["src/valve.rs", "src/other.rs", "tests/valve.rs"]);
    // A large commit says nothing about any two of its files.
    let many: Vec<_> = (0..20).map(|n| format!("src/many{n}.rs")).collect();
    let mut many: Vec<_> = many.iter().map(String::as_str).collect();
    many.push("src/valve.rs");
    commit(6, &many);
    repo.git(&["rm", "--quiet", "src/gone.rs"]);
    repo.git(&["commit", "--quiet", "-m", "x"]);

    repo.tool(json!({ "command": "true" }));
    assert_eq!(repo.stop(), "", "nothing changed");
    repo.write("src/valve.rs", "fn new() {}\n");
    let text = repo.stop();
    assert!(
        text.ends_with("usually do:\n- tests/valve.rs changed in 6 of the 7 commits that changed src/valve.rs\n"),
        "{text}"
    );
    assert_eq!(repo.stop(), "");

    // Changing both, also in a commit, is complete.
    fs::remove_dir_all(repo.0.path().join(".git/home")).unwrap();
    repo.tool(json!({ "command": "true" }));
    commit(8, &["src/valve.rs", "tests/valve.rs"]);
    assert_eq!(repo.stop(), "");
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
