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
    let text = repo.bad(&[
        "new",
        "00-00-00",
        "010",
        "What?",
        "--by",
        "agent",
        "--done-when",
        "x",
    ]);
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
    assert!(list.contains("shows only once it is merged here"), "{list}");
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
    assert!(
        waits().contains("was put away without an answer"),
        "{}",
        waits()
    );
    repo.good(&["restore", question]);
    let mut other = repo.read("undercar/00-common/PU-00-00-00-540-001-tank.md");
    other = other.replace(question, "PU-00-00-00-540-002");
    let id = other
        .lines()
        .find(|l| l.starts_with("id: "))
        .unwrap()
        .to_owned();
    other = other.replace(&id, "id: 01a29fac-8b7e-7004-bb67-595a1caaa77d");
    repo.write("undercar/00-common/PU-00-00-00-540-002-tank.md", &other);
    repo.good(&["archive", question, "--replaced-by", "PU-00-00-00-540-002"]);
    repo.good(&["archive", "PU-00-00-00-540-002", "--replaced-by", question]);
    assert!(
        waits().contains("was put away without an answer"),
        "{}",
        waits()
    );
    repo.good(&["restore", question]);
    repo.good(&["archive", question, "--replaced-by", &first]);
    assert!(
        waits().contains(&format!("Waits for: {first}")),
        "{}",
        waits()
    );
    repo.write(&path, &on_first.replace(&first, "PU-00-00-00-120-009"));
    assert!(
        waits().contains("PU-00-00-00-120-009, which is not here"),
        "{}",
        waits()
    );
    repo.write(
        &path,
        &on_first.replace(&format!("based_on: [{first}]\n"), ""),
    );
    assert_eq!(waits(), "");
    repo.write(
        &path,
        &(repo.read(&path) + "\n**Waits for:** the new valve\n"),
    );
    let own = repo.read(&path);
    // Without an empty line above it, it counts, too.
    repo.write(&path, &own.replace("\n\n**Waits", "\nIt is old.\n**Waits"));
    assert!(waits().contains("Waits for: the new valve"), "{}", waits());
    let list = "\nIt is old.\n**Waits for:**\n- a pipe\n- a lid\n";
    repo.write(
        &path,
        &own.replace("\n\n**Waits for:** the new valve\n", list),
    );
    assert!(waits().contains("Waits for: a pipe; a lid"), "{}", waits());
    repo.write(&path, &own);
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

#[test]
fn a_tick_does_not_stand_in_for_a_test_that_gave_no_answer() {
    let repo = Repo::new();
    let test = "test `it_stops` in `src/lib.rs`";
    let (code, path) = repo.task("Stop the pump", &["--by", "owner", "--done-when", test]);
    let good = repo.read(&path).replace("[ ]", "[x]");
    let done = ["task", "done", &code];
    // In a sentence, the test runs as well.
    let sentence = "The pump stops: test `it_stops` in `src/lib.rs`, which is new.";
    repo.write(&path, &good.replace(test, sentence));
    let text = repo.bad(&done);
    assert!(text.contains("it fails: still running"), "{text}");
    repo.write(
        &path,
        &good.replace(test, "tests `it_stops` and `b` in `src/lib.rs`"),
    );
    let text = repo.bad(&done);
    assert!(text.contains("not understood"), "{text}");
    repo.write(&path, &good);
    let toml = repo.read("Cargo.toml");
    repo.write(
        "Cargo.toml",
        &(toml + "\n[dependencies]\nnone = { path = \"none\" }\n"),
    );
    let text = repo.bad(&done);
    assert!(
        text.contains("can't run it") || text.contains("did not run"),
        "{text}"
    );
    // A heading is a label, too.
    repo.write(
        &path,
        &good
            .replace("**Done when:**", "## Done when")
            .replace("[x]", "[ ]"),
    );
    let text = repo.bad(&["task", "done", &code, "--proof", "It looks good"]);
    assert!(text.contains(test), "{text}");
}

#[test]
fn a_sentence_about_a_test_takes_the_test_and_a_tick() {
    let repo = Repo::new();
    let test = "The pump stops: test `it_stops` in `src/lib.rs`";
    let (code, path) = repo.task("Stop the pump", &["--by", "owner", "--done-when", test]);
    let done = ["task", "done", &code, "--proof", "Heard nothing"];
    let text = repo.bad(&done);
    assert!(text.contains("it fails: still running"), "{text}");
    repo.write("src/lib.rs", &LIB.replace("false", "true"));
    let text = repo.bad(&done);
    assert!(
        text.contains("its test passes, once it is so, tick it off"),
        "{text}"
    );
    // One that can't run is named before and after someone vouches for it.
    let toml = repo.read("Cargo.toml");
    let broken = format!("{toml}\n[dependencies]\nnone = {{ path = \"none\" }}\n");
    repo.write("Cargo.toml", &broken);
    let text = repo.bad(&done);
    assert!(text.contains("can't run it"), "{text}");
    let ticked = repo.read(&path).replace("[ ]", "[x]");
    repo.write(&path, &ticked);
    let text = repo.good(&done);
    assert!(text.contains(&format!("stands for it: {test}")), "{text}");

    let (code, path) = repo.task("Stop it again", &["--by", "owner", "--done-when", test]);
    repo.write("Cargo.toml", &toml);
    repo.write(&path, &repo.read(&path).replace("[ ]", "[x]"));
    let text = repo.good(&["task", "done", &code]);
    assert!(
        text.contains("1 line ticked off with a test that passes"),
        "{text}"
    );
}

#[test]
fn a_template_of_the_repository_keeps_what_it_asks_of_every_task() {
    let repo = Repo::new();
    let own = "---\nid: # x\ncode: # x\ntitle: # x\nstatus: proposed # until a yes\nby: # who\nfiles:\n  - src/lib.rs # all\nissue: # link\ntags: []\n---\n\n# \n\n<!-- What is left -->\n\n**Risk:** ask first.\n\n**Done when:**\n\n- <!-- one result -->\n- [ ] The changelog names it.\n";
    repo.write("undercar/templates/120-task.md", own);
    let title = "Fix crash: #12 again";
    let (_, path) = repo.task(title, &["--by", "Kim: #1", "--done-when", "It runs."]);
    let text = repo.read(&path);
    let end = "\n\n# Fix crash: #12 again\n\n**Risk:** ask first.\n\n**Done when:**\n\n- [ ] It runs.\n- [ ] The changelog names it.\n";
    assert!(text.ends_with(end), "{text}");
    for want in [
        "by: \"Kim: #1\"\n",
        "files:\n  - src/lib.rs\n",
        "status: current\n",
    ] {
        assert!(text.contains(want), "{want}: {text}");
    }
    assert!(!text.contains("issue") && !text.contains("tags"), "{text}");
    let check = repo.good(&["check"]);
    assert!(!check.contains("LOOK AT"), "{check}");
}

#[test]
fn starting_a_task_loses_nothing_of_its_header() {
    let repo = Repo::new();
    let (code, path) = repo.asked("Stop the pump");
    let good = repo.read(&path);
    let old = good.replace(
        "by: \"owner\"\n",
        "by: [\n  Kim,\n\n  agent\n]\n# about the files\nfiles:\n- src/lib.rs\n",
    );
    repo.on("stop");
    for (end, old) in [("\n", old.clone()), ("\r\n", old.replace('\n', "\r\n"))] {
        repo.write(&path, &old);
        repo.good(&["task", "start", &code, "--by", "owner"]);
        let text = repo.read(&path);
        let want = [
            "by: [\"Kim\",\"agent\",\"owner\"]",
            "# about the files",
            "files:",
            "- src/lib.rs",
            "",
        ];
        assert!(text.contains(&want.join(end)), "{text}");
        let mixed = text.replace("\r\n", "").contains('\n');
        assert!(end == "\n" || !mixed, "{text:?}");
    }
}

#[test]
fn a_task_that_cannot_be_counted_is_named_and_one_of_an_unknown_branch_is_taken() {
    let repo = Repo::new();
    let (code, path) = repo.asked("Stop the pump");
    let good = repo.read(&path);
    repo.write(
        "undercar/00-common/PU-00-00-00-120-007-bad.md",
        "---\ncode: [\n---\n\n# Bad\n",
    );
    let twin = good.replace("Stop", "Oil");
    repo.write("undercar/00-common/PU-00-00-00-120-001-twin.md", &twin);
    let list = repo.good(&["task"]);
    assert!(
        list.contains("2 open tasks") && list.contains("Oil the pump"),
        "{list}"
    );
    assert!(
        part(&list, "Not counted").contains("PU-00-00-00-120-007-bad.md"),
        "{list}"
    );
    fs::remove_file(
        repo.0
            .path()
            .join("repo/undercar/00-common/PU-00-00-00-120-001-twin.md"),
    )
    .unwrap();
    // Somebody began it and has not pushed the branch yet.
    repo.write(
        &path,
        &good.replace("status:", "scope: \"org/pump@new\"\nstatus:"),
    );
    repo.on("other");
    let text = repo.bad(&["task", "start", &code]);
    assert!(text.contains("branch new, which nobody pushed"), "{text}");
    repo.good(&["task", "start", &code, "--take-over"]);
}
