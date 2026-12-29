//! The open tasks: who has them, what they wait for, and what shows that one is done.
use serde_json::json;
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

struct Repo(tempfile::TempDir);

impl Repo {
    /// A clone, because only one knows what is on other branches.
    fn new() -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(".", &["init", "--quiet", "-b", "main", "first"]);
        repo.git(".", &["clone", "--quiet", "first", "repo"]);
        repo.git("repo", &["switch", "--quiet", "-C", "main"]);
        repo.write(
            ".undercar.toml",
            "name = \"org/pump\"\nproduct = \"PU\"\nnotes = \"undercar\"\n",
        );
        repo.write(
            "Cargo.toml",
            "[package]\nname = \"pump\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        );
        repo.write(".gitignore", "target\nCargo.lock\n");
        repo.write("src/lib.rs", LIB);
        repo.good(&["codes", "--write"]);
        repo.commit();
        repo.git("first", &["config", "receive.denyCurrentBranch", "ignore"]);
        repo.git("repo", &["push", "--quiet", "origin", "HEAD:main"]);
        repo.git("repo", &["remote", "set-head", "origin", "main"]);
        repo
    }

    fn git(&self, folder: &str, args: &[&str]) {
        let mut git = Command::new("git");
        git.current_dir(self.0.path().join(folder));
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.com"]);
        git.args(["-c", "commit.gpgsign=false"]);
        assert!(git.args(args).status().unwrap().success(), "{args:?}");
    }

    fn commit(&self) {
        self.git("repo", &["add", "-A"]);
        self.git("repo", &["commit", "--quiet", "--allow-empty", "-m", "x"]);
    }

    fn on(&self, branch: &str) {
        self.git("repo", &["switch", "--quiet", "-C", branch]);
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.path().join("repo").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.path().join("repo").join(path)).unwrap()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut run = Command::new(env!("CARGO_BIN_EXE_undercar"));
        run.args(args)
            .current_dir(self.0.path().join("repo"))
            .env("UNDERCAR_HOME", self.0.path().join("data"))
            .env("XDG_CONFIG_HOME", self.0.path().join("person"));
        run
    }

    fn run(&self, args: &[&str]) -> (bool, String) {
        let out = self.command(args).output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap() + &String::from_utf8_lossy(&out.stderr);
        (out.status.success(), text)
    }

    fn good(&self, args: &[&str]) -> String {
        let (good, text) = self.run(args);
        assert!(good, "{args:?}: {text}");
        text
    }

    fn bad(&self, args: &[&str]) -> String {
        let (good, text) = self.run(args);
        assert!(!good, "{args:?}: {text}");
        text
    }

    /// Makes a task and returns its code and path.
    fn task(&self, title: &str, more: &[&str]) -> (String, String) {
        let out = self.good(&[&["new", "00-00-00", "task", title][..], more].concat());
        let (code, path) = out.trim().split_once(' ').unwrap();
        (code.into(), path.into())
    }

    fn asked(&self, title: &str) -> (String, String) {
        self.task(title, &["--by", "owner", "--done-when", "It is quiet."])
    }

    fn first(&self, session: &str) -> String {
        let folder = self.0.path().join("repo");
        let input = json!({ "hook_event_name": "UserPromptSubmit", "session_id": session, "cwd": folder, "prompt": "Go on" });
        let mut run = self.command(&["hook"]);
        let run = run.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = run.spawn().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.to_string().as_bytes()).unwrap();
        drop(stdin);
        String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
    }
}

const LIB: &str = "pub fn stops() -> bool {\n    false\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn it_stops() {\n        assert!(super::stops(), \"still running\");\n    }\n}\n";

/// The part of the list below a heading.
fn part<'t>(text: &'t str, head: &str) -> &'t str {
    let (_, rest) = text.split_once(&format!("\n{head}")).unwrap_or_default();
    rest.split("\n\n").next().unwrap()
}

#[test]
fn a_task_is_made_in_one_call_and_needs_no_editing() {
    let repo = Repo::new();
    let issue = "https://example.com/issues/7";
    let line = "test `it_stops` in `src/lib.rs`";
    let (_, path) = repo.task(
        "Stop the pump: now",
        &[
            "--by",
            "owner",
            "--done-when",
            line,
            "--done-when",
            "It is quiet.",
            "--issue",
            issue,
        ],
    );
    let text = repo.read(&path);
    let end =
        format!("# Stop the pump: now\n\n**Done when:**\n\n- [ ] {line}\n- [ ] It is quiet.\n");
    assert!(text.ends_with(&end) && !text.contains(" # "), "{text}");
    assert!(text.contains("\nstatus: current\n"), "{text}");
    let check = repo.good(&["check"]);
    assert!(
        !check.contains("LOOK AT") && !check.contains("MUST"),
        "{check}"
    );
    let list = repo.good(&["task"]);
    let free = part(&list, "Can start.");
    for want in ["Stop the pump: now", line, "It is quiet", issue] {
        assert!(free.contains(want), "{want}\n{list}");
    }
    let text = repo.bad(&["new", "00-00-00", "010", "What?", "--done-when", "x"]);
    assert!(text.contains("only a task takes"), "{text}");
}

#[test]
fn a_suggestion_of_an_agent_waits_for_a_yes() {
    let repo = Repo::new();
    let (code, path) = repo.task("Paint it", &["--by", "agent", "--done-when", "It is red."]);
    assert!(part(&repo.good(&["task"]), "Suggested").contains(&code));
    assert!(!repo.first("a").contains("can start"));
    repo.on("paint");
    let text = repo.bad(&["task", "start", &code]);
    assert!(text.contains("only a suggestion"), "{text}");
    let text = repo.bad(&["task", "start", &code, "--by", "agent"]);
    assert!(text.contains("only a person"), "{text}");
    repo.good(&["task", "start", &code, "--by", "owner"]);
    let text = repo.read(&path);
    assert!(text.contains("by: [\"agent\",\"owner\"]"), "{text}");
    assert!(text.contains("status: current"), "{text}");
    assert!(part(&repo.good(&["task"]), "On your branch").contains(&code));
}

#[test]
fn a_task_belongs_to_one_branch_until_that_is_given_up() {
    let repo = Repo::new();
    let (code, _) = repo.asked("Stop the pump");
    let (other, _) = repo.asked("Oil the pump");
    repo.commit();
    assert!(repo.first("a").contains("2 planned tasks can start"));
    assert!(
        repo.bad(&["task", "start", &code])
            .contains("is the main branch")
    );
    repo.on("stop");
    repo.good(&["task", "start", &code]);
    repo.good(&["task", "start", &code]);
    let text = repo.bad(&["task", "start", &other]);
    assert!(
        text.contains("is the record of this branch already"),
        "{text}"
    );
    assert!(!repo.first("b").contains("can start"), "it has its task");
    repo.commit();
    repo.on("else");
    let list = repo.good(&["task"]);
    let away = part(&list, "On other branches");
    assert!(
        away.contains(&code) && away.contains("On the branch stop, last commit"),
        "{list}"
    );
    assert!(repo.first("c").contains("1 planned task can start"));
    let text = repo.bad(&["task", "start", &code]);
    assert!(text.contains("branch stop, last commit"), "{text}");
    repo.good(&["task", "start", &code, "--take-over"]);
    let list = repo.good(&["task"]);
    assert!(part(&list, "On your branch").contains(&code), "{list}");
}

#[test]
fn a_task_waits_for_others_for_an_answer_and_for_what_it_says() {
    let repo = Repo::new();
    let (first, _) = repo.asked("Stop the pump");
    let on_first = [
        "--by",
        "owner",
        "--done-when",
        "It is dry.",
        "--based-on",
        &first,
    ];
    let (second, path) = repo.task("Empty the tank", &on_first);
    let waits = || part(&repo.good(&["task"]), "Wait for something else").to_owned();
    let list = repo.good(&["task"]);
    assert!(
        waits().contains(&format!("Waits for: {first} Stop the pump")),
        "{list}"
    );
    assert!(
        part(&list, "Can start").contains("Needed by 1 open task"),
        "{list}"
    );
    repo.good(&["archive", &first]);
    assert!(waits().contains("was put away and not done"), "{}", waits());
    repo.good(&["restore", &first]);
    let on_first = repo.read(&path);
    repo.good(&[
        "new",
        "00-00-00",
        "question",
        "Which tank?",
        "--by",
        "agent",
        "--file",
        "src/lib.rs",
    ]);
    let question = "PU-00-00-00-540-001";
    repo.write(&path, &on_first.replace(&first, question));
    assert!(
        waits().contains(&format!("an answer to {question} Which tank?")),
        "{}",
        waits()
    );
    repo.good(&["archive", question]);
    assert_eq!(waits(), "");
    repo.write(
        &path,
        &(repo.read(&path) + "\n**Waits for:** the new valve\n"),
    );
    let text = waits();
    assert!(
        text.contains(&second) && text.contains("Waits for: the new valve"),
        "{text}"
    );
}

#[test]
fn only_a_proof_makes_a_task_done() {
    let repo = Repo::new();
    let test = "test `it_stops` in `src/lib.rs`";
    let more = [
        "--by",
        "owner",
        "--done-when",
        test,
        "--done-when",
        "It is quiet.",
    ];
    let (code, path) = repo.task("Stop the pump", &more);
    let (next, _) = repo.task("Empty the tank", &["--by", "owner", "--based-on", &code]);
    repo.commit();
    let done = ["task", "done", &code];
    let text = repo.bad(&done);
    assert!(
        text.contains(&format!("- {test} (it fails: still running)")),
        "{text}"
    );
    assert!(
        text.contains("- It is quiet. (once it is so, tick it off"),
        "{text}"
    );
    // A tick is no proof for what a test can tell.
    repo.write(&path, &repo.read(&path).replace("[ ]", "[x]"));
    let text = repo.bad(&done);
    assert!(
        text.contains("it fails") && !text.contains("- It is quiet"),
        "{text}"
    );
    repo.write("src/lib.rs", &LIB.replace("false", "true"));
    repo.commit();
    let text = repo.good(&done);
    assert!(
        text.contains("1 line checked by Undercar, 1 line only ticked off"),
        "{text}"
    );
    assert!(!text.contains("not committed"), "{text}");
    let list = repo.good(&["task"]);
    assert!(part(&list, "Can start").contains(&next), "{list}");
    assert!(
        list.contains("Put away: 1 done, 0 without a proof"),
        "{list}"
    );
    assert!(repo.bad(&done).contains("put away already"));
    // Without a list, the agent has to say what shows it.
    let text = repo.bad(&["task", "done", &next]);
    assert!(text.contains("--proof"), "{text}");
    repo.write("new.txt", "x");
    let text = repo.good(&[
        "task",
        "done",
        &next,
        "--proof",
        "The \"tank\" is empty: seen",
    ]);
    assert!(
        text.contains("changes that were not committed: The \"tank\" is empty: seen"),
        "{text}"
    );
    repo.good(&["check"]);
}
