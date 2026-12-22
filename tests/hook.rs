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
