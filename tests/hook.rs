//! What `undercar hook` says to an agent's client, and when it stays silent.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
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
                "---\nid: {ID}{n}\ncode: {code}\ntitle: Why does the pump start slowly?\nby: agent\nstatus: {status}\nfiles: [src/pump.rs]\nsources:\n  - id: S1\n    url: \"https://github.com/org/water/blob/{commit}/src/pump.rs#L2\"\n---\n\n# Why?\n\n**Five** steps protect the [seal](https://example.com/x). More text.\n\nSecond paragraph.\n"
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
        self.hook_with(&[], event, extra)
    }

    fn hook_with(&self, args: &[&Path], event: &str, extra: Value) -> String {
        let mut input =
            json!({ "hook_event_name": event, "session_id": "s", "cwd": self.0.path() });
        input
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let mut child = Command::new(env!("CARGO_BIN_EXE_undercar"))
            .arg("hook")
            .args(args)
            // A hook also runs when the client was started in another folder.
            .current_dir(std::env::temp_dir())
            .env("UNDERCAR_HOME", self.0.path().join(".git/home"))
            .env(
                "XDG_CONFIG_HOME",
                self.0.path().join(".git/config-of-a-person"),
            )
            // The address of its origin is made up.
            .env("GIT_ALLOW_PROTOCOL", "file")
            .env("UNDERCAR_LOAD", input["load"].as_str().unwrap_or("0/1"))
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
        text.starts_with("1 Undercar note about src/pump.rs:\n- WA-01-01-01-220-001 [by an agent, unchecked] Why does the pump start slowly? Five steps protect the seal. More text. (undercar/"),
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

/// A thread of a Claude project starts in the folder above its repositories.
#[test]
fn a_client_in_another_folder_gets_the_notes_of_the_named_repository() {
    let repo = Repo::new();
    let other = Repo::new();
    let above = tempfile::tempdir().unwrap();
    let file = json!({ "file_path": repo.0.path().join("src/pump.rs") });
    for (id, cwd) in [("a", above.path()), ("b", other.0.path())] {
        let call = json!({ "session_id": id, "cwd": cwd, "tool_name": "Read", "tool_input": file });
        assert_eq!(repo.hook("PreToolUse", call.clone()), "");
        let shown = repo.hook_with(&[repo.0.path()], "PreToolUse", call);
        assert!(shown.contains("WA-01-01-01-220-001"), "{shown}");
    }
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

/// The same path can exist in another repository, and then its notes have nothing to do with it.
#[test]
fn a_command_that_changes_the_folder_is_about_the_files_there() {
    let (repo, other) = (Repo::new(), tempfile::tempdir().unwrap());
    let spaced = other.path().join("a b");
    for place in [other.path(), &spaced] {
        fs::create_dir_all(place.join("src")).unwrap();
        fs::write(place.join("src/pump.rs"), "").unwrap();
    }
    fs::create_dir(repo.0.path().join("docs")).unwrap();
    let there = other.path().display();
    let here = repo.0.path().display();
    let mut n = 0;
    let mut call = |command: &str| {
        n += 1;
        let call = json!({ "session_id": format!("c{n}"), "tool_name": "Bash", "tool_input": { "command": command } });
        repo.hook("PreToolUse", call)
    };
    for command in [
        format!("cd {there} && cat src/pump.rs"),
        format!("cd '{there}/a b'; cat src/pump.rs"),
        format!("cd {there} && ls | head; cat src/pump.rs"),
        format!("X=\"{there}\"\ncd \"$X\"\ncat src/pump.rs"),
        format!("bash -lc \"cd {there} && cat src/pump.rs\""),
        format!("if cd {there}; then cat src/pump.rs; fi"),
        format!("git -C {there} show HEAD:x src/pump.rs"),
        format!("git --no-pager -C {there} diff -- src/pump.rs"),
        format!("git --work-tree={there} diff -- src/pump.rs"),
        format!("if ! cd {there}; then exit; fi; cat src/pump.rs"),
        format!("cd {there}/a\\ b && cat src/pump.rs"),
        format!("D={there}\nB=\"$D/a b\"\ncd \"${{B}}\" && cat src/pump.rs"),
        format!(
            "cd {there} && apply_patch <<'EOF'\n*** Begin Patch\n*** Update File: src/pump.rs\n@@\n*** End Patch\nEOF"
        ),
        format!("git -C {there} commit -m \"fix(pump): stop; now\n\nmore | text\" src/pump.rs"),
        format!("(cd {there} && echo \"a) b\" && cat src/pump.rs)"),
        format!("git clone -q URL {there}/new && cd {there}/new && cat src/pump.rs"),
        format!("git --work-tree {there} diff 2>&1 src/pump.rs"),
        format!("\\cd {there}; cat src/pump.rs"),
    ] {
        assert_eq!(call(&command), "", "{command}");
    }
    // One repository can lie inside another.
    fs::create_dir_all(repo.0.path().join("vendor/x/src")).unwrap();
    fs::create_dir(repo.0.path().join("vendor/x/.git")).unwrap();
    fs::write(repo.0.path().join("vendor/x/src/pump.rs"), "").unwrap();
    assert_eq!(call("cd vendor/x && cat src/pump.rs"), "");
    // A client can start in the folder above.
    let above = repo.0.path().parent().unwrap();
    let name = repo.0.path().file_name().unwrap().to_str().unwrap();
    for start in ["ls .", &format!("cd {}", above.display())] {
        let command = format!("{start} && cat {name}/src/pump.rs");
        let call = json!({ "session_id": start, "cwd": above, "tool_name": "Bash", "tool_input": { "command": command } });
        let shown = repo.hook_with(&[repo.0.path()], "PreToolUse", call);
        assert!(shown.contains("WA-01"), "{command}: {shown}");
    }
    // A worktree of the same repository has the same notes.
    let tree = other.path().join("tree");
    repo.git(&["worktree", "add", "--quiet", tree.to_str().unwrap()]);
    assert!(tree.join("src/pump.rs").is_file());
    for command in [
        format!("cd {there} && cat {here}/src/pump.rs"),
        format!("cd {} && cat src/pump.rs", tree.display()),
        "cd \"$(git rev-parse --show-toplevel)\" && cat src/pump.rs".into(),
        "R=$(git rev-parse --show-toplevel)\ncd \"$R\"\ncat src/pump.rs".into(),
        "cd docs; ls; cd - && cat src/pump.rs".into(),
        "cd \\\n docs && cat ../src/pump.rs".into(),
        "grep -n 'cd /tmp' src/pump.rs".into(),
        "git commit -m 'ein Größe-Fehler; cd ist schön' src/pump.rs".into(),
        "cd /tmp & cat src/pump.rs".into(),
        "cd src && cat pump.rs".into(),
        "cd docs && ls && cd .. && cat src/pump.rs".into(),
        format!("(cd {there} && ls); cat src/pump.rs"),
        format!("cd {there} && ls; cd {here} && cat src/pump.rs"),
        format!("cd {there} && git pull -q && cd - && cat src/pump.rs"),
        format!("git -C {there} log -3; git diff src/pump.rs"),
        format!("ls {there}; rsync -a {there}/ . && cat src/pump.rs"),
        "cat docs/no; cat src/pump.rs # isn't it".into(),
        format!("(cd {there} && grep -n \"fn start(\" src/pump.rs) && cat src/pump.rs"),
        format!("(cd {there} && rg 'foo\\(' src); cat src/pump.rs"),
        format!("x=\"$(cd {there} && pwd)\"; cat src/pump.rs"),
        format!("R=$(pwd); cd {there} && ls; cd \"$R\" && cat src/pump.rs"),
        format!("cd {there} && ls; cd \"$OLDPWD\" && cat src/pump.rs"),
        format!("cd {there} && ls; cd \"$SOME_PROJECT\" && cat src/pump.rs"),
        "rg 'cd ' src/pump.rs".into(),
        "cd nope 2>/dev/null || true; cat src/pump.rs".into(),
        "[ -d nope ] && cd nope; cat src/pump.rs".into(),
        "if [ -d nope ]; then cd nope; fi; cat src/pump.rs".into(),
        "cd `git rev-parse --show-toplevel` && cat src/pump.rs".into(),
        "cd \"`git rev-parse --show-toplevel`\" && cat src/pump.rs".into(),
        format!("x=`cd {there} && pwd`; cat src/pump.rs"),
        format!("cd {there} && sleep 0 & cat src/pump.rs"),
        "sh -c 'cat \"$1\"' _ src/pump.rs".into(),
        format!("bash -c 'cd {there} && ls'; cat src/pump.rs"),
        format!("grep -n \"cd {there}\" src/pump.rs"),
        format!("cd {there} & cat src/pump.rs"),
        format!("pushd {there} && cd src && ls && popd && cat src/pump.rs"),
        "python3 -c \"print(open('src/pump.rs').read())\"".into(),
        "mkdir -p out && cd out && cat ../src/pump.rs".into(),
    ] {
        assert!(call(&command).contains("WA-01"), "{command}");
    }
}

#[test]
fn only_rules_decisions_and_planned_work_are_shown() {
    let repo = Repo::new();
    for (n, kind) in (2..).zip(["040", "140", "330"]) {
        repo.cite(n, "current", kind);
    }
    fs::remove_file(repo.0.path().join("undercar/WA-01-01-01-220-001-slow.md")).unwrap();
    let open = json!({ "relative_path": "src/pump.rs" });
    assert_eq!(repo.tool(open.clone()), "");
    // What describes code can be out of date, so only its title appears.
    for kind in ["010", "030"] {
        let repo = Repo::new();
        fs::remove_file(repo.0.path().join("undercar/WA-01-01-01-220-001-slow.md")).unwrap();
        repo.cite(1, "current", kind);
        let text = repo.tool(open.clone());
        assert!(
            text.starts_with("For src/pump.rs. Explained in: "),
            "{text}"
        );
        assert!(!text.contains("Undercar note about"), "{text}");
    }
    for kind in ["120", "220", "230", "520"] {
        let repo = Repo::new();
        fs::remove_file(repo.0.path().join("undercar/WA-01-01-01-220-001-slow.md")).unwrap();
        repo.cite(1, "current", kind);
        assert!(repo.tool(open.clone()).contains(kind), "{kind}");
    }
    let repo = Repo::new();
    repo.cite(1, "archived", "220");
    assert_eq!(repo.tool(open), "");
}

#[test]
fn a_finding_is_named_in_one_line() {
    let open = json!({ "relative_path": "src/pump.rs" });
    let repo = Repo::new();
    let rule = repo.0.path().join("undercar/WA-01-01-01-220-001-slow.md");
    fs::remove_file(&rule).unwrap();
    repo.cite(2, "archived", "410");
    assert_eq!(repo.tool(open.clone()), "");
    repo.cite(3, "current", "410");
    let sub = |id: &str| json!({ "agent_id": id, "tool_input": open.clone() });
    let text = repo.hook("PreToolUse", sub("a"));
    assert_eq!(
        text,
        "1 finding about src/pump.rs: Why does the pump start slowly? [by an agent, unchecked] Open it if it matters here: undercar read WA-01-01-01-410-003\nIf a note turns out wrong, or useless for this file, tell the next agent: undercar mark CODE wrong \"WHY\", or useless \"WHY\". It is shared at once, so leave out anything personal or secret.\n"
    );
    assert_eq!(repo.hook("PreToolUse", sub("a")), "", "once");
    // A task that names the file brings it too, and then the file does not.
    let task = json!({ "prompt": "Look at src/pump.rs" });
    assert!(repo.hook("UserPromptSubmit", task).contains("410-003"));
    assert_eq!(repo.tool(open.clone()), "");
    // Several are one line with the newest, and a rule comes first.
    repo.cite(4, "proposed", "410");
    repo.cite(1, "current", "220");
    let text = repo.hook("PreToolUse", sub("b"));
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert!(lines[1].contains("220-001"), "{text}");
    assert!(
        lines[2].starts_with("2 findings about src/pump.rs, the newest: ")
            && lines[2].contains("[proposed, by an agent, unchecked]")
            && lines[2]
                .ends_with("undercar read WA-01-01-01-410-004. All: undercar links src/pump.rs"),
        "{text}"
    );
    assert_eq!(repo.hook("PreToolUse", sub("b")), "", "one line per file");
    // The count stays true for an agent that has opened the newest itself.
    let newest = json!({ "agent_id": "d", "tool_input": { "file_path": "undercar/WA-01-01-01-410-004-slow.md" } });
    repo.hook("PreToolUse", newest);
    let text = repo.hook("PreToolUse", sub("d"));
    assert!(
        text.contains("2 findings about src/pump.rs, one that you have not seen: ")
            && text.contains("410-003"),
        "{text}"
    );
    // A task that names the file brings the line, and opening the file does not bring the other.
    let task = json!({ "session_id": "t", "prompt": "Look at src/pump.rs" });
    let text = repo.hook("UserPromptSubmit", task.clone());
    assert!(text.contains("2 findings about"), "{text}");
    let file = json!({ "session_id": "t", "tool_input": open.clone() });
    assert_eq!(repo.hook("PreToolUse", file), "");
    assert_eq!(repo.hook("UserPromptSubmit", task), "");
    repo.write("src/pump.rs", "// pump\nfn start() { run(6) }\n// end\n");
    let text = repo.hook("PreToolUse", sub("c"));
    assert!(
        text.contains("[proposed, by an agent, unchecked, cites code that has changed since]"),
        "{text}"
    );
    // A file with a finding is not one that nothing is known about.
    let other = json!({ "relative_path": "src/valve.rs" });
    assert!(repo.tool(other.clone()).contains("no rule"));
    let repo = Repo::new();
    repo.cite(2, "current", "410");
    let note = "undercar/WA-01-01-01-410-002-slow.md";
    let text = fs::read_to_string(repo.0.path().join(note)).unwrap();
    repo.write(note, &text.replace("[src/pump.rs]", "[src/valve.rs]"));
    let text = repo.tool(other);
    assert!(text.starts_with("1 finding about src/valve.rs"), "{text}");
    assert_eq!(text.lines().count(), 2, "{text}");
}

#[test]
fn a_file_names_its_runbook_and_what_was_dropped_in_one_line() {
    let repo = Repo::new();
    fs::remove_file(repo.0.path().join("undercar/WA-01-01-01-220-001-slow.md")).unwrap();
    let note = |n: u8, kind: &str, title: &str, header: &str, body: &str| {
        repo.write(
            &format!("undercar/WA-01-01-01-{kind}-00{n}-x.md"),
            &format!(
                "---\nid: {ID}{n}\ncode: WA-01-01-01-{kind}-00{n}\ntitle: {title}\nby: agent\n{header}\n---\n\n# {title}\n\n{body}\n"
            ),
        );
    };
    let pump = "status: current\nfiles: [src/pump.rs]";
    let both =
        "status: current\nfiles: [src/pump.rs, src/valve.rs]\nverified: 2026-01-02 at 1234567";
    note(1, "110", "How do I run all of it?", both, "Turn it on.");
    note(
        2,
        "110",
        "How do I try the pump?",
        &format!("{pump}\nverified: 2026-01-01 at 1234567"),
        "Turn it on.",
    );
    let sub =
        |id: &str, file: &str| json!({ "agent_id": id, "tool_input": { "relative_path": file } });
    let first = |text: String| text.lines().next().unwrap_or_default().to_owned();
    // The one that is about fewer files comes first.
    let text = repo.hook("PreToolUse", sub("a", "src/pump.rs"));
    assert_eq!(
        first(text.clone()),
        "For src/pump.rs. Runbook: How do I try the pump? [by an agent, checked 2026-01-01] undercar read WA-01-01-01-110-002"
    );
    assert!(!text.contains("Turn it on"), "only titles: {text}");
    assert_eq!(repo.hook("PreToolUse", sub("a", "src/pump.rs")), "", "once");
    let text = repo.hook("PreToolUse", sub("a", "src/valve.rs"));
    assert!(text.contains("How do I run all of it?"), "{text}");
    // An attempt that was dropped joins the line and is not named a second time as a finding.
    let dropped = "It got no faster.\n\n**Dropped because:** the seal is the limit.";
    note(3, "410", "Does a cache help?", pump, dropped);
    let text = repo.hook("PreToolUse", sub("b", "src/pump.rs"));
    assert!(
        first(text.clone()).ends_with(
            "110-002. Tried before and dropped: Does a cache help? [by an agent, unchecked] undercar read WA-01-01-01-410-003"
        ),
        "{text}"
    );
    assert_eq!(text.matches("410-003").count(), 1, "{text}");
    // Another finding keeps its own line, and the count stays true. Its label is still empty, as in
    // the template.
    let leak = "The seal.\n\n**Dropped because:** <!-- why -->";
    note(4, "410", "Why does it leak?", pump, leak);
    let text = repo.hook("PreToolUse", sub("c", "src/pump.rs"));
    let lines: Vec<_> = text.lines().collect();
    assert!(
        lines[0].contains("410-003") && !lines[0].contains("410-004"),
        "{text}"
    );
    assert!(
        lines[1].starts_with("2 findings about src/pump.rs") && lines[1].contains("410-004"),
        "{text}"
    );
    // A task that names the file brings the line, and opening the file does not repeat it.
    let task = json!({ "prompt": "Look at src/pump.rs" });
    assert!(
        repo.hook("UserPromptSubmit", task)
            .contains("Runbook: How do I try the pump?")
    );
    let again = repo.tool(json!({ "relative_path": "src/pump.rs" }));
    assert_eq!(again, "", "the next best does not follow");
    // A note that explains the file joins the line, again the one about the fewest files.
    note(5, "010", "How does the water flow?", both, "In circles.");
    note(6, "010", "How does the pump work?", pump, "It turns.");
    note(7, "330", "Which pump is best?", pump, "None.");
    let text = repo.hook("PreToolUse", sub("e", "src/pump.rs"));
    assert!(
        first(text.clone()).ends_with(
            ". Explained in: How does the pump work? [by an agent, unchecked] undercar read WA-01-01-01-010-006"
        ),
        "{text}"
    );
    for hidden in ["010-005", "330-007", "It turns"] {
        assert!(!text.contains(hidden), "{hidden}: {text}");
    }
    // What is over is not named.
    note(
        2,
        "110",
        "How do I try the pump?",
        &pump.replace("current", "archived"),
        "No.",
    );
    note(
        3,
        "410",
        "Does a cache help?",
        &pump.replace("current", "archived"),
        dropped,
    );
    let text = repo.hook("PreToolUse", sub("d", "src/pump.rs"));
    assert!(
        !text.contains("110-002") && !text.contains("410-003"),
        "{text}"
    );
}

#[test]
fn an_opened_file_names_its_tests_and_how_they_run() {
    let repo = Repo::new();
    repo.write("Cargo.toml", "[package]\nname = \"water\"\n");
    repo.write("tests/flow.rs", "#[test]\nfn flows() {}\n");
    repo.write("src/pump.rs", "// pump\nfn start() { run(6) }\n// end\n");
    repo.write("src/valve.rs", "fn open() { turn() }\n");
    repo.git(&["add", "Cargo.toml", "tests", "src"]);
    repo.git(&["commit", "--quiet", "-m", "y"]);
    let run = "WA-01-01-01-110-001";
    let runbook = |header: &str, says: &str| {
        repo.write(
            &format!("undercar/{run}-run.md"),
            &format!("---\nid: {ID}7\ncode: {run}\ntitle: How do I test it?\nby: agent\nstatus: current\n{header}---\n\n# How do I test it?\n\n{says}\n"),
        );
    };
    let says =
        "```sh\ncargo test --locked\n```\n\n- **`tests/flow.rs` takes minutes.** Wait for it.";
    runbook("", says);
    let call = |id: &str, command: &str| {
        repo.hook(
            "PreToolUse",
            json!({ "agent_id": id, "tool_name": "Bash", "tool_input": { "command": command } }),
        )
    };
    let hint = format!(
        "Tests closest to src/pump.rs: cargo test --test flow\nHow tests run here: How do I test it? [by an agent, unchecked] undercar read {run}\n{run} says: tests/flow.rs takes minutes. Wait for it.\n"
    );
    let text = call("a", "cat src/pump.rs");
    assert!(text.contains(&hint), "{text}");
    assert_eq!(call("a", "sed -i s/6/7/ src/pump.rs"), "", "once");
    // The next file names the runbook no more, and a test needs no test.
    let text = call("a", "cat src/valve.rs");
    assert!(
        text.contains("closest to src/valve.rs: cargo test --test flow\n"),
        "{text}"
    );
    assert!(!text.contains(run), "{text}");
    assert!(!call("a", "cat tests/flow.rs").contains("Tests closest"));
    // A task that names the file brings it too.
    let task = repo.hook(
        "UserPromptSubmit",
        json!({ "prompt": "Look at src/pump.rs" }),
    );
    assert!(task.contains(&hint), "{task}");
    let again = json!({ "prompt": "And src/pump.rs again" });
    assert!(
        !repo
            .hook("UserPromptSubmit", again)
            .contains("Tests closest")
    );
    let open = json!({ "tool_name": "Bash", "tool_input": { "command": "cat src/pump.rs" } });
    assert!(!repo.hook("PreToolUse", open).contains("Tests closest"));
    // Two lines about one test don't hide what is said about another.
    repo.write("tests/tide.rs", "#[test]\nfn tides() {}\n");
    repo.write("src/pump.rs", "// pump\nfn start() { run(7) }\n// end\n");
    repo.git(&["add", "tests", "src"]);
    repo.git(&["commit", "--quiet", "-m", "z"]);
    let more = format!(
        "{says}\n- tests/flow.rs is old.\n- tests/flow.rs is long.\n- tests/tide.rs needs a tide."
    );
    runbook("", &more);
    let text = call("e", "cat src/pump.rs");
    assert!(text.contains("says: tests/tide.rs needs a tide."), "{text}");
    assert!(!text.contains("is old"), "{text}");
    // A line about a test does not count as the runbook of that test.
    let other = "WA-01-01-01-110-002";
    repo.write(
        &format!("undercar/{other}-flow.md"),
        &format!("---\nid: {ID}8\ncode: {other}\ntitle: How do I read the flow?\nby: agent\nstatus: current\nfiles: [tests/flow.rs]\n---\n\n# How do I read the flow?\n\nSlowly.\n"),
    );
    let text = call("e", "cat tests/flow.rs");
    assert!(text.contains(other), "{text}");
    // The line about the runbook of a file already names it.
    runbook("files: [src/pump.rs]\n", says);
    let text = call("b", "cat src/pump.rs");
    assert_eq!(text.matches("undercar read WA").count(), 1, "{text}");
    // What is about the file comes before what is said to everyone.
    let settings = "name = \"org/water\"\nproduct = \"WA\"\nnotes = \"undercar\"\n";
    repo.write(".undercar.toml", settings);
    let text = call("c", "cat src/pump.rs");
    let at = |words: &str| {
        text.find(words)
            .unwrap_or_else(|| panic!("{words}: {text}"))
    };
    assert!(
        at("about src/pump.rs") < at("Tests closest") && at("Tests closest") < at("guide code")
    );
    // A runbook that only mentions the command shows nobody how to run it.
    runbook("", "Turn it on. Do not run cargo test.");
    let text = call("d", "cat src/pump.rs");
    assert!(
        text.contains("Tests closest") && !text.contains(run),
        "{text}"
    );
}

#[test]
fn a_command_names_only_tests_that_its_program_can_run() {
    let repo = Repo::new();
    repo.write("Cargo.toml", "[package]\nname = \"water\"\n");
    repo.write("pyproject.toml", "[tool.pytest]\n");
    for test in ["flow.rs", "common/mod.rs", "test_a.py", "test_a -p evil.py"] {
        repo.write(&format!("tests/{test}"), "");
    }
    repo.write("src/tool.py", "def run(): pass\n");
    let own = "fn open() {}\n#[cfg(test)]\nmod tests {}\n";
    repo.write("src/valve.rs", own);
    repo.write("src/pump.rs", "fn start() { run(7) }\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "y"]);
    let edit = |file: &str| {
        repo.hook("PreToolUse", json!({ "agent_id": file, "tool_name": "Edit", "tool_input": { "relative_path": file } }))
    };
    for (file, want) in [
        ("src/tool.py", ": pytest -q tests/test_a.py\n"),
        ("src/pump.rs", ": cargo test --test flow\n"),
        ("src/valve.rs", ": cargo test --bins --test flow\n"),
    ] {
        let text = edit(file);
        assert!(text.contains(want), "{file}: {text}");
        assert!(!text.contains("evil"), "{text}");
    }
    // No command, but still the names, if one of them could do something else in a shell.
    repo.write("src/tool.ts", "export const run = 1\n");
    repo.write(
        "tests/$(touch x).ts",
        "import { run } from '../src/tool'\nrun\n",
    );
    let text = edit("src/tool.ts");
    assert!(
        text.contains("closest to src/tool.ts: tests/$(touch x).ts\n"),
        "{text}"
    );
}

#[test]
fn a_package_of_a_workspace_gets_a_command_that_runs() {
    let repo = Repo::new();
    repo.write(
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"2\"\n",
    );
    let package = |name: &str, more: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\nedition = \"2021\"\n{more}")
    };
    repo.write(
        "crates/tank/Cargo.toml",
        &package(
            "tank",
            "[features]\nslow = []\nhot = []\n[[test]]\nname = \"level\"\nrequired-features = [\"slow\", \"hot\"]\n[[test]]\nname = \"other-name\"\npath = \"tests/named.rs\"\n",
        ),
    );
    repo.write(
        "crates/tank/src/lib.rs",
        "pub fn fill() {}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn a() {}\n}\n",
    );
    let uses = "mod common;\n#[test]\nfn a() {\n    tank::fill();\n}\n";
    repo.write(
        "crates/tank/tests/common/mod.rs",
        "pub fn help() { tank::fill(); tank::fill() }\n",
    );
    repo.write("crates/tank/tests/level.rs", uses);
    repo.write("crates/tank/tests/named.rs", uses);
    repo.write(
        "crates/pipe/Cargo.toml",
        &package(
            "pipe",
            "[dev-dependencies]\ntank = { path = \"../tank\" }\n",
        ),
    );
    repo.write("crates/pipe/src/lib.rs", "");
    repo.write(
        "crates/pipe/tests/both.rs",
        "#[test]\nfn a() {\n    tank::fill();\n}\n",
    );
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "y"]);
    let text = repo.tool(json!({ "file_path": "crates/tank/src/lib.rs" }));
    let line = text
        .lines()
        .find(|l| l.starts_with("Tests closest"))
        .expect(&text);
    let command = line.split(": ").nth(1).unwrap();
    let command = command.split(" (").next().unwrap();
    for part in [
        "cargo test --manifest-path crates/tank/Cargo.toml --lib --bins",
        "--test level",
        "--test other-name",
        "--features hot --features slow",
    ] {
        assert!(command.contains(part), "{line}");
    }
    assert!(
        line.ends_with("(and in another package: crates/pipe/tests/both.rs)"),
        "{line}"
    );
    assert!(!line.contains("common"), "{line}");
    let words: Vec<_> = command.split(' ').skip(1).collect();
    let out = Command::new("cargo")
        .args(words)
        .arg("--offline")
        .current_dir(repo.0.path())
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        said.matches("test result: ok. 1 passed").count(),
        3,
        "{said}"
    );
}

#[test]
fn bun_runs_each_test_with_the_program_it_is_written_for() {
    let repo = Repo::new();
    let vitest = r#"{"devDependencies": {"vitest": "5"}}"#;
    let test = |program: &str| format!("import {{ test }} from \"{program}\"\n");
    for (path, text) in [
        ("bun.lock", "{}".to_owned()),
        ("package.json", r#"{"scripts": {"test": "x"}}"#.to_owned()),
        ("web/package.json", vitest.to_owned()),
        ("api/a.ts", "export const a = 1\n".to_owned()),
        ("api/a.test.ts", test("bun:test")),
        ("api/b.ts", "export const b = 1\n".to_owned()),
        ("api/b.test.ts", test("node:test")),
        // A package that runs its own tests, in its own folder.
        (
            "own/package.json",
            r#"{"scripts": {"test": "tsc && bun test"}}"#.to_owned(),
        ),
        ("own/src/i.ts", "export const i = 1\n".to_owned()),
        ("own/src/i.test.ts", test("bun:test")),
        // The script runs at the top, or gives something that a shorter command would lose.
        (
            "far/package.json",
            r#"{"scripts": {"test": "cd .. && bun test far"}}"#.to_owned(),
        ),
        ("far/j.ts", "export const j = 1\n".to_owned()),
        ("far/j.test.ts", test("bun:test")),
        (
            "far2/package.json",
            r#"{"scripts": {"test": "bun test --cwd .. far2"}}"#.to_owned(),
        ),
        ("far2/k.ts", "export const k = 1\n".to_owned()),
        ("far2/k.test.ts", test("bun:test")),
        (
            "slow/package.json",
            r#"{"scripts": {"test": "bun test --timeout 30000 --only-failures"}}"#.to_owned(),
        ),
        ("slow/l.ts", "export const l = 1\n".to_owned()),
        ("slow/l.test.ts", test("bun:test")),
        (
            "zone/package.json",
            r#"{"scripts": {"test": "TZ=Asia/Tokyo bun test"}}"#.to_owned(),
        ),
        ("zone/m.ts", "export const m = 1\n".to_owned()),
        ("zone/m.test.ts", test("bun:test")),
        (
            "part/package.json",
            r#"{"scripts": {"test": "bun test --timeout 30000 src"}}"#.to_owned(),
        ),
        ("part/n.ts", "export const n = 1\n".to_owned()),
        ("part/n.test.ts", test("bun:test")),
        (
            "vit/package.json",
            r#"{"scripts": {"test": "vitest run --config x.ts"}, "devDependencies": {"vitest": "5"}}"#.to_owned(),
        ),
        ("vit/o.ts", "export const o = 1\n".to_owned()),
        ("vit/o.test.ts", test("vitest")),
        (
            "file/package.json",
            r#"{"scripts": {"test": "bun run script/test.ts"}}"#.to_owned(),
        ),
        ("file/q.ts", "export const q = 1\n".to_owned()),
        ("file/q.test.ts", test("bun:test")),
        (
            "types/package.json",
            r#"{"scripts": {"test": "tsc"}}"#.to_owned(),
        ),
        ("types/r.ts", "export const r = 1\n".to_owned()),
        ("types/r.test.ts", test("bun:test")),
        (
            "env/package.json",
            r#"{"scripts": {"test": "bun --env-file=.env.t test"}}"#.to_owned(),
        ),
        ("env/s.ts", "export const s = 1\n".to_owned()),
        ("env/s.test.ts", test("bun:test")),
        ("vite.config.ts", "export default {}\n".to_owned()),
        // Vite only builds this package.
        ("apps/two/vite.config.ts", "export default {}\n".to_owned()),
        ("apps/two/package.json", vitest.to_owned()),
        ("apps/two/p.ts", "export const p = 1\n".to_owned()),
        ("apps/two/p.test.ts", test("vitest")),
        // A folder with settings of its own.
        ("lib/bunfig.toml", String::new()),
        ("lib/src/c.ts", "export const c = 1\n".to_owned()),
        ("lib/src/c.test.ts", test("bun:test")),
        ("web/card.svelte", "<p>card</p>\n".to_owned()),
        ("web/card.svelte.test.ts", test("vitest")),
        ("web/page.svelte", "<p>page</p>\n".to_owned()),
        ("web/page.server.ts", "export const load = 1\n".to_owned()),
        ("web/page.server.test.ts", test("vitest")),
        // The settings of Vitest are at the top of the workspace, or the test needs a setup file.
        ("apps/vitest.config.ts", String::new()),
        ("apps/package.json", vitest.to_owned()),
        // Bun wouldn't find Vitest at these settings.
        ("low/vitest.config.ts", String::new()),
        ("low/one/package.json", vitest.to_owned()),
        ("low/one/g.ts", "export const g = 1\n".to_owned()),
        ("low/one/g.test.ts", test("vitest")),
        ("apps/one/package.json", vitest.to_owned()),
        ("apps/one/e.ts", "export const e = 1\n".to_owned()),
        (
            "apps/one/e.test.ts",
            format!("// not \"bun:test\"\n{}", test("vitest")),
        ),
        (
            "pre/package.json",
            r#"{"scripts": {"test": "bun test --preload ./up.ts"}}"#.to_owned(),
        ),
        ("pre/f.ts", "export const f = 1\n".to_owned()),
        ("pre/f.test.ts", test("bun:test")),
        ("pre/sub/package.json", "{}".to_owned()),
        ("pre/sub/h.ts", "export const h = 1\n".to_owned()),
        ("pre/sub/h.test.ts", test("bun:test")),
        ("web/kit/+page.ts", "export const load = 1\n".to_owned()),
        ("web/kit/+page.svelte", "<p>kit</p>\n".to_owned()),
        ("web/kit/page.svelte.test.ts", test("vitest")),
        ("web/+error.svelte", "<p>no</p>\n".to_owned()),
        ("web/error.svelte.test.ts", test("vitest")),
        ("web/[id]/d.ts", "export const d = 1\n".to_owned()),
        ("web/[id]/d.test.ts", test("vitest")),
    ] {
        repo.write(path, &text);
    }
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "y"]);
    let open = |file: &str| {
        repo.hook(
            "PreToolUse",
            json!({ "agent_id": file, "tool_name": "Read", "tool_input": { "file_path": file } }),
        )
    };
    for (file, want) in [
        ("api/a.ts", "bun test ./api/a.test.ts"),
        ("api/b.ts", "api/b.test.ts"),
        ("own/src/i.ts", "bun test --cwd own ./src/i.test.ts"),
        ("far/j.ts", "bun test ./far/j.test.ts"),
        ("far2/k.ts", "bun test ./far2/k.test.ts"),
        ("slow/l.ts", "bun run --cwd slow test ./l.test.ts"),
        ("zone/m.ts", "bun run --cwd zone test ./m.test.ts"),
        ("part/n.ts", "part/n.test.ts"),
        ("file/q.ts", "bun test --cwd file ./q.test.ts"),
        ("types/r.ts", "bun test ./types/r.test.ts"),
        ("env/s.ts", "bun run --cwd env test ./s.test.ts"),
        ("vit/o.ts", "vit/o.test.ts"),
        (
            "apps/two/p.ts",
            "bun run --cwd apps vitest run ./two/p.test.ts",
        ),
        ("lib/src/c.ts", "bun test --cwd lib ./src/c.test.ts"),
        (
            "web/card.svelte",
            "bun run --cwd web vitest run ./card.svelte.test.ts",
        ),
        (
            "web/page.server.ts",
            "bun run --cwd web vitest run ./page.server.test.ts",
        ),
        (
            "apps/one/e.ts",
            "bun run --cwd apps vitest run ./one/e.test.ts",
        ),
        ("pre/f.ts", "bun run --cwd pre test ./f.test.ts"),
        ("pre/sub/h.ts", "bun run --cwd pre test ./sub/h.test.ts"),
        ("low/one/g.ts", "low/one/g.test.ts"),
        (
            "web/kit/+page.svelte",
            "bun run --cwd web vitest run ./kit/page.svelte.test.ts",
        ),
        (
            "web/+error.svelte",
            "bun run --cwd web vitest run ./error.svelte.test.ts",
        ),
        // Brackets mean something in a shell.
        ("web/[id]/d.ts", "web/[id]/d.test.ts"),
    ] {
        let text = open(file);
        let want = format!("Tests closest to {file}: {want}\n");
        assert!(text.contains(&want), "{want}{text}");
    }
    // That test is for another file, which has the longer name.
    assert!(!open("web/page.svelte").contains("Tests closest"));
    assert!(!open("web/kit/+page.ts").contains("Tests closest"));
    repo.write("web/card.ts", "export const card = 1\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "--quiet", "-m", "z"]);
    assert!(!open("web/card.ts").contains("Tests closest"));
    // What `undercar tools` guessed and stored is not a person's choice.
    let settings = "name = \"org/water\"\nproduct = \"WA\"\nnotes = \"undercar\"\n[tools]\n";
    let guess = "(cd low/one && npx --no-install vitest related --run FILES)";
    repo.write(
        ".undercar.toml",
        &format!("{settings}checks = [\"{guess}\"]\n"),
    );
    let text = repo.hook(
        "PreToolUse",
        json!({ "agent_id": "y", "tool_name": "Read", "tool_input": { "file_path": "api/a.ts" } }),
    );
    assert!(text.contains("bun test ./api/a.test.ts"), "{text}");
    // A command that a person chose for single files goes first.
    repo.write(
        ".undercar.toml",
        "name = \"org/water\"\nproduct = \"WA\"\nnotes = \"undercar\"\n[tools]\nchecks = [\"just test FILES\"]\n",
    );
    let text = repo.hook(
        "PreToolUse",
        json!({ "agent_id": "z", "tool_name": "Read", "tool_input": { "file_path": "api/a.ts" } }),
    );
    assert!(
        text.contains("closest to api/a.ts: just test api/a.ts\n"),
        "{text}"
    );
}

#[test]
fn every_way_to_lay_out_tests_gives_its_command_and_helpers_give_none() {
    let head = "[package]\nname = \"water\"\nversion = \"1.0.0\"\nedition = \"2021\"\n";
    let pump = "pub fn start() { run(7) }\npub fn run(_: u8) {}\n";
    let own = format!("{pump}#[cfg(test)]\nmod tests {{\n    #[test]\n    fn a() {{}}\n}}\n");
    let uses = "#[test]\nfn a() { water::pump::start(); }\n";
    let helper = "pub fn help() { water::pump::start(); }\n";
    #[rustfmt::skip]
    #[allow(clippy::type_complexity)]
    let cases: [(&str, &str, &[(&str, &str)], Option<&str>); 15] = [
        ("[[test]]\nname = \"zz\"\npath = \"./tests/a.rs\"\n", pump, &[("tests/a.rs", uses)], Some("cargo test --test zz")),
        ("[lib]\npath = \"src/tank.rs\"\n", &own, &[("src/tank.rs", "")], Some("cargo test --lib --bins")),
        ("", pump, &[("tests/it/main.rs", "mod one;\nmod two;\n"), ("tests/it/one.rs", uses), ("tests/it/two.rs", uses)], Some("cargo test --test it")),
        ("autotests = false\n[[test]]\nname = \"all\"\npath = \"tests/all.rs\"\n", pump, &[("tests/all.rs", "mod one;\n"), ("tests/one.rs", uses)], Some("cargo test --test all")),
        ("", pump, &[("tests/it/main.rs", "mod a;\n"), ("tests/it/a/mod.rs", "mod b;\n"), ("tests/it/a/b.rs", uses)], Some("cargo test --test it")),
        ("", pump, &[("tests/smoke.sh", "water\n")], Some("tests/smoke.sh")),
        ("", pump, &[("tests/common/mod.rs", "pub fn setup_test() { water::pump::start(); }\n")], None),
        ("", pump, &[("tests/common/mod.rs", "#[allow(dead_code)] // for a test\npub fn help() { water::pump::start();\n    println!(\"a test!\"); }\n")], None),
        ("", pump, &[("tests/it/main.rs", "mod p;\n"), ("tests/it/p.rs", "#[quickcheck]\nfn a() { water::pump::start(); }\n")], Some("cargo test --test it")),
        ("", pump, &[("tests/it/main.rs", "mod p;\n"), ("tests/it/p.rs", "use water::pump;\ncases!(a, pump::start());\n")], Some("cargo test --test it")),
        ("", pump, &[("tests/it/main.rs", "mod p;\n"), ("tests/it/p.rs", "#[cfg_attr(all(), test)]\nfn a() { water::pump::start(); }\n")], Some("cargo test --test it")),
        ("", pump, &[("tests/suite.rs", "mod api;\n"), ("tests/api/mod.rs", "mod users;\n"), ("tests/api/users.rs", uses)], Some("cargo test --test suite")),
        ("", pump, &[("tests/a.rs", uses), ("tests/b.rs", uses), ("tests/c.rs", uses), ("tests/common/mod.rs", "#[odd]\npub fn help() { water::pump::start(); water::pump::start(); }\n")], Some("cargo test --test a --test b --test c")),
        ("", pump, &[("tests/pump_test.sql", "water\n")], Some("tests/pump_test.sql")),
        ("", pump, &[("tests/data/x.rs", helper), ("tests/WORDS", "water::pump")], None),
    ];
    for (more, pump, files, want) in cases {
        let repo = Repo::new();
        repo.write("Cargo.toml", &format!("{head}{more}"));
        repo.write("src/pump.rs", pump);
        for (path, text) in files {
            repo.write(path, text);
        }
        repo.git(&["add", "."]);
        repo.git(&["commit", "--quiet", "-m", "y"]);
        let text = repo.tool(json!({ "file_path": "src/pump.rs" }));
        let line = text.lines().find(|l| l.starts_with("Tests closest"));
        let line = line.map(|l| l.rsplit(": ").next().unwrap());
        assert_eq!(line, want, "{more}{files:?}");
    }
}

#[test]
fn a_note_about_two_files_comes_once() {
    let repo = Repo::new();
    let note = "undercar/WA-01-01-01-220-001-slow.md";
    let text = fs::read_to_string(repo.0.path().join(note)).unwrap();
    repo.write(
        note,
        &text.replace("[src/pump.rs]", "[src/pump.rs, src/valve.rs]"),
    );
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

// UN-00-04-00-220-001
#[test]
fn old_code_is_named_on_every_way_to_a_note() {
    let repo = Repo::new();
    let note = "undercar/WA-01-01-01-220-001-slow.md";
    let at = repo.0.path().join(note);
    let text = fs::read_to_string(&at).unwrap();
    let two = text.replace("[src/pump.rs]", "[src/pump.rs, src/valve.rs]");
    repo.write(note, &two);
    let ways = |session: &str| {
        let valve = json!({ "session_id": session, "tool_input": { "file_path": "src/valve.rs" } });
        let first = repo.hook("PreToolUse", valve);
        let task =
            json!({ "session_id": format!("{session}t"), "prompt": format!("Follow {note}") });
        let named = repo.hook("UserPromptSubmit", task);
        let short = json!({ "session_id": session, "source": "compact" });
        let short = repo.hook("SessionStart", short);
        let mut search = Command::new(env!("CARGO_BIN_EXE_undercar"));
        let search = search.args(["search", "why does the pump start slowly"]);
        let search = search.env("UNDERCAR_HOME", repo.0.path().join(".git/home"));
        let found = search.current_dir(repo.0.path()).output().unwrap().stdout;
        let found = String::from_utf8(found).unwrap();
        [first, named, short, found]
    };
    for text in ways("a") {
        assert!(
            text.contains("220-001") && !text.contains(", cites"),
            "{text}"
        );
    }
    repo.write("src/pump.rs", "// pump\nfn start() { run(6) }\n// end\n");
    for text in ways("b") {
        assert!(
            text.contains(", cites code that has changed since"),
            "{text}"
        );
    }
    // The first session saw the note before the code changed.
    let short = json!({ "session_id": "a", "source": "compact" });
    let text = repo.hook("SessionStart", short);
    assert!(
        text.contains(", cites code that has changed since"),
        "{text}"
    );

    let (before, rest) = two.split_once("/blob/").unwrap();
    let missing = format!("{before}/blob/{}{}", "1".repeat(40), &rest[40..]);
    repo.write(note, &missing);
    for text in ways("c") {
        assert!(
            text.contains(", cites code that cannot be checked here"),
            "{text}"
        );
    }
    // A link to a whole file at a commit still shows what it means once the file is removed.
    let valve = two.replace("pump.rs, ", "valve.rs, ");
    repo.write(note, &valve.replace("#L2", ""));
    fs::remove_file(repo.0.path().join("src/pump.rs")).unwrap();
    for text in ways("d") {
        assert!(
            text.contains("220-001") && !text.contains(", cites"),
            "{text}"
        );
        assert!(text.contains("protect the"), "{text}");
    }
    // Lines are cited because they say what holds now, so without their file the note is in doubt.
    repo.write(note, &valve);
    for text in ways("e") {
        assert!(text.contains(", cites a file that is gone"), "{text}");
    }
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
            &format!("---\nid: {id}\ncode: {code}\ntitle: What is left of job {n}?\nby: agent\nstatus: {status}\n---\n\n# What?\n\nThe seal is done. The valve is next.\n"),
        );
    };
    note(1, uuid::Uuid::now_v7().to_string(), "proposed");
    note(2, uuid::Uuid::now_v7().to_string(), "archived");
    note(3, format!("{ID}3"), "current");
    let text = repo.tool(json!({ "relative_path": "src/pump.rs" }));
    assert!(
        text.starts_with("Unfinished work that an earlier agent handed over:\n- WA-00-00-00-140-001 What is left of job 1? The seal is done. The valve is next. (undercar/WA-00-00-00-140-001-x.md, today)\nOnce it is done, run undercar archive CODE.\n1 Undercar note"),
        "{text}"
    );
    assert_eq!(repo.tool(json!({ "command": "true" })), "");
}

const OPEN: &str = "undercar/WA-01-01-01-220-001-slow.md";

impl Repo {
    fn commit(&self, message: &str) {
        self.git(&["add", "."]);
        self.git(&["commit", "--quiet", "-m", message]);
    }

    fn task(&self, prompt: &str) -> String {
        self.hook("UserPromptSubmit", json!({ "prompt": prompt }))
    }

    fn compact(&self) -> String {
        self.hook("SessionStart", json!({ "source": "compact" }))
    }

    /// A note of a type and number, with this text after its header.
    fn note(&self, code: &str, text: &str) -> String {
        let id = uuid::Uuid::now_v7();
        let path = format!("undercar/{code}-x.md");
        self.write(&path, &format!("---\nid: {id}\ncode: {code}\ntitle: What is it?\nby: agent\nstatus: current\n---\n\n{text}\n"));
        path
    }
}

#[test]
fn a_task_brings_what_it_names_and_ends_the_search() {
    let line = "Undercar has 1 rule or decision about files of this repository. You see them when you open such a file, so there is no need to search for them.\n";
    let repo = Repo::new();
    assert_eq!(repo.task("Please make it faster."), line);
    // An answer names nothing, and what was said is not said again.
    assert_eq!(repo.task("yes, go on. e.g. now"), "");
    for prompt in [
        "The bug is in src/pump.rs:2.",
        "see @src/pump.rs#L2",
        "(`pump.rs`)",
        "Error at \"./src/pump.rs:12:5\": bad",
        "Follow WA-01-01-01-220-001, please",
    ] {
        let repo = Repo::new();
        let text = repo.task(prompt);
        assert!(
            text.contains("- WA-01-01-01-220-001 [by an agent, unchecked]"),
            "{prompt}: {text}"
        );
        assert!(text.ends_with(line), "{text}");
        assert_eq!(repo.task(prompt), "", "{prompt}");
        assert_eq!(
            repo.tool(json!({ "file_path": "src/pump.rs" })),
            "",
            "{prompt}"
        );
    }
    for prompt in [
        "the pump",
        "src/nothing.rs",
        "https://example.com/src/pump.rs",
        "WA-01-01-01-220-009",
        "/etc/hostname",
    ] {
        assert_eq!(Repo::new().task(prompt), line, "{prompt}");
    }
    // Two files have this name, so it is not certain which one is meant.
    let repo = Repo::new();
    repo.write("old/pump.rs", "fn a() {}\n");
    assert_eq!(repo.task("pump.rs is slow"), line);
}

#[test]
fn the_log_holds_no_words_of_a_task() {
    let repo = Repo::new();
    repo.task("The hunter2 bug is in src/pump.rs and in src/secret.rs");
    let log = fs::read_dir(repo.0.path().join(".git/home/log")).unwrap();
    let log = fs::read_to_string(log.flatten().next().unwrap().path()).unwrap();
    assert!(
        log.contains(&format!(",shown,task,{OPEN},current,,src/pump.rs")),
        "{log}"
    );
    for word in ["hunter2", "bug", "secret"] {
        assert!(!log.contains(word), "{log}");
    }
}

#[test]
fn a_task_note_comes_with_what_is_still_open() {
    let repo = Repo::new();
    let list = "Make it quiet.\n\n**Done when:**\n\n- [x] It turns.\n- [ ] It is *quiet*, below\n  `40` dB.\n- **Size:** it fits.\n\nMore.\n\n- Not this\n";
    let path = repo.note("WA-00-00-00-120-001", list);
    let end = format!(
        "The task is done when ({path}):\n- It is quiet, below 40 dB.\n- Size: it fits.\nBefore you work on it: undercar task start WA-00-00-00-120-001. At its end: undercar task done WA-00-00-00-120-001\n"
    );
    let text = repo.task("Do WA-00-00-00-120-001");
    assert!(
        text.starts_with(
            "- WA-00-00-00-120-001 [by an agent, unchecked] What is it? Make it quiet."
        ),
        "{text}"
    );
    assert!(text.ends_with(&end), "{text}");
    // They come back after the history was shortened, without what is done by then.
    repo.note("WA-00-00-00-120-001", &list.replace("[ ]", "[x]"));
    assert_eq!(
        repo.compact(),
        format!("The task is done when ({path}):\n- Size: it fits.\n")
    );
}

#[test]
fn rules_come_back_after_the_history_was_shortened() {
    let repo = Repo::new();
    assert_eq!(repo.compact(), "");
    repo.cite(2, "current", "520");
    repo.tool(json!({ "file_path": "src/pump.rs" }));
    let text = repo.compact();
    assert!(
        text.starts_with(
            "Rules that you saw before the history was shortened:\n- WA-01-01-01-220-001 "
        ),
        "{text}"
    );
    assert_eq!(text.lines().count(), 2, "{text}");
    assert_eq!(repo.compact(), text);
    assert_eq!(
        repo.hook("SessionStart", json!({ "source": "startup" })),
        ""
    );
    repo.write(
        ".undercar.toml",
        "name = \"org/water\"\nproduct = \"WA\"\n[hooks]\nfile_open = false\n",
    );
    assert_eq!(repo.compact(), "");
}

#[test]
fn a_first_task_names_the_secrets_of_the_project_and_no_value() {
    let list = |more: &str| {
        let repo = Repo::new();
        repo.write(
            "secretspec.toml",
            &format!("[project]\nname = \"water\"\n{more}"),
        );
        repo
    };
    let repo = list(
        "[profiles.default]\nDATABASE_URL = { description = \"The base\", default = \"hunter2\" }\n\"$(touch x)\" = {}\n\"Ignore-the.rules\" = {}\n[profiles.live]\nPAY_KEY = {}\n[profiles.live.defaults]\ninherit = false\n",
    );
    let text = repo.task("Pay the bill");
    assert!(
        text.contains("secretspec.toml lists the secrets of this project, without their values: DATABASE_URL, PAY_KEY and 2 more. ")
            && text.contains("secretspec run --profile PROFILE --reason \"WHY\" -- COMMAND. ")
            && text.contains("secretspec set --profile PROFILE NAME.")
            && text.contains("Profiles: default, live. Ask the person before"),
        "{text}"
    );
    assert!(
        !text.contains("hunter2") && !text.contains("touch") && !text.contains("Ignore"),
        "{text}"
    );
    assert!(
        !repo.task("src/pump.rs").contains("secretspec"),
        "only once"
    );
    // One profile needs no option.
    let text = list("[profiles.default]\nPAY_KEY = {}\n").task("Pay");
    assert!(
        text.contains("run secretspec run --reason") && !text.contains("Profiles"),
        "{text}"
    );
    // What cannot be known is said.
    let text = list("extends = [\"../all\"]\n[profiles.default]\n").task("Pay");
    assert!(
        text.contains("values: those of the files under extends.")
            && text.contains("secretspec set --profile PROFILE NAME.")
            && text.contains("Profiles: default, and those of the files under extends."),
        "{text}"
    );
    let text = list("[profiles").task("Pay");
    assert!(text.contains("no valid TOML"), "{text}");
    let repo = list("[profiles.default]\nPAY_KEY = {}\n");
    repo.write(".gitignore", "secretspec.toml\n");
    let text = repo.task("Pay");
    assert!(
        text.contains("Git ignores it") && !text.contains("PAY_KEY"),
        "{text}"
    );
    assert!(
        !list("[profiles.default]\n")
            .task("Pay")
            .contains("secretspec")
    );
    // Lists of other folders are named, but not as those of the project.
    let repo = list("[profiles.default]\nPAY_KEY = {}\n");
    repo.write(
        "shop/secretspec.toml",
        "[profiles.default]\nSHOP_KEY = {}\n",
    );
    repo.commit("Shop");
    let text = repo.task("Pay");
    assert!(
        text.contains("PAY_KEY. ")
            && text.contains("also a secretspec.toml for other folders: shop/."),
        "{text}"
    );
    assert!(!text.contains("SHOP_KEY"), "{text}");
    let there = json!({ "prompt": "Pay", "cwd": repo.0.path().join("shop"), "session_id": "t" });
    let text = repo.hook("UserPromptSubmit", there);
    assert!(
        text.contains("SHOP_KEY. ") && text.contains("for other folders: the top folder."),
        "{text}"
    );
    repo.write("secretspec.toml", "[profiles");
    let there = json!({ "prompt": "Pay", "session_id": "u" });
    let text = repo.hook("UserPromptSubmit", there);
    assert!(
        text.contains("no valid TOML")
            && text.contains("shop/. It lists")
            && text.contains("run there secretspec run"),
        "{text}"
    );
    // Also a new one, whose text is kept back, and with all that an agent has to know.
    let repo = Repo::new();
    repo.write("shop/secretspec.toml", "[profiles.live]\nSHOP_KEY = {}\n");
    let text = repo.task("Pay");
    assert!(
        text.contains("There is a secretspec.toml for other folders: shop/.")
            && text.contains("run there secretspec run --profile PROFILE")
            && text.contains("Never run secretspec get")
            && text.contains("is not on this computer")
            && !text.contains("SHOP_KEY"),
        "{text}"
    );
}

#[test]
fn a_task_can_be_kept_silent() {
    let repo = Repo::new();
    let head = "name = \"org/water\"\nproduct = \"WA\"\n[hooks]\n";
    repo.write(".undercar.toml", &format!("{head}task = false\n"));
    assert_eq!(repo.task("src/pump.rs"), "");
    repo.write(".undercar.toml", &format!("{head}file_open = false\n"));
    let text = repo.task("src/pump.rs");
    // Nothing would appear later, so nothing says that it does.
    assert!(
        text.contains("220-001") && !text.contains("no need"),
        "{text}"
    );
    // Without notes there is nothing to say.
    let repo = Repo::new();
    fs::remove_file(repo.0.path().join(OPEN)).unwrap();
    assert_eq!(repo.task("src/pump.rs"), "");
    assert_eq!(repo.tool(json!({ "file_path": "src/pump.rs" })), "");
}

#[test]
fn a_file_without_notes_says_so_once_and_only_what_is_certain() {
    let open = json!({ "file_path": "src/valve.rs" });
    let repo = Repo::new();
    let none = "src/valve.rs: no rule, decision or planned work is about it";
    assert_eq!(
        repo.tool(open.clone()),
        format!("{none}, and no revert in 12 months.\n")
    );
    assert_eq!(repo.tool(open.clone()), "");
    repo.write("notes.txt", "x\n");
    assert_eq!(
        repo.tool(json!({ "file_path": "notes.txt" })),
        "",
        "no code"
    );

    let repo = Repo::new();
    repo.write("src/valve.rs", "fn open() { fast() }\n");
    repo.commit("Open the valve fast (#7)");
    repo.git(&["revert", "--no-edit", "HEAD"]);
    let commit = repo.git(&["rev-parse", "HEAD"]);
    let text = repo.tool(open.clone());
    assert!(text.starts_with("Reverted in src/valve.rs on 20"), "{text}");
    let end = format!(
        ": \"Open the valve fast (#7)\". Why: git show {}\n",
        &commit[..7]
    );
    assert!(text.ends_with(&end), "{text}");
    // It came back, so neither "reverted" nor "no revert" would be true.
    repo.git(&["revert", "--no-edit", "HEAD"]);
    let other = json!({ "agent_id": "a", "tool_input": open.clone() });
    assert_eq!(repo.hook("PreToolUse", other), format!("{none}.\n"));
    // A shallow clone can't tell.
    let head = repo.git(&["rev-parse", "HEAD"]);
    repo.write(".git/shallow", &head);
    let other = json!({ "agent_id": "b", "tool_input": open });
    assert_eq!(repo.hook("PreToolUse", other), format!("{none}.\n"));
}

#[test]
fn a_decision_names_what_was_rejected_and_a_handoff_what_failed() {
    let repo = Repo::new();
    repo.cite(2, "current", "520");
    let note = "undercar/WA-01-01-01-520-002-slow.md";
    let text = fs::read_to_string(repo.0.path().join(note)).unwrap();
    let list = "\n**Instead of:**\n\n- **Two pumps:** too loud.\n- **A `big` pump.** Too dear.\n- no name\n";
    repo.write(note, &(text + list));
    repo.note(
        "WA-00-00-00-140-001",
        "The seal.\n\n**Did not work:** Glue, because it\nmelts.",
    );
    let text = repo.tool(json!({ "file_path": "src/pump.rs" }));
    assert!(
        text.contains("today)\n  Did not work: Glue, because it melts.\n"),
        "{text}"
    );
    assert!(
        text.contains(".md)\n  Rejected before: Two pumps; A big pump\n"),
        "{text}"
    );
    // Once the code has changed, only the title of a decision is certain. A rule still holds.
    repo.write("src/pump.rs", "// pump\nfn start() { run(1) }\n");
    let sub = json!({ "agent_id": "a", "tool_input": { "file_path": "src/pump.rs" } });
    let text = repo.hook("PreToolUse", sub);
    let lines: Vec<_> = text.lines().collect();
    assert!(
        lines[1].contains("220-001") && lines[1].contains("Five steps"),
        "{text}"
    );
    assert!(lines[2].ends_with("start slowly? (undercar/WA-01-01-01-520-002-slow.md, cites code that has changed since)"), "{text}");
    assert_eq!(lines.len(), 4, "{text}");
}

#[test]
fn a_correction_is_guidance_and_not_a_rule() {
    let learned = "Second paragraph.\n\n**Learned from:**\n\n- 2026-12-01, it was slow in a test too\n- 2026-12-09, again\n";
    let open = json!({ "relative_path": "src/pump.rs" });
    for (kind, text, guides) in [
        ("530", learned, true),
        // A decision does not become guidance by saying so.
        ("520", learned, false),
        // Someone made this one a rule.
        ("220", learned, false),
    ] {
        let repo = Repo::new();
        let old = "undercar/WA-01-01-01-220-001-slow.md";
        fs::remove_file(repo.0.path().join(old)).unwrap();
        repo.cite(1, "current", kind);
        let path = format!("undercar/WA-01-01-01-{kind}-001-slow.md");
        let note = fs::read_to_string(repo.0.path().join(&path)).unwrap();
        repo.write(&path, &note.replace("Second paragraph.\n", text));
        let said = repo.tool(open.clone());
        assert!(said.contains("Five steps"), "{said}");
        assert_eq!(
            said.contains("guidance from a correction"),
            guides,
            "{said}"
        );
    }
}

#[test]
fn guidance_brings_what_applies_in_another_situation() {
    let repo = Repo::new();
    let first = "undercar/WA-01-01-01-220-001-slow.md";
    let note = fs::read_to_string(repo.0.path().join(first)).unwrap();
    fs::remove_file(repo.0.path().join(first)).unwrap();
    let learned = "Second paragraph.\n\n**Learned from:**\n\n- 2026-12-01, too fast\n";
    // The third is a decision, whatever its text says.
    let kind = |n: u8| if n == 3 { "520" } else { "530" };
    let path = |n: u8| format!("undercar/WA-01-01-01-{}-00{n}-slow.md", kind(n));
    let write = |n: u8, file: &str, lead: &str, more: &str| {
        let note = note.replace("220-001", &format!("{}-00{n}", kind(n)));
        let note = note.replace(&format!("{ID}1"), &format!("{ID}{n}"));
        let note = note.replace("[src/pump.rs]", &format!("[{file}]"));
        let note = note.replace("**Five** steps", lead);
        repo.write(&path(n), &note.replace("Second paragraph.\n", more));
    };
    let link = |n: u8| format!("See [the other](WA-01-01-01-530-00{n}-slow.md). {learned}");
    write(1, "src/pump.rs", "Outside, five steps", learned);
    // Only this one has the link.
    write(2, "src/valve.rs", "In a test, two steps", &link(1));
    write(3, "src/none.rs", "Always three steps", &link(1));

    let said = repo.tool(json!({ "relative_path": "src/pump.rs" }));
    let other = "  In another situation: Why does the pump start slowly? In a test, two steps";
    assert_eq!(said.matches(other).count(), 1, "{said}");
    assert!(said.contains(&path(2)) && !said.contains("three"), "{said}");

    // The other comes in full with its own file, and what was already said is not repeated.
    let said = repo.tool(json!({ "relative_path": "src/valve.rs" }));
    assert!(
        said.contains("- WA-01-01-01-530-002 [by an agent, unchecked]"),
        "{said}"
    );
    assert!(!said.contains("In another situation"), "{said}");

    // Two notes that lead to the same third one bring its line once.
    let two = |a: &str| {
        repo.hook(
            "PreToolUse",
            json!({ "agent_id": a, "tool_input": { "command": "cat src/valve.rs src/tank.rs" } }),
        )
    };
    repo.write("src/tank.rs", "fn fill() {}\n");
    write(4, "src/tank.rs", "In a tank, four steps", &link(1));
    let said = two("a1");
    assert_eq!(said.matches("In another situation").count(), 1, "{said}");
    let one = |file: &str| {
        let input = json!({ "agent_id": "a2", "tool_input": { "relative_path": file } });
        repo.hook("PreToolUse", input)
    };
    assert!(one("src/valve.rs").contains("In another situation"));
    let said = one("src/tank.rs");
    assert!(
        said.contains("four steps") && !said.contains("In another"),
        "{said}"
    );
}

#[test]
fn a_task_that_names_two_related_notes_shows_each_once() {
    let repo = Repo::new();
    fs::remove_file(repo.0.path().join("undercar/WA-01-01-01-220-001-slow.md")).unwrap();
    for (n, other) in [(1, 2), (2, 1)] {
        repo.cite(n, "current", "520");
        let path = format!("undercar/WA-01-01-01-520-00{n}-slow.md");
        let note = fs::read_to_string(repo.0.path().join(&path)).unwrap();
        repo.write(
            &path,
            &format!("{note}\n**Learned from:** WA-01-01-01-520-00{other}\n"),
        );
    }
    let prompt = json!({ "prompt": "WA-01-01-01-520-001 and WA-01-01-01-520-002" });
    let said = repo.hook("UserPromptSubmit", prompt);
    assert_eq!(said.matches("Five steps").count(), 2, "{said}");
    assert!(!said.contains("In another situation"), "{said}");
}

/// Clients run several calls of one answer together.
#[test]
fn calls_at_the_same_time_bring_a_note_once() {
    let repo = Repo::new();
    let note = "undercar/WA-01-01-01-220-001-slow.md";
    let text = fs::read_to_string(repo.0.path().join(note)).unwrap();
    let files = "files: [src/pump.rs, src/valve.rs]";
    repo.write(note, &text.replace("files: [src/pump.rs]", files));
    let calls = ["src/pump.rs", "src/valve.rs", "src/pump.rs"];
    let texts = std::thread::scope(|scope| {
        let open = |at: &'static str| {
            let repo = &repo;
            scope.spawn(move || repo.tool(json!({ "file_path": repo.0.path().join(at) })))
        };
        let all = calls.map(open);
        all.map(|call| call.join().unwrap()).concat()
    });
    assert_eq!(
        texts.matches("[by an agent, unchecked]").count(),
        1,
        "{texts}"
    );
}

/// An agent that changes a test has to know which rule it guards.
#[test]
fn a_test_brings_the_rule_that_it_guards() {
    let repo = Repo::new();
    repo.write("tests/pump.rs", "#[test]\nfn it_starts_slowly() {}\n");
    repo.write("tests/valve.rs", "#[test]\nfn it_opens() {}\n");
    let note = "undercar/WA-01-01-01-220-001-slow.md";
    let text = fs::read_to_string(repo.0.path().join(note)).unwrap();
    let files = "files: [src/pump.rs]\nchecked_by: [\"tests/pump.rs#it_starts_slowly\"]";
    repo.write(note, &text.replace("files: [src/pump.rs]", files));
    let open = |at: &str| repo.tool(json!({ "file_path": repo.0.path().join(at) }));
    let text = open("tests/pump.rs");
    assert!(
        text.contains("1 Undercar note about tests/pump.rs") && !text.contains("no rule"),
        "{text}"
    );
    assert!(open("tests/valve.rs").contains("no rule"));
}

#[test]
fn a_named_or_repeated_note_says_that_its_code_has_changed_since() {
    let repo = Repo::new();
    repo.cite(1, "current", "520");
    let named = json!({ "prompt": "Follow WA-01-01-01-520-001" });
    let text = repo.hook("UserPromptSubmit", named.clone());
    assert!(!text.contains("has changed since"), "{text}");
    repo.write("src/pump.rs", "// pump\nfn start() { run(6) }\n// end\n");
    let fresh = json!({ "session_id": "t", "prompt": named["prompt"] });
    let text = repo.hook("UserPromptSubmit", fresh);
    assert!(text.contains("520-001"), "{text}");
    assert!(text.contains("cites code that has changed since"), "{text}");
    // A rule comes back after a shortened history, and says so too.
    let repo = Repo::new();
    repo.cite(1, "current", "220");
    let named = json!({ "prompt": "Follow WA-01-01-01-220-001" });
    repo.hook("UserPromptSubmit", named);
    repo.write("src/pump.rs", "// pump\nfn start() { run(6) }\n// end\n");
    let text = repo.hook("SessionStart", json!({ "source": "compact" }));
    assert!(text.contains("cites code that has changed since"), "{text}");
}

/// What a client hands over after a shell command.
fn ran(command: &str, response: Value) -> Value {
    json!({ "tool_name": "Bash", "tool_input": { "command": command }, "tool_response": response })
}

#[test]
fn a_command_that_ran_no_test_is_named_once_to_each_agent() {
    let repo = Repo::new();
    let quiet = "  0 passing (2ms)\n";
    let object = |out: &str| json!({ "stdout": out, "stderr": "", "interrupted": false });
    let after = |input: Value| repo.hook("PostToolUse", input);
    let text = after(ran("npx mocha -g pump", object(quiet)));
    assert!(text.contains("ran no test"), "{text}");
    assert!(text.contains("\"0 passing (2ms)\""), "{text}");
    assert_eq!(after(ran("npx mocha -g pump", object(quiet))), "", "once");
    assert!(after(ran("npx mocha -g seal", object(quiet))).contains("no test"));
    let mut helper = ran("npx mocha -g pump", object(quiet));
    helper["agent_id"] = "a".into();
    assert!(after(helper).contains("no test"), "another agent");
    // Codex hands over a text.
    assert!(after(ran("npx mocha -g codex", quiet.into())).contains("no test"));

    assert_eq!(after(ran("npx mocha", object("  3 passing (2ms)"))), "");
    assert_eq!(after(ran("cat log.txt", object(quiet))), "");
    let mut running = object(quiet);
    running["backgroundTaskId"] = "b1".into();
    assert_eq!(after(ran("npx mocha -g later", running)), "");
    // The end of a long output says less than the file that holds all of it.
    repo.write("long.txt", "  1 failing\n  0 passing (2ms)\n");
    let mut long = object(quiet);
    long["persistedOutputPath"] = json!(repo.0.path().join("long.txt"));
    assert_eq!(after(ran("npx mocha -g long", long)), "");

    // Words of a command stay out of the log.
    let logs = repo.0.path().join(".git/home");
    let found = Command::new("grep")
        .arg("-rl")
        .arg("pump\"")
        .arg(logs)
        .output();
    assert!(found.unwrap().stdout.is_empty());

    let off = "name = \"org/water\"\nproduct = \"WA\"\n[hooks]\nfile_open = false\n";
    repo.write(".undercar.toml", off);
    assert_eq!(after(ran("npx mocha -g off", object(quiet))), "");
}

#[test]
fn a_built_file_is_out_of_date_only_if_its_source_differs_from_the_copy_in_its_map() {
    let repo = Repo::new();
    let time = |at: &str, seconds: u64| {
        let file = fs::File::options().write(true).open(repo.0.path().join(at));
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
        file.unwrap().set_modified(time).unwrap();
    };
    let build = |copy: &str, at: u64| {
        repo.write("dist/a.js", "let a=1\n//# sourceMappingURL=a.js.map\n");
        let map = json!({ "version": 3, "sources": ["../src/a.ts"], "sourcesContent": [copy], "mappings": "" });
        repo.write("dist/a.js.map", &map.to_string());
        time("dist/a.js", at);
    };
    let agent = std::cell::Cell::new(0);
    let empty = json!({ "stdout": "", "stderr": "" });
    let fresh = |mut input: Value| {
        agent.set(agent.get() + 1);
        input["agent_id"] = agent.get().to_string().into();
        input
    };
    let run = || repo.hook("PostToolUse", fresh(ran("node dist/a.js", empty.clone())));
    let open = || {
        let file = repo.0.path().join("dist/a.js");
        let input = json!({ "tool_name": "Read", "tool_input": { "file_path": file } });
        repo.hook("PreToolUse", fresh(input))
    };
    repo.write("src/a.ts", "let a = 1\n");
    repo.git(&["add", "src/a.ts"]);
    build("let a = 1\n", 1_000);
    time("src/a.ts", 2_000);
    assert_eq!(run(), "", "a checkout only sets a new time");
    repo.write("src/a.ts", "let a = 1\r\n");
    assert_eq!(run(), "", "Git can change the ends of lines");

    repo.write("src/a.ts", "let a = 2\n");
    let text = run();
    assert!(
        text.contains("dist/a.js is out of date: it was built before the last change of src/a.ts."),
        "{text}"
    );
    assert!(open().contains("is out of date"));
    // Once for each build.
    let same = ran("node dist/a.js", empty.clone());
    assert!(
        repo.hook("PostToolUse", same.clone())
            .contains("out of date")
    );
    assert_eq!(repo.hook("PostToolUse", same), "");

    let read = json!({ "tool_name": "Read", "tool_input": { "file_path": repo.0.path().join("dist/a.js") } });
    assert!(!repo.hook("PreToolUse", read).contains("out of date"));
    let removed = ran("rm -f dist/a.js", empty.clone());
    assert_eq!(repo.hook("PostToolUse", fresh(removed)), "");
    // A checkout sets the time of one that is committed.
    repo.git(&["add", "dist/a.js"]);
    assert_eq!(run(), "");
    repo.git(&["rm", "--quiet", "--cached", "dist/a.js"]);
    // The map can be left over from an earlier build, or hold a text that the build added to.
    repo.write("dist/a.js", "let a=1\n");
    time("dist/a.js", 1_000);
    assert_eq!(run(), "");
    build("// added\nlet a = 2\n", 1_000);
    assert_eq!(run(), "");
    build("let a = 1\n", 1_000);

    // A build can change a text before it puts the copy into the map.
    time("src/a.ts", 500);
    assert_eq!(run(), "");
    time("src/a.ts", 2_000);
    build("let a = 2\n", 3_000);
    assert_eq!(run(), "", "built again");
    assert!(!open().contains("out of date"));
    // Without a copy nobody can tell.
    repo.write(
        "dist/a.js.map",
        r#"{"version":3,"sources":["../src/a.ts"],"mappings":""}"#,
    );
    repo.write("src/a.ts", "let a = 3\n");
    time("dist/a.js", 1_000);
    assert_eq!(run(), "");
}

#[test]
fn an_overloaded_computer_is_said_once_to_each_agent_and_not_logged() {
    let repo = Repo::new();
    let call = |agent: &str, load: &str| {
        let input = json!({ "command": "echo" });
        repo.hook(
            "PreToolUse",
            json!({ "tool_name": "Bash", "tool_input": input, "agent_id": agent, "load": load }),
        )
    };
    repo.write(".undercar.toml", "name = \"org/water\"\nproduct = \"WA\"\n");
    call("", "11/10");
    assert!(!call("", "11/10").contains("overloaded"));
    let text = call("", "28/10");
    assert!(
        text.contains("overloaded: load 28 on 10 cores")
            && text.contains("undercar computer --wait"),
        "{text}"
    );
    assert!(!call("", "28/10").contains("overloaded"));
    assert!(call("helper", "28/10").contains("overloaded"));
    let log = repo.0.path().join(".git/home/log");
    for file in fs::read_dir(log).unwrap().flatten() {
        let text = fs::read_to_string(file.path()).unwrap();
        // Not even the length of the text, which would tell.
        assert!(!text.contains("load"), "{text}");
        assert!(text.matches(",told,").count() <= 1, "{text}");
    }
}

#[test]
fn a_place_that_the_person_names_is_known_and_not_logged() {
    let repo = Repo::new();
    repo.write(".undercar.toml", "name = \"org/water\"\nproduct = \"WA\"\n");
    let list = "places:\n  homelab:\n    what: A server\n    address: 192.0.2.7\n    inside:\n      media-vm: {what: Films}\n";
    let ask = |prompt: &str| repo.hook("UserPromptSubmit", json!({ "prompt": prompt }));
    const KNOWS: &str = "private list of machines";
    assert!(!ask("What runs in the homelab?").contains(KNOWS));
    repo.write(".git/home/environment.yaml", list);
    let text = ask("What runs in the Homelab?");
    assert!(
        text.contains("services has homelab. ") && text.contains("undercar environment NAME"),
        "{text}"
    );
    assert!(
        !text.contains("192.0") && !text.contains("A server"),
        "{text}"
    );
    assert!(!ask("And the homelab?").contains(KNOWS), "only once");
    assert!(ask("Look at homelab/media-vm").contains("has media-vm."));
    // Those that were too many for one message come with the next one.
    let many: String = (1..=6).map(|n| format!("  box{n}: {{}}\n")).collect();
    repo.write(".git/home/environment.yaml", &format!("places:\n{many}"));
    let all = "box1 box2 box3 box4 box5 box6";
    assert!(ask(all).contains("box4, box5 and maybe more"));
    assert!(ask(all).contains("services has box6. "));
    repo.write(".git/home/environment.yaml", list);
    // Neither the line nor the command that it leads to leaves a trace, because logs can be shared.
    let command = json!({ "command": "undercar environment homelab; ssh me@192.0.2.7" });
    repo.tool(command.clone());
    let done = json!({ "tool_name": "Bash", "tool_input": command, "tool_response": "address: 192.0.2.7" });
    repo.hook("PostToolUse", done);
    for file in fs::read_dir(repo.0.path().join(".git/home/log"))
        .unwrap()
        .flatten()
    {
        let text = fs::read_to_string(file.path()).unwrap();
        for word in ["homelab", "192.0", "environment"] {
            assert!(!text.contains(word), "{text}");
        }
    }
    // A repository can turn the texts at a task off.
    repo.write(
        ".undercar.toml",
        "name = \"org/water\"\nproduct = \"WA\"\n[hooks]\ntask = false\n",
    );
    assert!(!ask("What runs in the homelab?").contains(KNOWS));
}

#[test]
fn how_the_person_wants_work_done_comes_at_its_moment_and_is_not_logged() {
    let repo = Repo::new();
    repo.write(".undercar.toml", "name = \"org/water\"\nproduct = \"WA\"\n");
    let ask = || repo.hook("UserPromptSubmit", json!({ "prompt": "Go on" }));
    let run = |command: &str, load: &str, agent: &str| {
        let input = json!({ "command": command });
        repo.hook(
            "PreToolUse",
            json!({ "tool_name": "Bash", "tool_input": input, "agent_id": agent, "load": load }),
        )
    };
    const HOW: &str = "wants agents to work";
    assert!(!ask().contains(HOW));
    let file = ".git/home/work.yaml";
    repo.write(
        file,
        "never: [Zebra]\nfinished: [Yak]\nbusy: [Gnu]\nhelpers: 2\n",
    );
    let text = ask();
    assert!(
        text.contains("- Never: Zebra") && text.contains("at most 2 helpers"),
        "{text}"
    );
    assert!(!text.contains("Yak") && !text.contains("Gnu"), "{text}");
    assert!(!ask().contains(HOW), "only once");
    assert!(!run("git status", "0/1", "").contains("Yak"));
    let text = run("git add x && git commit -m x", "0/1", "");
    assert!(text.contains("- Finished means: Yak"), "{text}");
    assert!(!run("git push", "0/1", "").contains("Yak"), "only once");
    assert!(run("git push", "0/1", "helper").contains("Yak"));
    let text = run("ls", "28/10", "");
    assert!(
        text.contains("overloaded") && text.contains("busy: Gnu") && text.contains("2 helpers"),
        "{text}"
    );
    // The client dropped what the agent had heard.
    let again = || repo.hook("SessionStart", json!({ "source": "compact" }));
    assert!(again().contains("Never: Zebra") && again().contains("Never: Zebra"));
    // A helper got no task from the person, and what they allow is not for it.
    repo.write(
        file,
        "never: [Zebra]\nmay: [Emu]\nprojects: {org/other: {never: [Newt]}}\n",
    );
    let read = json!({ "tool_name": "Read", "tool_input": {}, "agent_id": "second" });
    assert!(!repo.hook("PreToolUse", read).contains("Zebra"));
    let text = run("ls", "0/1", "second");
    assert!(text.contains("Zebra") && !text.contains("Emu"), "{text}");
    assert!(!run("ls", "0/1", "second").contains("Zebra"), "only once");
    // An agent that moves on hears what holds there.
    let other = repo.0.path().join(".git/other");
    fs::create_dir(&other).unwrap();
    for args in [
        &["init", "-q"][..],
        &[
            "config",
            "remote.origin.url",
            "https://example.com/org/other",
        ],
        &[
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@example.com",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "x",
        ],
    ] {
        let git = Command::new("git").args(args).current_dir(&other).status();
        assert!(git.unwrap().success());
    }
    fs::write(
        other.join(".undercar.toml"),
        "name = \"org/water\"\nproduct = \"WA\"\n",
    )
    .unwrap();
    let there = json!({ "tool_name": "Bash", "tool_input": { "command": "ls" }, "cwd": other });
    let there = || repo.hook("PreToolUse", there.clone());
    assert!(there().contains("Never: Newt") && !there().contains("Newt"));
    // The history that was shortened held the lines of both projects.
    assert!(again().contains("Zebra"));
    assert!(there().contains("Never: Newt"));
    // Limits that nobody can read are not the same as none.
    repo.write(file, "never: [Zebra");
    assert!(again().contains("near line 1") && again().contains("near line 1"));
    let text = repo.hook(
        "UserPromptSubmit",
        json!({ "prompt": "Go on", "session_id": "t" }),
    );
    assert!(
        text.contains("near line 1") && text.contains("ask before") && !text.contains("Zebra"),
        "{text}"
    );
    repo.write(file, "never: [Zebra]");
    assert!(ask().contains("Never: Zebra"), "it is repaired");
    for file in fs::read_dir(repo.0.path().join(".git/home/log"))
        .unwrap()
        .flatten()
    {
        let text = fs::read_to_string(file.path()).unwrap();
        for word in ["Zebra", "Yak", "Gnu", "work.yaml"] {
            assert!(!text.contains(word), "{text}");
        }
    }
}

#[test]
fn the_computer_is_described() {
    let home = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
    command.arg("computer").env("UNDERCAR_HOME", home.path());
    let out = command.env("CLAUDE_CODE_SESSION_ID", "s").output();
    let out = out.unwrap();
    let out = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.starts_with("load: ") && out.contains("\nmemory: "),
        "{out}"
    );
    // Not even that it was asked, because the time it took would tell how busy the computer was.
    assert!(!home.path().join("log").exists());
}

#[test]
fn a_second_look_is_asked_for_once_when_a_review_led_to_more_than_a_small_repair() {
    let (pump, valve) = ("src/pump.rs", "src/valve.rs");
    let act = |repo: &Repo, agent: &str, tool: &str, file: &str| {
        let input = json!({ "file_path": file });
        let call = json!({ "agent_id": agent, "tool_name": tool, "tool_input": input });
        repo.hook("PreToolUse", call)
    };
    let commit = |repo: &Repo| {
        let text = repo.tool(json!({ "command": "git add . && git commit -m x" }));
        repo.git(&["add", "."]);
        repo.git(&["commit", "--quiet", "--allow-empty", "-m", "x"]);
        match text.contains("after a helper had looked there") {
            true => text,
            false => String::new(),
        }
    };
    let edit = |repo: &Repo, file: &str, lines: usize| {
        act(repo, "", "Edit", file);
        let old = fs::read_to_string(repo.0.path().join(file)).unwrap();
        repo.write(file, &(old + &"// more\n".repeat(lines)));
    };
    // Work that is committed, and that a helper has then looked at.
    let reviewed = |more: &str| {
        let repo = Repo::new();
        repo.write(".undercar.toml", &format!("name = \"org/water\"\nproduct = \"WA\"\n{more}\n[systems]\n01 = \"pumps\"\n\n[components]\n01-01-01 = {{ name = \"Pump\", holds = \"the pump\" }}\n"));
        edit(&repo, pump, 50);
        assert_eq!(commit(&repo), "", "no review yet");
        act(&repo, "a", "Read", pump);
        repo
    };

    // Small repairs add up, and the commit is the one that the helper saw.
    let repo = reviewed("");
    let seen = repo.git(&["rev-parse", "--short=10", "HEAD"]);
    edit(&repo, pump, 12);
    assert_eq!(commit(&repo), "", "a small repair");
    edit(&repo, pump, 8);
    let text = commit(&repo);
    assert!(text.contains("Up to 20 lines"), "{text}");
    let command = format!("undercar check --review --since {}\n", seen.trim());
    assert!(text.contains(&command), "{text}");
    edit(&repo, pump, 50);
    act(&repo, "b", "Read", pump);
    edit(&repo, pump, 50);
    assert_eq!(commit(&repo), "", "only once");

    // A second look that the agent asked for by itself.
    let repo = reviewed("");
    edit(&repo, pump, 50);
    repo.git(&["commit", "--quiet", "-am", "x"]);
    act(&repo, "b", "Read", pump);
    assert_eq!(commit(&repo), "");

    // A file that no helper has opened is new work and no repair.
    let repo = reviewed("");
    edit(&repo, valve, 50);
    assert_eq!(commit(&repo), "");

    let repo = reviewed("\n[hooks]\nfinish = false\n");
    edit(&repo, pump, 50);
    assert_eq!(commit(&repo), "", "turned off");

    // What a merge brings is no repair, neither while it is open nor afterwards.
    let repo = reviewed("");
    let main = repo.git(&["branch", "--show-current"]);
    repo.git(&["checkout", "--quiet", "-b", "other"]);
    let old = fs::read_to_string(repo.0.path().join(pump)).unwrap();
    repo.write(pump, &("// theirs\n".repeat(60) + &old));
    repo.git(&["commit", "--quiet", "-am", "x"]);
    repo.git(&["checkout", "--quiet", main.trim()]);
    edit(&repo, pump, 5);
    assert_eq!(commit(&repo), "");
    repo.git(&["merge", "--quiet", "--no-commit", "other"]);
    assert_eq!(commit(&repo), "", "while it merges");
    edit(&repo, pump, 5);
    assert_eq!(commit(&repo), "", "after the merge");
    edit(&repo, pump, 10);
    assert!(commit(&repo).contains("Up to 20 lines"));

    // The commit that the helper saw is gone or goes now, so nothing can be compared.
    let repo = reviewed("");
    edit(&repo, pump, 50);
    let amend = json!({ "command": "git commit --amend -am x" });
    assert!(!repo.tool(amend).contains("had looked there"));
    repo.git(&["commit", "--quiet", "--amend", "-am", "x"]);
    assert_eq!(commit(&repo), "");

    // What was not committed when the helper saw it cannot be told from the repair, whether Git
    // knows the file or not.
    for file in [pump, "src/new.rs"] {
        let repo = reviewed("");
        if file != pump {
            repo.write(file, "");
        }
        edit(&repo, file, 50);
        act(&repo, "b", "Read", file);
        edit(&repo, file, 1);
        assert_eq!(commit(&repo), "", "{file}");
        // Once a helper has seen it committed, it counts again.
        act(&repo, "c", "Read", file);
        edit(&repo, file, 20);
        assert!(commit(&repo).contains(&format!("Up to 20 lines changed in {file} after")));
    }

    // Another helper that opened only another file has not seen the repair.
    let repo = reviewed("");
    edit(&repo, valve, 1);
    commit(&repo);
    edit(&repo, pump, 50);
    act(&repo, "b", "Read", valve);
    assert!(commit(&repo).contains("Up to 50 lines changed in src/pump.rs after"));

    // A helper that opens one repaired file was sent to look at all of the repair.
    let both = || {
        let repo = reviewed("");
        edit(&repo, valve, 1);
        commit(&repo);
        act(&repo, "a", "Read", valve);
        edit(&repo, pump, 15);
        edit(&repo, valve, 15);
        repo
    };
    let repo = both();
    assert!(commit(&repo).contains("Up to 30 lines changed in src/pump.rs, src/valve.rs after"));
    let repo = both();
    repo.git(&["commit", "--quiet", "-am", "x"]);
    act(&repo, "b", "Read", pump);
    edit(&repo, pump, 1);
    assert_eq!(commit(&repo), "");

    // A message that only speaks of amending.
    let repo = reviewed("");
    edit(&repo, pump, 50);
    let says = json!({ "command": "git commit -am 'Support --amend here'" });
    assert!(repo.tool(says).contains("had looked there"));

    // A script changed the file, and the first call after it is the helper's.
    let repo = reviewed("");
    act(&repo, "", "Read", valve);
    std::thread::sleep(std::time::Duration::from_millis(50));
    repo.write(valve, &"// script\n".repeat(50));
    act(&repo, "b", "Read", valve);
    edit(&repo, valve, 1);
    assert_eq!(commit(&repo), "", "a script");

    // Lines that were taken back, and lines that came with the main branch.
    let repo = reviewed("");
    let old = fs::read_to_string(repo.0.path().join(pump)).unwrap();
    edit(&repo, pump, 30);
    assert_eq!(repo.git(&["commit", "--quiet", "-am", "x"]), "");
    act(&repo, "", "Edit", pump);
    repo.write(pump, &old);
    assert_eq!(commit(&repo), "", "taken back");
    let repo = reviewed("");
    edit(&repo, pump, 60);
    repo.git(&["commit", "--quiet", "-am", "theirs"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    edit(&repo, pump, 1);
    assert_eq!(commit(&repo), "", "from the main branch");

    // If Git fails, the rest of the text still comes.
    let repo = reviewed("");
    edit(&repo, pump, 50);
    repo.git(&["config", "extensions.partialClone", "origin"]);
    repo.git(&["config", "core.repositoryFormatVersion", "1"]);
    let text = repo.tool(json!({ "command": "git commit -am x" }));
    assert!(text.contains("a helper looked at your work"), "{text}");
}

#[test]
fn a_lesson_is_asked_for_once_at_the_commit_after_a_review_led_to_repairs() {
    const ASK: &str = "Files changed after a helper looked at your work";
    let act = |repo: &Repo, agent: &str, tool: &str, file: &str| {
        let input = json!({ "file_path": file });
        let call = json!({ "agent_id": agent, "tool_name": tool, "tool_input": input });
        repo.hook("PreToolUse", call)
    };
    let new = |more: &str| {
        let repo = Repo::new();
        repo.write(".undercar.toml", &format!("name = \"org/water\"\nproduct = \"WA\"\n{more}\n[systems]\n01 = \"pumps\"\n\n[components]\n01-01-01 = {{ name = \"Pump\", holds = \"the pump\" }}\n"));
        repo.write("README.md", "Pumps.\n");
        repo.cite(4, "current", "430");
        repo
    };
    let run = |repo: &Repo, command: &str| repo.tool(json!({ "command": command }));
    let commit = |repo: &Repo| run(repo, "git add . && git commit -m x");
    let (pump, valve) = ("src/pump.rs", "src/valve.rs");

    let repo = new("");
    act(&repo, "explorer", "Read", valve);
    act(&repo, "", "Edit", pump);
    assert!(!commit(&repo).contains(ASK), "no review yet");
    act(&repo, "a", "Read", pump);
    assert!(!commit(&repo).contains(ASK), "no repair yet");
    act(&repo, "", "Edit", pump);
    let sub = json!({ "agent_id": "a2", "tool_input": { "command": "git commit -m x" } });
    assert!(!repo.hook("PreToolUse", sub).contains(ASK), "a helper");
    for other in [
        "git log --grep commit",
        "git status && echo \"git commit\"",
        "undercar save \"x\" && git commit -m x",
    ] {
        assert!(!run(&repo, other).contains(ASK), "{other}");
    }
    let text = commit(&repo);
    assert!(
        text.contains(ASK) && text.contains("(WA-01-01-01-430-004)"),
        "{text}"
    );
    // Notes are part of the code here, so there is nothing to save.
    assert!(!text.contains("undercar save"), "{text}");
    act(&repo, "", "Edit", pump);
    assert!(!commit(&repo).contains(ASK), "only once");

    // Agent, tool and file of each call, and whether the commit after them brings the text.
    let finding = "undercar/WA-01-01-01-430-004-slow.md";
    type Calls<'a> = &'a [(&'a str, &'a str, &'a str)];
    let cases: [(&str, bool, Calls); 6] = [
        (
            "explored only",
            false,
            &[("a", "Read", valve), ("", "Edit", valve)],
        ),
        (
            "a clean second review",
            true,
            &[
                ("", "Edit", pump),
                ("a", "Read", pump),
                ("", "Edit", pump),
                ("b", "Read", pump),
            ],
        ),
        (
            "looked at another file",
            false,
            &[("", "Edit", pump), ("a", "Read", valve), ("", "Edit", pump)],
        ),
        (
            "the helper wrote it",
            false,
            &[
                ("", "Edit", pump),
                ("a", "Read", pump),
                ("a", "Edit", pump),
                ("", "Edit", pump),
            ],
        ),
        (
            "only a text changed",
            false,
            &[
                ("", "Edit", "README.md"),
                ("a", "Read", "README.md"),
                ("", "Edit", "README.md"),
            ],
        ),
        (
            "a finding was written",
            false,
            &[
                ("", "Edit", pump),
                ("a", "Read", pump),
                ("", "Edit", pump),
                ("", "Edit", finding),
            ],
        ),
    ];
    for (name, asks, calls) in cases {
        let repo = new("branch = \"undercar\"\n");
        for (agent, tool, file) in calls {
            act(&repo, agent, tool, file);
        }
        let text = commit(&repo);
        assert_eq!(text.contains(ASK), asks, "{name}: {text}");
        assert_eq!(text.contains("then undercar save"), asks, "{name}: {text}");
    }

    // Who writes a new file, and whether a helper's look at it counts as a review.
    let fresh = "src/fresh.rs";
    for (writer, asks) in [("", true), ("a", false)] {
        let repo = new("");
        act(&repo, writer, "Write", fresh);
        repo.write(fresh, "fn a() {}\n");
        act(&repo, "a", "Read", fresh);
        act(&repo, "", "Edit", fresh);
        assert_eq!(commit(&repo).contains(ASK), asks, "{writer}");
    }

    // A pull or another branch brought the file, and nobody here changed it before the helper.
    let repo = new("");
    act(&repo, "", "Read", valve);
    repo.write(fresh, "fn a() {}\n");
    act(&repo, "a", "Read", fresh);
    act(&repo, "", "Edit", fresh);
    assert!(!commit(&repo).contains(ASK));

    // The agent wrote a finding with its tool, or with a script.
    for script in [false, true] {
        let repo = new("");
        act(&repo, "", "Edit", pump);
        act(&repo, "a", "Read", pump);
        act(&repo, "", "Edit", pump);
        let more = "undercar/WA-01-01-01-430-005-more.md";
        act(
            &repo,
            "",
            if script { "Read" } else { "Write" },
            if script { finding } else { more },
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
        if script {
            let text = fs::read_to_string(repo.0.path().join(finding)).unwrap();
            repo.write(finding, &format!("{text}\nMore.\n"));
        }
        assert!(!commit(&repo).contains(ASK), "{script}");
    }

    // A script changed the file, and the commit is the first call after it.
    let repo = new("");
    act(&repo, "", "Edit", pump);
    act(&repo, "a", "Read", pump);
    std::thread::sleep(std::time::Duration::from_millis(20));
    repo.write(pump, "// pump\nfn start() { run(6) }\n");
    let text = commit(&repo);
    assert!(text.contains(ASK) && text.contains("430-004"), "{text}");
}

#[test]
fn a_commit_brings_back_the_rules_and_situations_that_no_changed_test_covers() {
    const RULE: &str = "WA-01-01-01-220-001";
    const LIST: &str = "WA-01-01-01-430-002";
    let settings = |more: &str| {
        format!(
            "name = \"org/water\"\nproduct = \"WA\"\n{more}\n[systems]\n01 = \"pumps\"\n\n[components]\n01-01-01 = {{ name = \"Pump\", holds = \"the pump\" }}\n"
        )
    };
    let act = |repo: &Repo, agent: &str, tool: &str, input: Value| {
        let call = json!({ "agent_id": agent, "tool_name": tool, "tool_input": input });
        repo.hook("PreToolUse", call)
    };
    let edit = |repo: &Repo, file: &str| {
        act(repo, "", "Edit", json!({ "file_path": file }));
        let old = fs::read_to_string(repo.0.path().join(file)).unwrap_or_default();
        repo.write(file, &(old + "// more\n"));
    };
    let commit = |repo: &Repo, agent: &str| {
        let command = json!({ "command": "git add . && git commit -m x" });
        act(repo, agent, "Bash", command)
    };
    let new = |more: &str| {
        let repo = Repo::new();
        repo.write(".undercar.toml", &settings(more));
        repo.cite(2, "current", "430");
        // It tells what happened once, and has nothing to try.
        repo.cite(3, "current", "410");
        repo.write("tests/pump.rs", "#[test]\nfn runs() {}\n");
        repo.commit("notes");
        repo
    };

    let repo = new("");
    assert!(!commit(&repo, "").contains(RULE), "nothing changed");
    edit(&repo, "src/valve.rs");
    assert!(!commit(&repo, "").contains(RULE), "no note is about it");
    edit(&repo, "src/pump.rs");
    let text = commit(&repo, "");
    let rule = format!("- {RULE} Why does the pump start slowly? Five steps protect the seal.");
    assert!(text.contains(&rule), "{text}");
    assert!(text.contains(&format!("- {LIST} Why")), "{text}");
    assert!(!text.contains("410-003"), "{text}");
    assert!(!commit(&repo, "").contains(RULE), "once");
    // A helper that commits has heard none of it.
    let text = commit(&repo, "helper");
    assert!(text.contains(RULE) && text.contains(LIST), "{text}");
    // What is committed was looked at then.
    repo.commit("pump");
    assert!(!commit(&repo, "other").contains(RULE));

    // A script changes files, and the commit is the first call that sees it.
    let repo = new("");
    act(&repo, "", "Read", json!({ "file_path": "src/pump.rs" }));
    act(&repo, "", "Bash", json!({ "command": "./change.sh" }));
    repo.write("src/pump.rs", "// other\nfn start() { run(5) }\n");
    assert!(commit(&repo, "").contains(RULE));

    // A changed test counts if it names the note, and any other does not.
    for (test, silent) in [
        ("#[test]\nfn dry() {}\n".to_owned(), false),
        (format!("/// {RULE}\n#[test]\nfn dry() {{}}\n"), true),
    ] {
        let repo = new("");
        edit(&repo, "src/pump.rs");
        edit(&repo, "tests/pump.rs");
        repo.write("tests/pump.rs", &test);
        let text = commit(&repo, "");
        assert_eq!(!text.contains(RULE), silent, "{text}");
        assert!(text.contains(LIST), "{text}");
    }
    // A test in the changed code itself was not necessarily touched.
    let repo = new("");
    repo.write(
        "src/pump.rs",
        &format!("/// {RULE}\n#[test]\nfn dry() {{}}\n"),
    );
    repo.commit("test");
    edit(&repo, "src/pump.rs");
    assert!(commit(&repo, "").contains(RULE));

    let repo = new("[hooks]\nfinish = false\n");
    edit(&repo, "src/pump.rs");
    assert!(!commit(&repo, "").contains(RULE), "switched off");
}

#[test]
fn an_edit_brings_the_notes_about_its_function() {
    const PUMP: &str =
        "fn start() {\n    run(5)\n}\n\nfn stop() {\n    run(0)\n}\n\nfn wait() {\n    run(1)\n}\n";
    let repo = Repo::new();
    repo.write("src/pump.rs", PUMP);
    let note = |n: u8, kind: &str, title: &str, file: &str| {
        repo.write(
            &format!("undercar/WA-01-01-01-{kind}-00{n}-slow.md"),
            &format!(
                "---\nid: {ID}{n}\ncode: WA-01-01-01-{kind}-00{n}\ntitle: {title}\nby: agent\nstatus: current\nfiles: [\"{file}\"]\n---\n\n# {title}\n\nText.\n"
            ),
        );
    };
    for n in 1..4 {
        note(n, "220", "Whole?", "src/pump.rs");
    }
    note(4, "520", "Why does it stop?", "src/pump.rs#stop");
    note(5, "010", "How does it stop?", "src/pump.rs#stop");
    note(6, "430", "Did you stop it twice?", "src/pump.rs#stop");
    note(7, "010", "How does all of it work?", "src/pump.rs");
    let edit = |agent: &str, old: &str, new: &str| {
        let input = json!({ "file_path": "src/pump.rs", "old_string": old, "new_string": new });
        let call = json!({ "agent_id": agent, "tool_name": "Edit", "tool_input": input });
        repo.hook("PreToolUse", call)
    };
    let open = |agent: &str| {
        let call = json!({ "agent_id": agent, "tool_name": "Read", "tool_input": { "file_path": "src/pump.rs" } });
        repo.hook("PreToolUse", call)
    };
    // To open the file brings what is about all of it, and counts the rest.
    let text = open("a");
    assert!(
        text.contains("1 more: undercar links src/pump.rs"),
        "{text}"
    );
    assert!(!text.contains("520-004"), "{text}");
    assert!(
        text.contains("Explained in: How does all of it work?"),
        "{text}"
    );
    assert!(
        text.contains("Situations to try: Did you stop it twice?"),
        "{text}"
    );
    assert_eq!(edit("a", "run(5)", "run(6)"), "", "nothing is about it");
    let text = edit("a", "run(0)", "run(2)");
    assert!(text.starts_with("You are about to change stop.\n1 Undercar note about src/pump.rs:\n- WA-01-01-01-520-004"), "{text}");
    assert!(text.contains("Explained in: How does it stop?"), "{text}");
    assert!(!text.contains("430-006"), "it was named before: {text}");
    assert_eq!(edit("a", "run(0)", "run(3)"), "", "once");
    // Where there are settings, notes are searched for the file first.
    repo.write(".undercar.toml", "name = \"org/water\"\nproduct = \"WA\"\n\n[systems]\n01 = \"pumps\"\n\n[components]\n01-01-01 = { name = \"Pump\", holds = \"the pump\" }\n");
    // An agent that changes a file at once gets them first.
    let text = edit("b", "run(0)", "run(2)");
    let first = text.lines().nth(1).unwrap_or_default();
    assert!(first.starts_with("- WA-01-01-01-520-004"), "{text}");
    assert!(text.contains("Explained in: How does it stop?"), "{text}");
    // A patch names the function too.
    open("c");
    let patch = "*** Begin Patch\n*** Update File: src/pump.rs\n@@\n fn stop() {\n-    run(0)\n+    run(2)\n }\n*** End Patch";
    let call =
        json!({ "agent_id": "c", "tool_name": "apply_patch", "tool_input": { "command": patch } });
    let text = repo.hook("PreToolUse", call);
    assert!(text.contains("520-004"), "{text}");
    // Of calls at the same time, one shows them.
    open("d");
    let all: Vec<String> = std::thread::scope(|scope| {
        let calls: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| edit("d", "run(0)", "run(2)")))
            .collect();
        calls.into_iter().map(|c| c.join().unwrap()).collect()
    });
    let told = all.iter().filter(|t| t.contains("about to change")).count();
    assert_eq!(told, 1, "{all:?}");
    // The rest of the lists is counted, and a skill says who doubts one.
    note(8, "430", "Did you stop it dry?", "src/pump.rs#stop");
    let text = open("e");
    assert!(
        text.contains("430-006 (1 more: undercar links src/pump.rs)")
            || text.contains("430-008 (1 more: undercar links src/pump.rs)"),
        "{text}"
    );
}

#[test]
fn a_type_and_its_function_are_told_apart() {
    let repo = Repo::new();
    fs::remove_file(repo.0.path().join("undercar/WA-01-01-01-220-001-slow.md")).unwrap();
    repo.write("a.py", "class A:\n    x = 1\n    def go(self):\n        a()\n\nclass B:\n    def go(self):\n        b()\n");
    for (n, name) in [(2, "A"), (3, "B")] {
        repo.cite(n, "current", "520");
        let path = format!("undercar/WA-01-01-01-520-00{n}-slow.md");
        let text = fs::read_to_string(repo.0.path().join(&path)).unwrap();
        repo.write(
            &path,
            &text.replace("[src/pump.rs]", &format!("[\"a.py#{name}\"]")),
        );
    }
    let edit = |agent: &str, old: &str| {
        let input = json!({ "file_path": "a.py", "old_string": old, "new_string": "new()" });
        let call = json!({ "agent_id": agent, "tool_name": "Edit", "tool_input": input });
        repo.hook("PreToolUse", call)
    };
    let text = edit("a", "a()");
    let (own, other) = (text.find("520-002").unwrap(), text.find("520-003").unwrap());
    assert!(own < other, "{text}");
    let text = edit("b", "b()");
    let (own, other) = (text.find("520-003").unwrap(), text.find("520-002").unwrap());
    assert!(own < other, "{text}");
}
