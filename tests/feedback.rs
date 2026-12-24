//! What agents say about notes, how sure a note is, and what an agent hears after a break.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Output, Stdio},
};

mod template;

const RULE: &str = "XX-00-04-00-220-001";
const DECISION: &str = "XX-00-04-00-520-001";
const FINDING: &str = "XX-00-04-00-410-001";

/// A server with the code and its notes, and clones of it.
struct Place(tempfile::TempDir);

fn note(code: &str, id: u8, title: &str, more: &str, body: &str) -> String {
    format!(
        "---\nid: 01a28b06-1b78-7707-8f3c-74f5967f2f{id:02}\ncode: {code}\ntitle: {title}\nstatus: current\nfiles: [src/pump.rs]\n{more}---\n\n# {title}\n\n{body}\n"
    )
}

fn at(code: &str) -> String {
    format!("notes/00-common/{code}-x.md")
}

impl Place {
    fn new() -> Self {
        Self(template::copy(|| Self::make().0))
    }

    fn make() -> Self {
        let place = Self(tempfile::tempdir().unwrap());
        fs::create_dir(place.at("hub.git")).unwrap();
        place.git("hub.git", &["init", "--quiet", "--bare", "-b", "main"]);
        fs::create_dir(place.at("a")).unwrap();
        place.git("a", &["init", "--quiet", "-b", "main"]);
        let hub = format!("file://{}", place.at("hub.git").display());
        place.git("a", &["remote", "add", "origin", &hub]);
        let settings = "name = \"org/app\"\nproduct = \"XX\"\nnotes = \"notes\"\n";
        place.write("a", ".undercar.toml", settings);
        place.write("a", "src/pump.rs", "fn drain() {}\n");
        place.write("a", "src/valve.rs", "fn open() {}\n");
        for (code, id, title, more, body) in [
            (
                RULE,
                10,
                "What must hold?",
                "by: agent\n",
                "It must never leak.",
            ),
            (
                DECISION,
                11,
                "Why five?",
                "by: [Sam, agent]\n",
                "Ten broke the seal.",
            ),
            (
                FINDING,
                12,
                "Why is it slow?",
                "by: agent\n",
                "The valve sticks.",
            ),
        ] {
            place.write("a", &at(code), &note(code, id, title, more, body));
        }
        place.good("a", &["codes", "--write"]);
        place.commit("a", "First");
        place.good("a", &["branch"]);
        place.commit("a", "Notes leave");
        let both = ["notes", "rules"];
        let both = both.map(|n| format!("refs/undercar/{n}:refs/heads/undercar/{n}"));
        place.git(
            "a",
            &["push", "--quiet", "origin", "main", &both[0], &both[1]],
        );
        place.git("hub.git", &["config", "gc.auto", "0"]);
        for name in ["b", "c"] {
            place.git("", &["clone", "--quiet", &hub, name]);
            place.good(name, &["sync", "notes"]);
        }
        place
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn write(&self, clone: &str, path: &str, text: &str) {
        let path = self.at(clone).join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn swap(&self, clone: &str, path: &str, from: &str, to: &str) {
        let old = fs::read_to_string(self.at(clone).join(path)).unwrap();
        assert!(old.contains(from), "{old}");
        self.write(clone, path, &old.replacen(from, to, 1));
    }

    fn command(&self, clone: &str, program: &str) -> Command {
        let mut command = Command::new(program);
        command.current_dir(self.at(clone));
        // Each clone stands for a machine of its own.
        command.env("UNDERCAR_HOME", self.at(&format!("home-{clone}")));
        command.env("XDG_CONFIG_HOME", self.at("config"));
        command.env_remove("CLAUDE_CODE_SESSION_ID");
        command.env_remove("CODEX_THREAD_ID");
        for who in ["AUTHOR", "COMMITTER"] {
            command.env(format!("GIT_{who}_NAME"), "t");
            command.env(format!("GIT_{who}_EMAIL"), "t@example.com");
        }
        command
    }

    fn git(&self, clone: &str, args: &[&str]) -> String {
        let mut git = self.command(clone, "git");
        let out = git.args(["-c", "commit.gpgsign=false"]).args(args);
        let out = out.output().unwrap();
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {error}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn commit(&self, clone: &str, why: &str) {
        self.git(clone, &["add", "-A"]);
        self.git(clone, &["commit", "--quiet", "-m", why]);
    }

    fn run(&self, clone: &str, session: &str, args: &[&str]) -> Output {
        let mut run = self.command(clone, env!("CARGO_BIN_EXE_undercar"));
        if !session.is_empty() {
            run.env("CLAUDE_CODE_SESSION_ID", session);
        }
        run.args(args).output().unwrap()
    }

    fn good(&self, clone: &str, args: &[&str]) -> String {
        self.says(clone, "", args)
    }

    fn says(&self, clone: &str, session: &str, args: &[&str]) -> String {
        let out = self.run(clone, session, args);
        let text = String::from_utf8(out.stdout).unwrap();
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {text}{error}");
        text
    }

    fn hook(&self, clone: &str, session: &str, event: &str, extra: Value) -> String {
        let mut input =
            json!({ "hook_event_name": event, "session_id": session, "cwd": self.at(clone) });
        let fields = input.as_object_mut().unwrap();
        fields.extend(extra.as_object().unwrap().clone());
        let mut hook = self.command(clone, env!("CARGO_BIN_EXE_undercar"));
        let hook = hook
            .arg("hook")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut hook = hook.spawn().unwrap();
        let mut stdin = hook.stdin.take().unwrap();
        stdin.write_all(input.to_string().as_bytes()).unwrap();
        drop(stdin);
        let out = hook.wait_with_output().unwrap();
        assert!(out.status.success());
        if out.stdout.is_empty() {
            return String::new();
        }
        let answer: Value = serde_json::from_slice(&out.stdout).unwrap();
        let text = &answer["hookSpecificOutput"]["additionalContext"];
        text.as_str().unwrap().to_owned()
    }

    fn open(&self, clone: &str, session: &str, file: &str) -> String {
        let tool = json!({ "tool_name": "Read", "tool_input": { "file_path": file } });
        self.hook(clone, session, "PreToolUse", tool)
    }

    fn asks(&self, clone: &str, session: &str) -> String {
        self.hook(
            clone,
            session,
            "UserPromptSubmit",
            json!({ "prompt": "go on" }),
        )
    }

    /// Lets the last line of every session be from long ago.
    fn pause(&self, clone: &str) {
        let folder = self.at(&format!("home-{clone}/log"));
        for file in fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|e| e == "csv") {
                let text = fs::read_to_string(&path).unwrap();
                let year = jiff::Timestamp::now().to_string()[..5].to_owned();
                fs::write(path, text.replace(&format!("\n{year}"), "\n2020-")).unwrap();
            }
        }
    }
}

#[test]
fn a_note_says_who_stands_behind_it_and_how_it_was_checked() {
    let place = Place::new();
    let text = place.open("b", "s", "src/pump.rs");
    assert!(
        text.contains(&format!("- {RULE} [by an agent, approved] What")),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "- {DECISION} [by a person and an agent, approved] Why"
        )),
        "{text}"
    );
    assert!(
        text.contains("Why is it slow? [by an agent, unchecked] Open"),
        "{text}"
    );
    let read = place.good("b", &["read", DECISION]);
    assert!(!text.contains("Sam"), "{text}");
    assert!(read.contains("by a person and an agent"), "{read}");
    place.says("c", "", &["mark", FINDING, "right", "Timed it, 3 s."]);
    place.good("b", &["sync", "notes"]);
    let text = place.open("b", "t", "src/pump.rs");
    assert!(
        text.contains("Why is it slow? [by an agent, checked 20"),
        "{text}"
    );
}

#[test]
fn a_doubt_reaches_the_next_agent_until_the_words_change() {
    let place = Place::new();
    let text = place.open("b", "s", "src/pump.rs");
    assert_eq!(text.matches("undercar mark CODE").count(), 1, "{text}");
    let text = place.says("b", "s", &["mark", DECISION, "wrong", "Seven works too."]);
    assert!(
        text.starts_with(&format!("marked {DECISION} as wrong.")),
        "{text}"
    );
    // It is on the server at once, and touches neither the code nor other notes.
    assert_eq!(place.git("b", &["status", "--short"]), "");
    let names = ["show", "--format=%s", "--name-only", "undercar/notes"];
    let last = place.git("hub.git", &names);
    assert!(
        last.starts_with(&format!("Mark {DECISION} as wrong: Seven works too.")),
        "{last}"
    );
    assert_eq!(last.matches("marks/").count(), 1, "{last}");

    place.good("c", &["sync", "notes"]);
    let text = place.open("c", "t", "src/pump.rs");
    assert!(
        text.contains("\"Seven works too.\" Check it before"),
        "{text}"
    );
    assert!(text.contains("Ten broke the seal."), "{text}");
    for args in [
        &["read", DECISION][..],
        &["links", "src/pump.rs"],
        &["check"],
        &["log"],
    ] {
        let text = place.good("c", args);
        assert!(text.contains("Seven works too."), "{args:?}: {text}");
    }
    let text = place.good("c", &["search", "why five seal"]);
    assert!(text.contains("Seven works too."), "{text}");
    // No answer takes a mark for a text about the code.
    let text = place.good("c", &["search", "useless words files about"]);
    assert!(!text.contains("marks/"), "{text}");

    // A check answers it, and a later doubt counts again.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    place.says(
        "c",
        "t",
        &["mark", DECISION, "right", "Tried seven, it broke."],
    );
    let text = place.open("c", "u", "src/pump.rs");
    assert!(
        !text.contains("Doubted") && text.contains("checked 20"),
        "{text}"
    );
    std::thread::sleep(std::time::Duration::from_millis(1100));
    place.says("c", "u", &["mark", FINDING, "wrong", "It is the filter."]);
    let text = place.open("c", "v", "src/pump.rs");
    assert!(
        text.contains("  Doubted on 20") && text.contains("\"It is the filter.\""),
        "{text}"
    );
    // Another link or field changes nothing, and other words end it.
    place.swap("c", &at(FINDING), "by: agent", "by: agent\ntags: []");
    assert!(
        place
            .good("c", &["read", FINDING])
            .contains("It is the filter.")
    );
    place.swap("c", &at(FINDING), "The valve sticks.", "The filter sticks.");
    assert!(
        !place
            .good("c", &["read", FINDING])
            .contains("It is the filter.")
    );
}

#[test]
fn a_doubt_about_a_dropped_attempt_comes_with_it() {
    let place = Place::new();
    let code = "XX-00-00-00-410-009";
    let body = "No.\n\n**Dropped because:** the seal is the limit.";
    let text = note(code, 19, "Does a cache help?", "by: agent\n", body);
    place.write("b", &at(code), &text);
    place.good("b", &["save", "Tried a cache"]);
    place.says("b", "s", &["mark", code, "wrong", "The seal is new."]);
    let text = place.open("b", "t", "src/pump.rs");
    let dropped = format!(
        "Tried before and dropped: Does a cache help? [by an agent, unchecked] undercar read {code}\n  Doubted on "
    );
    assert!(text.contains(&dropped), "{text}");
    assert_eq!(text.matches("The seal is new.").count(), 1, "{text}");
}

#[test]
fn a_useless_note_moves_down_and_a_rule_stays_whole() {
    let place = Place::new();
    let decision = "XX-00-04-00-520-002";
    let text = note(
        decision,
        13,
        "Why blue?",
        "by: agent\n",
        "Red hurt the eyes.",
    );
    place.write(
        "b",
        &at(decision),
        &text.replace("[src/pump.rs]", "[src/pump.rs, src/valve.rs]"),
    );
    place.says("b", "", &["save", "Colour"]);
    let order = |text: &str| {
        let place = |code: &str| text.find(code).unwrap_or_else(|| panic!("{code}: {text}"));
        place(RULE) < place(DECISION) && place(DECISION) < place(decision)
    };
    // The rule and both decisions count here, although nobody approved the new one yet.
    let text = place.open("b", "s", "src/pump.rs");
    assert!(order(&text), "{text}");
    for session in ["s", "t"] {
        place.open("b", session, "src/pump.rs");
        place.says(
            "b",
            session,
            &["mark", DECISION, "useless", "Only about the seal."],
        );
        place.says("b", session, &["mark", RULE, "useless", "Too general."]);
        // The same agent twice is still one.
        place.says(
            "b",
            session,
            &["mark", DECISION, "useless", "Only about the seal."],
        );
        let text = place.open("b", &format!("after-{session}"), "src/pump.rs");
        assert!(text.find(decision) < text.find(DECISION), "{text}");
        assert!(text.find(RULE) < text.find(decision), "{text}");
        assert!(text.contains("It must never leak."), "{text}");
        assert_eq!(
            text.contains("Ten broke the seal."),
            session == "s",
            "{text}"
        );
        assert_eq!(
            text.contains("2 agents had no use for it here"),
            session == "t",
            "{text}"
        );
    }
}

#[test]
fn a_mark_needs_a_target_a_place_and_a_harmless_reason() {
    let place = Place::new();
    let bad = |args: &[&str], why: &str| {
        let out = place.run("b", "s", &[&["mark"], args].concat());
        let text = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(
            !out.status.success() && text.contains(why),
            "{args:?}: {text}"
        );
    };
    bad(&["XX-00-04-00-520-009", "wrong", "x"], "there is no note");
    bad(
        &["nothing", "wrong", "x"],
        "no code of a note, no guide, no skill and no file",
    );
    bad(&[DECISION, "wrong", " "], "say why");
    bad(&[DECISION, "useless", "x"], "--file PATH");
    bad(
        &[DECISION, "useless", "x", "--file", "src/no.rs"],
        "is no file here",
    );
    let key = format!("The key is AKIA{}", "A".repeat(16));
    bad(&[DECISION, "wrong", &key], "an AWS key");
    assert!(!place.at("b/notes/marks").exists());
    place.swap("b", &at(FINDING), "sticks", "hangs");
    bad(&[FINDING, "wrong", "x"], "nobody else has");
    place.says("b", "s", &["mark", "review-change", "useless", "Too long."]);
    // Edits of others stay unsaved, and a guide or file can be marked as well.
    place.says("b", "s", &["mark", "git", "useless", "I knew all that."]);
    place.says(
        "b",
        "s",
        &["mark", "src/valve.rs", "wrong", "Its comment lies."],
    );
    assert!(
        place
            .git("b/notes", &["status", "--short"])
            .contains(FINDING)
    );
    for path in [
        "./src/valve.rs",
        place.at("b/src/pump.rs").to_str().unwrap(),
    ] {
        place.says(
            "b",
            "s",
            &["mark", DECISION, "useless", "x", "--file", path],
        );
    }
    let log = place.good("b", &["log"]);
    assert!(
        log.contains("- git: useless on")
            && log.contains("- review-change: useless on")
            && log.contains("- src/valve.rs: wrong on"),
        "{log}"
    );
}

#[test]
fn after_a_break_an_agent_hears_what_changed_among_what_it_saw() {
    let place = Place::new();
    place.git("b", &["checkout", "--quiet", "-b", "work"]);
    place.open("b", "s", "src/pump.rs");
    place.open("b", "s", "src/valve.rs");
    assert_eq!(place.asks("b", "s"), "", "nothing changed");
    // The agent pushes its work, and a person merges it.
    place.write("b", "src/new.rs", "fn new() {}\n");
    place.commit("b", "Add new");
    place.git("b", &["push", "--quiet", "origin", "work"]);
    place.hook("b", "s", "Stop", json!({}));
    place.git("c", &["fetch", "--quiet"]);
    place.git(
        "c",
        &[
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "Merge work",
            "origin/work",
        ],
    );
    // Others change a file and two notes that it saw, and a file that it did not see.
    place.write("c", "src/pump.rs", "fn drain() { slowly() }\n");
    place.write("c", "README.md", "Hello\n");
    place.commit("c", "Drain slowly");
    place.git("c", &["push", "--quiet", "origin", "main"]);
    place.swap("c", &at(FINDING), "The valve sticks.", "The filter sticks.");
    let other = "XX-00-04-00-410-002";
    let text = note(other, 14, "Why hot?", "by: agent\n", "No idea.");
    place.write("c", &at(other), &text.replace("src/pump.rs", "README.md"));
    place.good("c", &["save", "Found the cause"]);

    place.pause("b");
    let text = place.asks("b", "s");
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines[0], "Changed since you last looked:", "{text}");
    assert!(
        lines[1].starts_with("- main now has your commits of work, up to "),
        "{text}"
    );
    assert_eq!(
        lines[2],
        "- main changed 1 file that you opened, and your branch does not have that: src/pump.rs (\"Drain slowly\")"
    );
    assert!(
        lines[3].starts_with(&format!("- {FINDING} [by an agent, unchecked]")),
        "{text}"
    );
    assert!(lines[3].contains("The filter sticks."), "{text}");
    assert_eq!(lines.len(), 4, "{text}");
    assert_eq!(place.asks("b", "s"), "", "once");

    // A new session has nothing old in its head.
    let text = place.asks("b", "fresh");
    assert!(!text.contains("Changed since"), "{text}");

    // What it saves itself is no news, and an archived note is.
    place.swap(
        "b",
        &at(FINDING),
        "The filter sticks.",
        "The filter is old.",
    );
    place.says("b", "s", &["save", "Better"]);
    assert_eq!(place.asks("b", "s"), "");
    place.good("c", &["sync", "notes"]);
    place.good("c", &["archive", FINDING, "--reason", "The filter is gone"]);
    place.good("c", &["save", "Gone"]);
    place.pause("b");
    let text = place.asks("b", "s");
    assert!(
        text.contains(&format!(
            "- {FINDING} no longer holds, it was archived: The filter is gone"
        )),
        "{text}"
    );
}

#[test]
fn a_handoff_says_what_main_got_since() {
    let place = Place::new();
    let code = "XX-00-04-00-140-001";
    let id = uuid::Uuid::now_v7().to_string();
    let text = note(
        code,
        15,
        "What is left?",
        "by: agent\n",
        "The pump is next.",
    );
    let start = text.find("01a28b06").unwrap();
    let text = text.replace(&text[start..start + 36], &id);
    place.write("c", &at(code), &text);
    place.good("c", &["save", "Stop here"]);
    place.good("b", &["sync", "notes"]);
    let first = place.asks("b", "s");
    assert!(
        first.contains("The pump is next.") && !first.contains("Since then"),
        "{first}"
    );
    std::thread::sleep(std::time::Duration::from_millis(2100));
    place.write("c", "src/pump.rs", "fn drain() { done() }\n");
    place.commit("c", "Finish the pump");
    place.git("c", &["push", "--quiet", "origin", "main"]);
    place.git("b", &["fetch", "--quiet"]);
    place.git(
        "b",
        &[
            "fetch",
            "--quiet",
            "origin",
            "+refs/heads/main:refs/undercar/heads/main",
        ],
    );
    let text = place.asks("b", "t");
    assert!(
        text.contains(
            "Since then, main got 1 commit in files that it names, the newest: \"Finish the pump\"."
        ),
        "{text}"
    );
}

/// Two calls at once are common, because agents run commands side by side.
#[test]
fn marks_and_notes_that_are_saved_at_the_same_time_all_arrive() {
    let place = Place::new();
    place.swap("b", &at(FINDING), "sticks", "hangs");
    std::thread::scope(|scope| {
        let place = &place;
        scope.spawn(|| place.says("b", "s", &["save", "Clearer"]));
        for (session, code) in [("s", RULE), ("s", DECISION), ("t", DECISION), ("u", RULE)] {
            scope.spawn(move || place.says("b", session, &["mark", code, "wrong", "No."]));
        }
    });
    let all = ["ls-tree", "-r", "--name-only", "undercar/notes"];
    let all = place.git("hub.git", &all);
    assert_eq!(all.matches("marks/").count(), 4, "{all}");
    let note = ["grep", "-c", "hangs", "undercar/notes"];
    assert!(place.git("hub.git", &note).contains(FINDING));
    assert!(
        !place
            .git("b/notes", &["status", "--short"])
            .contains("marks/")
    );
}

#[test]
fn what_an_agent_saves_hides_nothing_from_it_that_others_changed() {
    let place = Place::new();
    place.open("b", "s", "src/pump.rs");
    place.swap("b", &at(FINDING), "The valve sticks.", "The filter sticks.");
    place.says("b", "s", &["save", "Better"]);
    assert_eq!(place.asks("b", "s"), "");
    // Another agent goes on with the same note, and doubts one that the first has seen.
    place.good("c", &["sync", "notes"]);
    place.swap("c", &at(FINDING), "The filter sticks.", "The pump is old.");
    place.says("c", "t", &["save", "Found it"]);
    place.says("c", "t", &["mark", DECISION, "wrong", "Seven works too."]);
    // Its own mark brings all of that along.
    place.says("b", "s", &["mark", RULE, "wrong", "It leaks."]);
    let text = place.asks("b", "s");
    assert!(text.contains("The pump is old."), "{text}");
    assert!(text.contains("\"Seven works too.\" Check it"), "{text}");
    assert!(!text.contains(RULE), "its own mark is no news: {text}");
    assert_eq!(place.asks("b", "s"), "", "once");
}
