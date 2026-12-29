//! The record of the need behind a branch: who writes it, who hears it, and when it is over.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Output, Stdio},
};

struct Repo(tempfile::TempDir);

impl Repo {
    /// A clone, because only one knows which commits are on the main branch.
    fn new() -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(".", &["init", "--quiet", "-b", "main", "first"]);
        let text = "name = \"org/app\"\nproduct = \"AP\"\nnotes = \"undercar\"\n";
        fs::write(repo.0.path().join("first/.undercar.toml"), text).unwrap();
        repo.good("first", &["codes", "--write"]);
        repo.commit("first");
        repo.git(".", &["clone", "--quiet", "first", "repo"]);
        repo.git("repo", &["switch", "--quiet", "-c", "fix/login"]);
        repo
    }

    fn git(&self, folder: &str, args: &[&str]) {
        let mut git = Command::new("git");
        git.current_dir(self.0.path().join(folder));
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.com"]);
        git.args(["-c", "commit.gpgsign=false"]);
        assert!(git.args(args).status().unwrap().success(), "{args:?}");
    }

    fn commit(&self, folder: &str) {
        self.git(folder, &["add", "."]);
        self.git(folder, &["commit", "--quiet", "--allow-empty", "-m", "x"]);
    }

    fn undercar(&self, folder: &str, args: &[&str]) -> Command {
        let mut run = Command::new(env!("CARGO_BIN_EXE_undercar"));
        run.args(args)
            .current_dir(self.0.path().join(folder))
            .env("UNDERCAR_HOME", self.0.path().join("data"))
            .env("XDG_CONFIG_HOME", self.0.path().join("person"));
        run
    }

    fn run(&self, args: &[&str]) -> Output {
        self.undercar("repo", args).output().unwrap()
    }

    fn good(&self, folder: &str, args: &[&str]) -> String {
        let out = self.undercar(folder, args).output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {text}{error}");
        text
    }

    /// Makes the record with this text and returns its path.
    fn record(&self) -> String {
        let args = [
            "new",
            "00-00-00",
            "task",
            "Why does the login wait?",
            "--branch",
            "--by",
            "agent",
        ];
        let path = self.good("repo", &args);
        let path = path.trim().split_once(' ').unwrap().1.to_owned();
        let all = self.read(&path);
        assert!(all.contains("scope: \"org/app@fix/login\""), "{all}");
        let (head, _) = all.split_once("- **Need:**").unwrap();
        self.write(
            &path,
            &format!("{head}- **Need:** People wait too long.\n\n## More\n\nLong.\n"),
        );
        path
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.path().join("repo").join(path)).unwrap()
    }

    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.path().join("repo").join(path), text).unwrap();
    }

    fn hook(&self, session: &str, event: &str, extra: Value) -> String {
        let folder = self.0.path().join("repo");
        let mut input = json!({ "hook_event_name": event, "session_id": session, "cwd": folder });
        let extra = extra.as_object().unwrap().clone();
        input.as_object_mut().unwrap().extend(extra);
        let mut run = self.undercar("repo", &["hook"]);
        let run = run.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = run.spawn().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.to_string().as_bytes()).unwrap();
        drop(stdin);
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        let said: Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
        let said = said["hookSpecificOutput"]["additionalContext"].as_str();
        said.unwrap_or_default().to_owned()
    }

    fn task(&self, session: &str) -> String {
        self.hook(session, "UserPromptSubmit", json!({ "prompt": "Go on" }))
    }

    fn shortened(&self, session: &str) -> String {
        self.hook(session, "SessionStart", json!({ "source": "compact" }))
    }
}

const ASKS: &str = "has no record of the need";

#[test]
fn an_agent_is_asked_for_a_record_only_when_work_goes_on() {
    let repo = Repo::new();
    assert!(!repo.task("a").contains(ASKS), "nothing is done yet");
    assert!(repo.shortened("a").contains(ASKS));
    repo.commit("repo");
    let said = repo.task("b");
    assert!(
        said.contains(ASKS) && said.contains("task \"Why ...?\" --branch"),
        "{said}"
    );
    assert!(!repo.task("b").contains(ASKS), "once is enough");
    assert!(!repo.shortened("b").contains(ASKS), "also later");
    repo.git("repo", &["switch", "--quiet", "main"]);
    assert!(!repo.shortened("c").contains(ASKS));
}

#[test]
fn whoever_goes_on_with_a_branch_gets_its_record() {
    let repo = Repo::new();
    let path = repo.record();
    repo.good("repo", &["check"]);
    let said = repo.task("a");
    assert!(
        said.contains(&format!("({path}):\n- **Need:** People wait too long.\n")),
        "{said}"
    );
    assert!(!said.contains("Long.") && !said.contains(ASKS), "{said}");
    assert!(repo.shortened("a").contains("People wait"));
    repo.write("a.rs", "fn a() {}\n");
    let page = repo.good("repo", &["check", "--review"]);
    assert!(
        page.contains("- **Need:** People wait") || page.contains("Need:"),
        "{page}"
    );
    repo.git("repo", &["switch", "--quiet", "-c", "other"]);
    assert!(!repo.task("b").contains("People wait"));
}

#[test]
fn a_record_that_is_wrong_or_over_is_named() {
    let repo = Repo::new();
    let path = repo.record();
    let good = repo.read(&path);
    for (scope, want) in [
        ("org/b@fix/login", "another repository"),
        ("org/app", "scope takes OWNER/NAME@BRANCH"),
        ("org/app@", "must look like OWNER"),
    ] {
        repo.write(&path, &good.replace("org/app@fix/login", scope));
        let out = repo.run(&["check"]);
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(!out.status.success() && text.contains(want), "{text}");
    }
    repo.write(&path, &good);
    repo.commit("repo");
    repo.git("repo", &["push", "--quiet", "origin", "fix/login"]);
    repo.git("repo", &["switch", "--quiet", "main"]);
    assert!(!repo.good("repo", &["check"]).contains("its branch"));
    repo.git(
        "repo",
        &["merge", "--quiet", "--no-ff", "--no-edit", "fix/login"],
    );
    repo.git("repo", &["push", "--quiet", "origin", "main:refs/heads/x"]);
    repo.git("repo", &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let text = repo.good("repo", &["check"]);
    assert!(text.contains("its branch fix/login is merged"), "{text}");
    // A new branch at the main branch is not a merged one.
    repo.write(&path, &good.replace("fix/login", "new"));
    repo.git("repo", &["branch", "new"]);
    assert!(!repo.good("repo", &["check"]).contains("its branch"));
    repo.write(&path, &good.replace("fix/login", "never"));
    assert!(
        !repo.good("repo", &["check"]).contains("its branch"),
        "made today"
    );
    let id = good.lines().find(|l| l.starts_with("id: ")).unwrap();
    let old = good.replace("fix/login", "never");
    repo.write(
        &path,
        &old.replace(id, "id: 01a29fac-8b7e-7004-bb67-595a1caaa77d"),
    );
    let text = repo.good("repo", &["check"]);
    assert!(text.contains("its branch never is not here"), "{text}");
}

#[test]
fn only_a_task_on_a_branch_can_hold_it() {
    let repo = Repo::new();
    let out = repo.run(&[
        "new", "00-00-00", "010", "What?", "--branch", "--by", "agent",
    ]);
    assert!(!out.status.success());
    repo.git("repo", &["switch", "--quiet", "--detach"]);
    let out = repo.run(&[
        "new", "00-00-00", "task", "Why?", "--branch", "--by", "agent",
    ]);
    let text = String::from_utf8(out.stderr).unwrap();
    assert!(text.contains("no branch is checked out"), "{text}");
}

#[test]
fn a_branch_taken_over_in_the_middle_brings_its_record_once() {
    let repo = Repo::new();
    repo.record();
    repo.write("a.rs", "fn a() {}\n");
    repo.write("b.rs", "fn b() {}\n");
    repo.write("c.rs", "fn c() {}\n");
    repo.git("repo", &["switch", "--quiet", "main"]);
    assert!(!repo.task("a").contains("People wait"));
    let read = |file: &str| {
        let path = repo.0.path().join("repo").join(file);
        let input = json!({ "tool_name": "Read", "tool_input": { "file_path": path } });
        repo.hook("a", "PreToolUse", input)
    };
    read("a.rs");
    repo.git("repo", &["switch", "--quiet", "fix/login"]);
    // Nothing else is new about a file that the agent knows.
    assert!(read("a.rs").contains("People wait"));
    assert!(!read("a.rs").contains("People wait"));
    assert!(!read("b.rs").contains("People wait"));
    // A branch without a record is no reason to ask in the middle of the work.
    repo.git("repo", &["switch", "--quiet", "-c", "other"]);
    repo.commit("repo");
    assert!(!read("c.rs").contains(ASKS));
}

#[test]
fn a_branch_has_one_record_and_the_main_branch_none() {
    let repo = Repo::new();
    let path = repo.record();
    let new = [
        "new", "00-00-00", "task", "Why?", "--branch", "--by", "agent",
    ];
    let error = || String::from_utf8(repo.run(&new).stderr).unwrap();
    let text = error();
    assert!(text.contains(&format!("{path} is the record")), "{text}");
    let code = path.rsplit('/').next().unwrap()[..19].to_owned();
    let done = format!("undercar task done {code} --proof");
    assert!(repo.task("a").contains(&done));
    repo.good("repo", &["task", "done", &code, "--proof", "It is quick"]);
    assert!(!repo.task("b").contains("People wait"));
    repo.commit("repo");
    assert!(!repo.task("c").contains(ASKS), "it was put away");
    repo.good("repo", &new);
    repo.git("repo", &["switch", "--quiet", "main"]);
    let text = error();
    assert!(text.contains("is the main branch"), "{text}");
}

#[test]
fn nothing_is_said_where_git_cannot_tell() {
    let repo = Repo::new();
    let path = repo.record();
    // An old record, so that a missing branch would be named.
    let good = repo.read(&path);
    let id = good.lines().find(|l| l.starts_with("id: ")).unwrap();
    let old = good.replace(id, "id: 01a29fac-8b7e-7004-bb67-595a1caaa77d");
    let quiet = || !repo.good("repo", &["check"]).contains("its branch");
    // A new branch from one that was merged as a whole.
    repo.git("repo", &["switch", "--quiet", "-c", "develop"]);
    repo.commit("repo");
    repo.git("repo", &["branch", "fix/new"]);
    repo.git("repo", &["switch", "--quiet", "main"]);
    repo.git(
        "repo",
        &["merge", "--quiet", "--no-ff", "--no-edit", "develop"],
    );
    repo.git("repo", &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.write(&path, &old.replace("fix/login", "fix/new"));
    assert!(quiet());
    repo.git("repo", &["branch", "-D", "develop"]);
    assert!(quiet(), "the branch below it is gone");
    // A clone of one branch does not know the others.
    repo.write(&path, &old.replace("fix/login", "never"));
    assert!(!quiet());
    repo.git("repo", &["update-ref", "refs/remotes/fork/never", "HEAD"]);
    assert!(quiet(), "another remote has it");
    repo.git("repo", &["update-ref", "-d", "refs/remotes/fork/never"]);
    let one = "+refs/heads/main:refs/remotes/origin/main";
    repo.git("repo", &["config", "remote.origin.fetch", one]);
    assert!(quiet());
}

#[test]
fn the_hook_stays_quiet_before_the_first_commit() {
    let repo = Repo(tempfile::tempdir().unwrap());
    repo.git(".", &["init", "--quiet", "repo"]);
    assert_eq!(repo.shortened("a"), "");
    assert_eq!(repo.task("a"), "");
}
