//! Guides for kinds of task: how their layers join, when an agent gets one, and what `check` says.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Output, Stdio},
};

struct Repo(tempfile::TempDir);

impl Repo {
    fn new() -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(&["init", "--quiet"]);
        repo.write(
            "repo/.undercar.toml",
            "name = \"org/app\"\nproduct = \"AP\"\nnotes = \"undercar\"\n",
        );
        repo.write("repo/src/pump.rs", "fn start() {}\n");
        repo.good(&["codes", "--write"]);
        repo.git(&["add", "."]);
        repo.git(&["commit", "--quiet", "-m", "x"]);
        repo
    }

    fn write(&self, at: &str, text: &str) {
        let path = self.0.path().join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A file in `guides/` of the repository.
    fn here(&self, name: &str, text: &str) {
        self.write(&format!("repo/undercar/guides/{name}.md"), text);
    }

    /// A file of the person.
    fn mine(&self, name: &str, text: &str) {
        self.write(&format!("person/undercar/guides/{name}.md"), text);
    }

    fn git(&self, args: &[&str]) {
        let folder = self.0.path().join("repo");
        fs::create_dir_all(&folder).unwrap();
        let mut git = Command::new("git");
        git.current_dir(folder);
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.com"]);
        git.args(["-c", "commit.gpgsign=false"]);
        assert!(git.args(args).status().unwrap().success(), "{args:?}");
    }

    fn undercar(&self, args: &[&str]) -> Command {
        let mut run = Command::new(env!("CARGO_BIN_EXE_undercar"));
        run.args(args)
            .current_dir(self.0.path().join("repo"))
            .env("UNDERCAR_HOME", self.0.path().join("data"))
            .env("XDG_CONFIG_HOME", self.0.path().join("person"));
        run
    }

    fn run(&self, args: &[&str]) -> Output {
        self.undercar(args).output().unwrap()
    }

    fn good(&self, args: &[&str]) -> String {
        let out = self.run(args);
        let text = String::from_utf8(out.stdout).unwrap();
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {text}{error}");
        text
    }

    fn hook(&self, event: &str, extra: Value) -> String {
        let mut input = json!({ "hook_event_name": event, "session_id": "s", "cwd": self.0.path().join("repo") });
        let extra = extra.as_object().unwrap().clone();
        input.as_object_mut().unwrap().extend(extra);
        let mut run = self.undercar(&["hook"]);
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

    fn command(&self, command: &str) -> String {
        let input = json!({ "tool_name": "Bash", "tool_input": { "command": command } });
        self.hook("PreToolUse", input)
    }

    fn open(&self, path: &str) -> String {
        let input = json!({ "tool_name": "Read", "tool_input": { "file_path": path } });
        self.hook("PreToolUse", input)
    }
}

fn order(text: &str, words: &[&str]) {
    let mut from = 0;
    for word in words {
        let at = text[from..].find(word);
        from += at.unwrap_or_else(|| panic!("{word:?} is missing or too early in {text}"));
    }
}

#[test]
fn a_repository_and_a_person_add_to_the_general_text() {
    let repo = Repo::new();
    let general = repo.good(&["guide", "git"]);
    assert!(general.contains("One commit, one purpose") && !general.contains("From "));
    repo.here("git", "- Start branch names with the issue number.\n");
    repo.mine("git", "# Git\n\n- Ask me before a pull request.\n");
    let all = repo.good(&["guide", "git"]);
    order(
        &all,
        &[
            "One commit, one purpose",
            "From this repository (undercar/guides/git.md). Where it differs from the text above, this counts:",
            "issue number",
            "From the person you work for (git.md). Where it differs from the repository, the repository counts",
            "- Ask me",
        ],
    );
    assert!(!all.contains("# Git"), "{all}");
    let list = repo.good(&["guide"]);
    assert!(
        list.contains("from: general text, undercar/guides/git.md, your own lines"),
        "{list}"
    );
    assert!(
        list.contains("code: when you write or change code"),
        "{list}"
    );
}

#[test]
fn a_repository_can_replace_switch_off_and_add_a_guide() {
    let repo = Repo::new();
    repo.here("git", "---\nreplaces: true\n---\n\nUse Mercurial.\n");
    repo.here("code", "---\nstatus: archived\n---\n");
    repo.here(
        "migrations",
        "---\nwhen: you change the database\nfiles: [\"migrations/**\"]\n---\n\n# Migrations\n\nNever drop a column.\n",
    );
    let git = repo.good(&["guide", "git"]);
    assert!(
        git.contains("Use Mercurial") && !git.contains("One commit"),
        "{git}"
    );
    assert!(repo.good(&["guide", "code"]).contains("switched off"));
    let start = repo.hook("UserPromptSubmit", json!({ "prompt": "Do it" }));
    assert!(
        start.contains("- research: when") && !start.contains("- code:"),
        "{start}"
    );
    // It waits for files that are not there yet, and that is no mistake.
    repo.good(&["check"]);
    repo.write("repo/migrations/1.sql", "select 1;\n");
    let text = repo.open("migrations/1.sql");
    assert!(text.contains("Never drop a column"), "{text}");
    assert!(
        repo.good(&["links", "migrations/1.sql"])
            .contains("undercar/guides/migrations.md")
    );
}

#[test]
fn a_guide_comes_once_with_its_first_command() {
    let repo = Repo::new();
    let start = repo.hook("UserPromptSubmit", json!({ "prompt": "Do it" }));
    assert!(
        start.contains("- code: when you write") && !start.contains("- git:"),
        "{start}"
    );
    assert_eq!(repo.command("git status"), "");
    let text = repo.command("cd . && git add -A && git commit -m x");
    assert!(text.contains("One commit, one purpose"), "{text}");
    assert_eq!(repo.command("git commit -m y"), "");
    let again = repo.hook("SessionStart", json!({ "source": "compact" }));
    assert!(
        again.contains("undercar guide git prints it again"),
        "{again}"
    );
    // A helper has not seen it.
    let input =
        json!({ "agent_id": "a", "tool_name": "Bash", "tool_input": { "command": "git add ." } });
    assert!(repo.hook("PreToolUse", input).contains("One commit"));
}

#[test]
fn a_person_can_switch_a_guide_off_for_themselves_only() {
    let repo = Repo::new();
    repo.mine("git", "---\nstatus: archived\n---\n");
    assert!(!repo.command("git add .").contains("One commit"));
    // A mistake in a person's own file is no mistake of the repository.
    repo.mine("mine", "Some words.\n");
    repo.good(&["check"]);
    assert!(repo.good(&["guide"]).contains("left out: your own mine.md"));
}

#[test]
fn the_switch_for_files_and_commands_holds_for_guides_too() {
    let repo = Repo::new();
    repo.write(
        "repo/.undercar.toml",
        "name = \"org/app\"\nproduct = \"AP\"\nnotes = \"undercar\"\n[hooks]\nfile_open = false\n",
    );
    assert_eq!(repo.command("git add ."), "");
}

#[test]
fn a_guide_that_was_asked_for_does_not_come_again() {
    let repo = Repo::new();
    let mut asks = repo.undercar(&["guide", "git"]);
    assert!(
        asks.env("CLAUDE_CODE_SESSION_ID", "s")
            .status()
            .unwrap()
            .success()
    );
    assert!(!repo.command("git add .").contains("One commit"));
}

#[test]
fn a_person_can_replace_the_general_text_but_not_that_of_the_repository() {
    let repo = Repo::new();
    repo.mine(
        "git",
        "---\nreplaces: true\ncommands: [git push]\n---\n\nAlways rebase.\n",
    );
    let text = repo.good(&["guide", "git"]);
    assert!(
        text.contains("Always rebase") && !text.contains("One commit"),
        "{text}"
    );
    assert!(!text.contains("differs"), "{text}");
    repo.here("git", "Never rebase.\n");
    let text = repo.command("git push");
    order(
        &text,
        &["Never rebase", "the repository counts", "Always rebase"],
    );
}

#[test]
fn a_draft_in_the_repository_does_not_switch_off_the_general_text() {
    let repo = Repo::new();
    repo.here("git", "---\nstatus: proposed\n---\n\nMore\n");
    assert!(repo.command("git add .").contains("One commit"));
    let said = String::from_utf8(repo.run(&["check"]).stdout).unwrap();
    assert!(
        said.contains("status must be current or archived"),
        "{said}"
    );
}

#[test]
fn a_long_guide_says_where_the_rest_is() {
    let repo = Repo::new();
    repo.here("git", &"- One more line.\n".repeat(400));
    let text = repo.command("git add .");
    assert!(text.contains("[The rest: undercar guide git]"), "{text}");
    assert!(text.len() < 5_000);
    assert!(!repo.good(&["guide", "git"]).contains("[The rest"));
}

#[test]
fn check_names_each_mistake_in_a_guide() {
    let repo = Repo::new();
    repo.here("git", "---\ncommand: [git push]\n---\n\nText\n");
    repo.here("tests", "Text\n");
    repo.here(
        "docs",
        "---\nwhen: you write\nreplaces: true\n---\n\nText\n",
    );
    repo.here("code", "---\nfiles: src/a.rs\n---\n\nText\n");
    let out = repo.run(&["check"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!out.status.success());
    for want in [
        "guides/git.md: a guide has no field \"command\"",
        "guides/tests.md: no general guide has this name",
        "guides/docs.md: replaces is set",
        "guides/code.md: the header is not valid",
    ] {
        assert!(text.contains(want), "{want}: {text}");
    }
}
