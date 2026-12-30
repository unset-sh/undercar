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

#[test]
fn an_agent_takes_back_only_its_own_mark() {
    let place = Place::new();
    let marks = || {
        let all = ["ls-tree", "-r", "--name-only", "undercar/notes"];
        place.git("hub.git", &all).matches("marks/").count()
    };
    let fails = |clone: &str, session: &str, args: &[&str], why: &str| {
        let out = place.run(clone, session, args);
        let text = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(!out.status.success() && text.contains(why), "{text}");
    };
    let back = ["mark", DECISION, "withdraw"];
    let text = place.says("b", "s", &["mark", DECISION, "wrong", "Seven works too."]);
    assert!(
        text.contains(&format!("undercar mark {DECISION} withdraw")),
        "{text}"
    );
    place.says("b", "t", &["mark", DECISION, "wrong", "Eight works too."]);
    // Neither somebody else nor a call without a session can take one back.
    place.good("c", &["sync", "notes"]);
    fails("c", "u", &back, "this session has no mark on");
    fails("c", "", &back, "by the session of the client");
    fails("b", "t", &["mark", DECISION, "wrong"], "WHY");
    let place_too = [&back[..], &["--file", "src/pump.rs"]].concat();
    fails("b", "t", &place_too, "Leave out --file");
    let key = format!("The key is AKIA{}", "A".repeat(16));
    fails("b", "t", &[&back[..], &[&key]].concat(), "an AWS key");
    assert_eq!(marks(), 2);

    // An edit of the same note that nobody saved is no obstacle, and stays unsaved.
    place.swap("b", &at(DECISION), "Ten broke", "Eleven broke");
    let text = place.says("b", "t", &[&back[..], &["Wrong note."]].concat());
    assert!(
        text.starts_with(&format!(
            "withdrew your mark on {DECISION}, which said wrong."
        )),
        "{text}"
    );
    let last = place.git("hub.git", &["log", "-1", "--format=%s", "undercar/notes"]);
    assert_eq!(
        last.trim(),
        format!("Withdraw a mark on {DECISION}: Wrong note.")
    );
    let status = place.git("b/notes", &["status", "--short"]);
    assert!(
        status.contains(DECISION) && !status.contains("marks/"),
        "{status}"
    );
    place.good("c", &["sync", "notes"]);
    let text = place.open("c", "v", "src/pump.rs");
    assert!(
        text.contains("Seven works too.") && !text.contains("Eight"),
        "{text}"
    );
    fails("b", "t", &back, "this session has no mark on");

    // Whoever deleted the file by hand gets the same. The other clone then has no doubt left.
    fs::remove_dir_all(place.at("b/notes/marks")).unwrap();
    place.says("b", "s", &back);
    assert_eq!(marks(), 0);
    place.good("c", &["sync", "notes"]);
    let text = place.open("c", "w", "src/pump.rs");
    assert!(!text.contains("Doubted"), "{text}");
    assert!(!place.good("c", &["log"]).contains("works too"));

    // Afterwards the same agent can say something else, and take that back too.
    let valve = ["--file", "src/valve.rs"];
    let useless = ["mark", FINDING, "useless", "Only about pumps."];
    place.says("b", "s", &[&useless[..], &valve].concat());
    let text = place.says("b", "s", &["mark", FINDING, "withdraw"]);
    assert!(text.contains("said useless at src/valve.rs."), "{text}");
    place.says("b", "s", &["mark", FINDING, "right", "I ran it."]);
    let text = place.says("b", "s", &["mark", FINDING, "withdraw"]);
    assert!(text.contains("which said right."), "{text}");
    assert_eq!(marks(), 0);
}

#[test]
fn a_mark_can_be_taken_back_without_the_server_and_beside_other_calls() {
    let place = Place::new();
    place.says("b", "s", &["mark", DECISION, "wrong", "Seven."]);
    fs::rename(place.at("hub.git"), place.at("away.git")).unwrap();
    let out = place.run("b", "s", &["mark", DECISION, "withdraw"]);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        !out.status.success() && text.contains("Others may still see it"),
        "{text}"
    );
    assert!(text.contains("\n  Withdraw a mark on"), "no name: {text}");
    // A mark that never left this machine goes as well.
    place.run("b", "s", &["mark", RULE, "wrong", "Never sent."]);
    place.run("b", "s", &["mark", RULE, "withdraw"]);
    let text = place.open("b", "t", "src/pump.rs");
    assert!(!text.contains("Doubted"), "{text}");
    fs::rename(place.at("away.git"), place.at("hub.git")).unwrap();
    // Someone else saves first.
    place.says("c", "u", &["mark", FINDING, "wrong", "The filter."]);
    place.good("b", &["sync", "notes"]);
    let all = ["ls-tree", "-r", "--name-only", "undercar/notes"];
    let marks = || place.git("hub.git", &all).matches("marks/").count();
    assert_eq!(marks(), 1);

    // Whoever repeats it once the server is back sends it. Someone else has none to repeat.
    place.says("b", "s", &["mark", DECISION, "wrong", "Six."]);
    fs::rename(place.at("hub.git"), place.at("away.git")).unwrap();
    for _ in 0..2 {
        let out = place.run("b", "s", &["mark", DECISION, "withdraw"]);
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(text.contains("Others may still see it"), "{text}");
    }
    fs::rename(place.at("away.git"), place.at("hub.git")).unwrap();
    assert_eq!(marks(), 2);
    let other = place.run("b", "t", &["mark", DECISION, "withdraw"]);
    assert!(!other.status.success());
    let text = place.says("b", "s", &["mark", DECISION, "withdraw"]);
    assert!(text.contains("no longer sees it"), "{text}");
    assert_eq!(marks(), 1);

    for session in ["x", "y"] {
        place.says("b", session, &["mark", DECISION, "wrong", "No."]);
    }
    std::thread::scope(|scope| {
        let place = &place;
        for session in ["x", "y"] {
            scope.spawn(move || place.says("b", session, &["mark", DECISION, "withdraw"]));
        }
        scope.spawn(|| place.good("b", &["sync", "notes"]));
        scope.spawn(|| place.says("b", "z", &["mark", RULE, "wrong", "No."]));
        scope.spawn(|| place.says("c", "u", &["mark", FINDING, "withdraw"]));
    });
    assert_eq!(marks(), 1);
}

#[test]
fn a_mark_in_a_repository_without_notes_branches_leaves_with_the_next_commit() {
    let place = Place::new();
    fs::create_dir(place.at("d")).unwrap();
    place.git("d", &["init", "--quiet", "-b", "main"]);
    let settings = "name = \"org/app\"\nproduct = \"XX\"\nnotes = \"notes\"\n";
    place.write("d", ".undercar.toml", settings);
    place.write("d", "src/pump.rs", "fn drain() {}\n");
    let text = note(FINDING, 12, "Why is it slow?", "by: agent\n", "It sticks.");
    place.write("d", &at(FINDING), &text);
    place.commit("d", "First");
    place.says("d", "s", &["mark", FINDING, "wrong", "The filter."]);
    let text = place.says("d", "s", &["mark", FINDING, "withdraw"]);
    assert!(text.contains("leaves with your next commit"), "{text}");
    assert_eq!(place.git("d", &["status", "--short"]), "");
}

#[test]
fn a_withdrawal_that_a_lost_note_stops_says_so() {
    let place = Place::new();
    place.says("b", "s", &["mark", DECISION, "wrong", "Seven."]);
    fs::remove_file(
        place
            .at("b/notes")
            .join(at(FINDING).trim_start_matches("notes/")),
    )
    .unwrap();
    let out = place.run("b", "s", &["mark", DECISION, "withdraw"]);
    let text = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        !out.status.success() && text.contains("nothing was withdrawn"),
        "{text}"
    );
}

#[test]
fn a_withdrawal_survives_a_note_that_two_agents_changed() {
    let place = Place::new();
    let finding = at(FINDING);
    let marks = || {
        let all = ["ls-tree", "-r", "--name-only", "undercar/notes"];
        place.git("hub.git", &all).matches("marks/").count()
    };
    place.says("b", "s", &["mark", RULE, "wrong", "It may."]);
    fs::rename(place.at("hub.git"), place.at("away.git")).unwrap();
    let old = fs::read_to_string(place.at("b").join(&finding)).unwrap();
    let last = old.lines().last().unwrap();
    place.swap("b", &finding, last, "Text of b.");
    place.run("b", "s", &["save", "B"]);
    fs::rename(place.at("away.git"), place.at("hub.git")).unwrap();
    place.swap("c", &finding, last, "Text of c.");
    place.good("c", &["save", "C"]);
    let out = place.run("b", "s", &["mark", RULE, "withdraw"]);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        !out.status.success() && text.contains("changed the same lines"),
        "{text}"
    );
    // What it advises works, and takes the mark along.
    place.write("b", &finding, &old.replace(last, "Text of both."));
    place.says("b", "s", &["save", "Both"]);
    assert_eq!(marks(), 0);
    let whys = place.git("hub.git", &["log", "--format=%s", "undercar/notes"]);
    assert!(
        whys.contains(&format!("Withdraw a mark on {RULE}")),
        "{whys}"
    );

    // A draft that gets two versions is named, although the mark itself was shared.
    place.good("c", &["sync", "notes"]);
    place.swap("b", &finding, "Text of both.", "Draft of b.");
    place.swap("c", &finding, "Text of both.", "Newer text of c.");
    place.good("c", &["save", "C again"]);
    let text = place.says("b", "s", &["mark", DECISION, "wrong", "No."]);
    assert!(text.contains("Both versions are now in the file"), "{text}");
}

#[test]
fn a_repaired_folder_brings_no_withdrawn_mark_back() {
    let place = Place::new();
    place.says("c", "s", &["mark", DECISION, "wrong", "No."]);
    place.good("b", &["sync", "notes"]);
    place.swap("b", &at(FINDING), "\n---\n", "\n---\n\nA draft.\n");
    // Another save here keeps the draft with all that is in the folder.
    place.says("b", "t", &["mark", RULE, "right", "Yes."]);
    place.says("c", "s", &["mark", DECISION, "withdraw"]);
    place.good("b", &["sync", "notes"]);
    fs::remove_file(place.at("b").join(at(RULE))).ok();
    fs::remove_file(place.at("b").join(at(FINDING))).unwrap();
    let text = place.good("b", &["sync", "notes"]);
    assert!(text.contains("restored"), "{text}");
    let marks = fs::read_dir(place.at("b/notes/marks")).unwrap().count();
    assert_eq!(marks, 1, "only the one of t");

    // One that was new when the draft was kept, and saved and taken back since.
    place.says("b", "u", &["mark", DECISION, "wrong", "No."]);
    place.good("c", &["sync", "notes"]);
    place.says("c", "u", &["mark", DECISION, "withdraw"]);
    place.good("b", &["sync", "notes"]);
    fs::remove_file(place.at("b").join(at(FINDING))).unwrap();
    place.good("b", &["sync", "notes"]);
    let marks = fs::read_dir(place.at("b/notes/marks")).unwrap().count();
    assert_eq!(marks, 1, "only the one of t");
}
