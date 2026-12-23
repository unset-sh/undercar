//! `undercar interview`: what is not decided, in which order it is asked, and what becomes of an answer.
use serde_json::json;
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

/// What tells Undercar that an agent runs a command.
const AGENT: [&str; 5] = [
    "CLAUDECODE",
    "CLAUDE_CODE_SESSION_ID",
    "CODEX_THREAD_ID",
    "CODEX_CI",
    "AI_AGENT",
];

struct Repo(tempfile::TempDir);

impl Repo {
    fn new() -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(&["init", "--quiet"]);
        repo.git(&["config", "user.name", "Kim"]);
        repo.git(&["config", "user.email", "kim@example.com"]);
        repo.write(
            ".undercar.toml",
            "name = \"org/water\"\nproduct = \"WA\"\n\n[systems]\n01 = \"pumps\"\n\n[components]\n01-01-01 = { name = \"Pump\", holds = \"the pump\" }\n",
        );
        repo.write("src/pump.rs", "fn start() {}\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "--quiet", "-m", "x"]);
        repo
    }

    fn git(&self, args: &[&str]) {
        let mut git = Command::new("git");
        let out = git.current_dir(self.0.path()).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}");
    }

    fn write(&self, at: &str, text: &str) {
        let path = self.0.path().join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn path(kind: &str, n: u8) -> String {
        format!("undercar/01-pumps/WA-01-01-01-{kind}-00{n}-x.md")
    }

    fn note(&self, kind: &str, n: u8, title: &str, based_on: &str, body: &str) {
        let text = format!(
            "---\nid: 019b4794-4c05-7000-8000-000000000{kind}\ncode: WA-01-01-01-{kind}-00{n}\ntitle: {title}\nstatus: current\nby: agent\nfiles: [src/pump.rs]\nbased_on: [{based_on}]\n---\n\n# {title}\n\n{body}\n"
        );
        // Each note needs an id of its own.
        let text = text.replacen("-8000-0", &format!("-8000-{n}"), 1);
        self.write(&Self::path(kind, n), &text);
    }

    fn question(&self, n: u8, title: &str, based_on: &str) {
        let body = format!(
            "Because of {n}.\n\n**Today:** It runs.\n\n**Options:**\n\n- **Fast:** it wears out.\n- **Slow:** it takes longer.\n\n**Suggested:** Slow, it lasts.\n\n**Against it:** It costs more."
        );
        self.note("540", n, title, based_on, &body);
    }

    fn read(&self, n: u8) -> String {
        fs::read_to_string(self.0.path().join(Self::path("540", n))).unwrap()
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(self.0.path())
            .env("UNDERCAR_HOME", self.0.path().join(".git/home"))
            .env("GIT_ALLOW_PROTOCOL", "file");
        for key in AGENT.iter().chain(&["GIT_AUTHOR_NAME"]) {
            command.env_remove(key);
        }
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut command = self.command(env!("CARGO_BIN_EXE_undercar"));
        command.arg("interview").args(args).output().unwrap()
    }

    fn list(&self) -> String {
        let out = self.run(&[]);
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    /// What a person sees who types these lines at a terminal.
    fn talk(&self, lines: &str) -> String {
        // It stays open until the end, because `script` waits longer once it closes.
        let (input, mut keyboard) = std::io::pipe().unwrap();
        keyboard.write_all(lines.as_bytes()).unwrap();
        let program = format!("{} interview", env!("CARGO_BIN_EXE_undercar"));
        let mut script = self.command("script");
        script.args(["-qec", &program, "/dev/null"]);
        let out = script.stdin(input).output().unwrap();
        String::from_utf8_lossy(&out.stdout).replace('\r', "")
    }

    fn open(&self) -> String {
        let input = json!({
            "hook_event_name": "PreToolUse", "session_id": "s", "cwd": self.0.path(),
            "tool_name": "Read", "tool_input": { "file_path": self.0.path().join("src/pump.rs") },
        });
        let mut hook = self.command(env!("CARGO_BIN_EXE_undercar"));
        let hook = hook
            .arg("hook")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut child = hook.spawn().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.to_string().as_bytes()).unwrap();
        drop(stdin);
        String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
    }
}

fn before(text: &str, first: &str, then: &str) -> bool {
    text.find(first)
        .unwrap_or_else(|| panic!("{first}: {text}"))
        < text.find(then).unwrap_or_else(|| panic!("{then}: {text}"))
}

#[test]
fn what_most_work_waits_for_comes_first_and_what_depends_on_it_later() {
    let repo = Repo::new();
    assert!(repo.list().starts_with("No open question"));
    repo.question(1, "Which colour?", "");
    repo.question(2, "How fast?", "");
    repo.question(3, "Which motor?", "WA-01-01-01-540-002");
    let list = repo.list();
    assert!(list.starts_with("2 open questions to ask now"), "{list}");
    assert!(before(&list, "1  How fast?", "2  Which colour?"), "{list}");
    let blocked =
        "Waits for another question:\n- WA-01-01-01-540-003 Which motor? After WA-01-01-01-540-002";
    assert!(list.contains(blocked), "{list}");
    let known = "   Why:       Because of 2.\n   Today:     It runs.\n   Options:\n     1. Fast: it wears out.\n     2. Slow: it takes longer.\n   Waits:     WA-01-01-01-540-003\n   Suggested: Slow, it lasts.\n   Against:   It costs more.\n";
    assert!(list.contains(known), "{list}");

    // Its answer opens the question that waited.
    let said = repo.run(&["WA-01-01-01-540-002", "Slow, noise matters", "--by", "Kim"]);
    assert!(said.status.success(), "{said:?}");
    let list = repo.list();
    assert!(!list.contains("Waits for another"), "{list}");
    assert!(list.contains("Which motor?"), "{list}");
    let done = "- WA-01-01-01-540-002 How fast? Answer: Slow, noise matters (Kim, 20";
    assert!(list.contains(done), "{list}");
}

#[test]
fn questions_that_wait_for_each_other_are_still_asked() {
    let repo = Repo::new();
    repo.question(3, "Which sound?", "");
    assert!(
        repo.run(&["WA-01-01-01-540-003", "--later"])
            .status
            .success()
    );
    repo.question(1, "Which colour?", "WA-01-01-01-540-002");
    repo.question(2, "How fast?", "WA-01-01-01-540-001");
    let list = repo.list();
    assert!(
        !list.contains("None of these depends")
            && list.contains("After:     WA-01-01-01-540-002\n")
            && list.contains("1  Which colour?")
            && list.contains("2  How fast?"),
        "{list}"
    );
}

#[test]
fn not_now_rests_for_two_weeks() {
    let repo = Repo::new();
    repo.question(1, "Which colour?", "");
    for _ in 0..2 {
        assert!(
            repo.run(&["WA-01-01-01-540-001", "--later"])
                .status
                .success()
        );
    }
    let text = repo.read(1);
    assert_eq!(text.matches("**Asked:**").count(), 1, "{text}");
    assert_eq!(text.matches(", not now, said Kim").count(), 2, "{text}");
    let list = repo.list();
    assert!(list.starts_with("No open question"), "{list}");
    assert!(list.contains("Rests for 14 days"), "{list}");
    let day = text.lines().last().unwrap()[2..12].to_owned();
    repo.write(&Repo::path("540", 1), &text.replace(&day, "2020-01-01"));
    assert!(repo.list().starts_with("1 open question to ask now"));
}

#[test]
fn a_new_answer_takes_the_place_of_the_old_one() {
    let repo = Repo::new();
    repo.question(1, "Which colour?", "");
    for answer in ["Red", "Blue,\n  after all"] {
        assert!(repo.run(&["WA-01-01-01-540-001", answer]).status.success());
    }
    let text = repo.read(1);
    assert!(!text.contains("Red"), "{text}");
    assert!(
        text.contains("\n\n**Answer:** Blue, after all (Kim, 20"),
        "{text}"
    );
    assert!(!repo.run(&["WA-01-01-01-540-001", " "]).status.success());
    assert!(!repo.run(&["WA-01-01-01-540-009", "Red"]).status.success());
    assert!(!repo.run(&["WA-01-01-01-540-001"]).status.success());
}

#[test]
fn an_agent_has_to_say_who_answered() {
    let repo = Repo::new();
    repo.question(1, "Which colour?", "");
    let run = |args: &[&str]| {
        let mut command = repo.command(env!("CARGO_BIN_EXE_undercar"));
        command.env("CLAUDECODE", "1").arg("interview");
        command.args(args).output().unwrap()
    };
    let nobody = run(&["WA-01-01-01-540-001", "Red", "--by", " "]);
    assert!(!nobody.status.success());
    let out = run(&["WA-01-01-01-540-001", "Red"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--by"));
    assert!(!repo.read(1).contains("Answer"));
    assert!(
        run(&["WA-01-01-01-540-001", "Red", "--by", "Kim"])
            .status
            .success()
    );
}

#[test]
fn a_file_says_that_something_is_not_decided() {
    let repo = Repo::new();
    repo.question(1, "How fast?", "");
    let said = repo.open();
    assert!(said.contains("[not decided yet] How fast?"), "{said}");
    assert!(said.contains("Only a person can decide this"), "{said}");
    let repo = Repo::new();
    repo.question(1, "How fast?", "");
    repo.run(&["WA-01-01-01-540-001", "Slow"]);
    let said = repo.open();
    assert!(said.contains("[answered] How fast?"), "{said}");
    assert!(said.contains("Answer: Slow (Kim"), "{said}");
    assert!(!said.contains("Only a person"), "{said}");
}

#[test]
fn doubts_in_other_notes_are_named_until_a_question_covers_them() {
    let repo = Repo::new();
    let body =
        "It is slow. Kim has not decided how slow. Code says `not decided` and \"undecided\" too.";
    repo.note("220", 1, "Is it slow?", "", body);
    let list = repo.list();
    assert!(
        list.contains("- WA-01-01-01-220-001: Kim has not decided how slow."),
        "{list}"
    );
    assert_eq!(list.matches("WA-01-01-01-220-001").count(), 1, "{list}");
    repo.question(1, "How slow?", "WA-01-01-01-220-001");
    assert!(!repo.list().contains("WA-01-01-01-220-001"));
}

#[test]
fn a_person_is_asked_one_question_after_the_other() {
    let repo = Repo::new();
    repo.question(1, "How fast?", "");
    repo.question(2, "Which motor?", "WA-01-01-01-540-001");
    repo.question(3, "Which colour?", "");
    repo.question(4, "Which sound?", "");
    let seen = repo.talk("Yes.\nThe small one, not 2\nnever\n1\n");
    assert!(before(&seen, "1  How fast?", "2  Which motor?"), "{seen}");
    assert!(seen.contains("Written down for 4 questions"), "{seen}");
    assert!(
        repo.read(1)
            .contains("**Answer:** Yes. Slow, it lasts. (Kim, 20")
    );
    assert!(
        repo.read(2)
            .contains("**Answer:** The small one, not 2 (Kim, 20")
    );
    assert!(!Path::new(&repo.0.path().join(Repo::path("540", 3))).exists());
    assert!(
        repo.read(4)
            .contains("**Answer:** Fast: it wears out. (Kim, 20")
    );
    assert!(seen.contains("Written down: Fast: it wears out."), "{seen}");
    // A person has no use for codes.
    assert!(!seen.contains("(WA-01-01-01"), "{seen}");
    assert!(!seen.contains("Waits:"), "{seen}");
}

#[test]
fn a_person_can_stop_and_a_number_without_an_option_is_an_answer() {
    let repo = Repo::new();
    repo.question(1, "How many?", "");
    repo.question(2, "Which motor?", "");
    let seen = repo.talk("30\nstop\n");
    assert!(repo.read(1).contains("**Answer:** 30 (Kim, 20"));
    assert!(!repo.read(2).contains("Answer"));
    assert!(seen.contains("Written down for 1 question."), "{seen}");
}

#[test]
fn a_person_can_change_the_last_answer_and_arrow_keys_are_not_words() {
    let repo = Repo::new();
    repo.question(1, "How many?", "");
    repo.question(2, "Which motor?", "");
    let text = repo.read(1).replace("**Today:**", "**Known:**");
    repo.write(&Repo::path("540", 1), &text);
    let seen = repo.talk("2\nback\nTwo\u{1b}[D\nTwo of them\nThe small one\n");
    assert!(repo.read(1).contains("**Answer:** Two of them (Kim, 20"));
    assert!(!repo.read(1).contains("Slow: it takes longer. (Kim"));
    assert!(repo.read(2).contains("**Answer:** The small one (Kim, 20"));
    assert!(seen.contains("cannot be read"), "{seen}");
    assert!(seen.contains("Written down for 2 questions."), "{seen}");
    assert_eq!(seen.matches("Today:     It runs.").count(), 4, "{seen}");
}

#[test]
fn a_decision_on_lost_ground_is_named_with_its_condition() {
    let repo = Repo::new();
    let body = "Slow, because of the seal.\n\n**Change it when:** the seal is gone.";
    repo.note("330", 1, "What wears out?", "", "The seal.");
    repo.note("520", 1, "Why slow?", "WA-01-01-01-330-001", body);
    assert!(!repo.list().contains("Decisions whose ground"));
    let research = Repo::path("330", 1);
    let text = fs::read_to_string(repo.0.path().join(&research)).unwrap();
    repo.write(
        &research,
        &text.replace("status: current", "status: archived"),
    );
    let named = "- WA-01-01-01-520-001 Why slow? It rests on WA-01-01-01-330-001, which is archived. Change it when: the seal is gone.";
    let list = repo.list();
    assert!(list.contains(named), "{list}");
}

#[test]
fn an_answer_is_shown_as_it_was_said_and_replaces_all_of_the_old_one() {
    let repo = Repo::new();
    repo.question(1, "Which list?", "");
    let old = repo.read(1) + "\n**Answer:** Red, because\nit is visible\n\nThe end.\n";
    repo.write(&Repo::path("540", 1), &old.replace('\n', "\r\n"));
    let said = "Use Vec<String>, not <none> or *a* `b` <!-- c";
    assert!(repo.run(&["WA-01-01-01-540-001", said]).status.success());
    let list = repo.list();
    assert!(list.contains(&format!("Answer: {said} (Kim, 20")), "{list}");
    let text = repo.read(1);
    assert!(
        !text.contains("visible") && text.contains("The end."),
        "{text}"
    );
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
}

#[test]
fn a_day_to_come_and_a_hint_of_the_template_count_for_nothing() {
    let repo = Repo::new();
    repo.question(1, "Which colour?", "");
    repo.question(2, "How fast?", "");
    let hint = "\n**Waits for this:**\n\n- <!-- work that cannot go on -->\n";
    let asked = "\n**Asked:**\n\n* 2999-01-01, not now\n  for a while\n";
    repo.write(&Repo::path("540", 2), &(repo.read(2) + hint + asked));
    let list = repo.list();
    assert!(before(&list, "1  Which colour?", "2  How fast?"), "{list}");
    assert!(
        repo.run(&["WA-01-01-01-540-002", "--later"])
            .status
            .success()
    );
    let text = repo.read(2);
    assert!(text.contains("  for a while\n* 20"), "{text}");
    assert!(repo.list().contains("Rests for 14 days"));
}

#[test]
fn many_rules_do_not_hide_an_open_question() {
    let repo = Repo::new();
    for n in 1..5 {
        repo.note("220", n, "Is it slow?", "", "It is.");
    }
    repo.question(1, "How fast?", "");
    let said = repo.open();
    assert!(said.contains("1 more: undercar links"), "{said}");
    assert!(said.contains("[not decided yet] How fast?"), "{said}");
}
