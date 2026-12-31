//! Guides and skills for kinds of task: how their layers join, when an agent gets one, and what
//! `check` says.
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
        start.contains("- research: when you look")
            && !start.contains("- git:")
            && !start.contains("- code:"),
        "{start}"
    );
    // The guide for code comes with the first code file, and only its first part.
    repo.write("repo/a.rs", "fn a() {}\n");
    repo.write("repo/b.rs", "fn b() {}\n");
    let text = repo.open("a.rs");
    assert!(
        text.contains("**First list**") && !text.contains("## While you work"),
        "{text}"
    );
    assert_eq!(repo.open("b.rs"), "");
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
fn the_start_guide_comes_once_with_the_first_task_and_a_repository_adds_to_it() {
    let own = "Read CODES.md.\n\n## More\n\nA long text.\n";
    let task = json!({ "prompt": "Do it" });
    let open = json!({ "tool_name": "Read", "tool_input": { "file_path": "src/pump.rs" } });
    for (event, input) in [("UserPromptSubmit", task), ("PreToolUse", open)] {
        let repo = Repo::new();
        repo.here("start", own);
        let text = repo.hook(event, input);
        order(&text, &["You don't have to search first", "Read CODES.md"]);
        assert!(!text.contains("A long text"), "{text}");
        assert!(!text.contains("- start:"), "{text}");
        let again = repo.hook(
            "UserPromptSubmit",
            json!({ "prompt": "Look at src/pump.rs" }),
        );
        assert!(!again.contains("Read CODES.md"), "{again}");
        let short = repo.hook("SessionStart", json!({ "source": "compact" }));
        assert!(
            short.contains("undercar guide start prints it again"),
            "{short}"
        );
        assert!(repo.good(&["guide", "start"]).contains("A long text"));
        assert!(repo.good(&["guide"]).contains("comes with the first task"));
    }
    // Files can bring it up too, and still it comes once. Several long ones are cut to their names.
    let repo = Repo::new();
    repo.here("start", "---\nfiles: [code]\n---\n");
    let long = "- One more line.\n".repeat(200);
    for name in ["ports", "tanks"] {
        repo.here(
            name,
            &format!("---\nwhen: you begin\nat: task\n---\n{long}"),
        );
    }
    let text = repo.open("src/pump.rs");
    assert_eq!(text.matches("search first").count(), 1, "{text}");
    assert!(text.contains("fits too: undercar guide tanks"), "{text}");
    assert!(text.len() < 9_000, "{}", text.len());
    let repo = Repo::new();
    repo.here("start", "---\nstatus: archived\n---\n");
    repo.here("ports", "---\nwhen: you use a port\nat: finish\n---\nx\n");
    let text = repo.hook("UserPromptSubmit", json!({ "prompt": "Do it" }));
    assert!(!text.contains("search first"), "{text}");
    let said = String::from_utf8(repo.run(&["check"]).stdout).unwrap();
    assert!(said.contains("at must be task"), "{said}");
}

#[test]
fn the_writing_guide_comes_with_the_first_task_and_can_be_changed_or_switched_off() {
    let ask = |repo: &Repo| repo.hook("UserPromptSubmit", json!({ "prompt": "Do it" }));
    let repo = Repo::new();
    let text = ask(&repo);
    order(
        &text,
        &["You don't have to search first", "The main point first"],
    );
    assert!(!text.contains("fits too"), "{text}");
    assert!(!text.contains("Write statements"), "{text}");
    // Where not all fit, one that the repository wrote goes before it.
    let long = "- One more line.\n".repeat(180);
    repo.here(
        "zeal",
        &format!("---\nwhen: you begin\nat: task\n---\n{long}"),
    );
    // Lines of a person don't change that.
    for session in ["t", "u"] {
        let text = repo.hook(
            "UserPromptSubmit",
            json!({ "prompt": "Do it", "session_id": session }),
        );
        assert!(text.contains(long.trim_end()), "{text}");
        assert!(text.contains("fits too: undercar guide writing"), "{text}");
        repo.mine("writing", "Say it in French.\n");
    }
    let own = "---\nreplaces: true\n---\nTell it as a story.\n";
    for mine in [false, true] {
        let write = |repo: &Repo, text: &str| match mine {
            true => repo.mine("writing", text),
            false => repo.here("writing", text),
        };
        let repo = Repo::new();
        write(&repo, own);
        let text = ask(&repo);
        assert!(text.contains("Tell it as a story"), "{text}");
        assert!(!text.contains("The main point first"), "{text}");
        let repo = Repo::new();
        write(&repo, "---\nstatus: archived\n---\n");
        let text = ask(&repo);
        assert!(text.contains("search first"), "{text}");
        assert!(!text.contains("guide writing"), "{text}");
    }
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
    repo.command("true");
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
        "guides/tests.md: no general text has this name",
        "guides/docs.md: replaces is set",
        "guides/code.md: the header is not valid",
    ] {
        assert!(text.contains(want), "{want}: {text}");
    }
}

fn skill(description: &str, more: &str, body: &str) -> String {
    format!("---\ndescription: {description}\nmetadata:\n{more}---\n\n# Title\n\n{body}\n")
}

#[test]
fn a_kind_of_task_lists_its_skills_best_first() {
    let repo = Repo::new();
    let here = |name: &str, text: &str| {
        repo.write(&format!("repo/undercar/skills/{name}/SKILL.md"), text);
    };
    let text = repo.good(&["skill", "bug"]);
    assert!(
        text.contains("a test fails without the fix") && text.contains("- diagnose-bug: "),
        "{text}"
    );
    // Without a kind, the general skills are only counted.
    let text = repo.good(&["skill"]);
    assert!(
        text.contains("- bug: ")
            && !text.contains("diagnose-bug")
            && !text.contains("Skills from here"),
        "{text}"
    );
    assert!(
        text.contains("general skills not named here: undercar skill --all"),
        "{text}"
    );
    assert!(repo.good(&["skill", "--all"]).contains("- diagnose-bug: "));
    here(
        "ask-support",
        &skill("Ask support.", "  tasks: docs, bug\n", "Call them."),
    );
    here(
        "read-dump",
        &skill("Read a dump.", "  tasks: bug\n", "Open it."),
    );
    here(
        "old",
        &skill("Old.", "  tasks: bug\n  status: archived\n", "x"),
    );
    here(
        "go",
        &skill("For Go.", "  tasks: bug\n  files: \"*.go\"\n", "x"),
    );
    repo.write("repo/undercar/skills/bug.md", "Name the customer.\n");
    repo.write("person/undercar/skills/bug.md", "Tell me in German.\n");
    let text = repo.good(&["skill", "bug"]);
    let at = |word: &str| text.find(word).unwrap_or_else(|| panic!("{word}: {text}"));
    assert!(at("without the fix") < at("Name the customer"));
    assert!(at("Name the customer") < at("in German"));
    // First what the repository wrote for this kind, and last what is mainly for another.
    assert!(at("- read-dump") < at("- diagnose-bug") && at("- diagnose-bug") < at("- ask-support"));
    assert!(!text.contains("- old") && !text.contains("- go"), "{text}");
    // The repository can choose. The others stay one step away.
    let config = "name = \"org/app\"\nproduct = \"AP\"\nnotes = \"undercar\"\n[skills]\nbug = [\"ask-support\"]\n";
    repo.write("repo/.undercar.toml", config);
    let text = repo.good(&["skill", "bug"]);
    assert!(
        text.contains("- ask-support") && !text.contains("- read-dump"),
        "{text}"
    );
    assert!(text.contains("more: undercar skill bug --all"), "{text}");
    assert!(
        repo.good(&["skill", "bug", "--all"])
            .contains("- read-dump")
    );
}

#[test]
fn a_skill_comes_with_what_is_true_now_and_a_repository_adds_to_it() {
    let repo = Repo::new();
    repo.write(
        "repo/undercar/skills/diagnose-bug/SKILL.md",
        "---\nmetadata:\n  next: try-pump\n---\nThe pump has a log.\n",
    );
    repo.write(
        "repo/undercar/skills/diagnose-bug/scripts/log.sh",
        "#!/bin/sh\n",
    );
    repo.write(
        "repo/undercar/skills/try-pump/SKILL.md",
        &skill("Try it.", "  tasks: test\n", "Turn it on."),
    );
    let text = repo.good(&["skill", "diagnose-bug", "src/pump.rs"]);
    for part in [
        "Make it fail on command",
        "From this repository (undercar/skills/diagnose-bug/SKILL.md). Where it differs",
        "The pump has a log.",
        "Its other files are in undercar/skills/diagnose-bug/",
        "What is true right now about src/pump.rs",
        "src/pump.rs changed once",
        "Often next: undercar skill try-pump",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    // One that asks for nothing gets nothing.
    // A general skill of which only the header is changed is one from here too.
    let few = |text: &str| {
        let line = text
            .lines()
            .find(|l| l.contains("general skills not named"));
        let n = line.and_then(|l| l.split(' ').next()?.parse::<usize>().ok());
        n.unwrap_or_else(|| panic!("{text}"))
    };
    let before = few(&repo.good(&["skill"]));
    repo.write(
        "repo/undercar/skills/test-first/SKILL.md",
        "---\nmetadata:\n  status: archived\n---\n",
    );
    let all = repo.good(&["skill"]);
    order(
        &all,
        &[
            "- diagnose-bug: ",
            "- test-first (switched off): ",
            "- try-pump: ",
        ],
    );
    assert_eq!(few(&all), before - 1, "{all}");
    let every = repo.good(&["skill", "--all"]);
    let lines = |text: &str| text.lines().filter(|l| l.starts_with("- ")).count();
    assert_eq!(lines(&every), lines(&all) + few(&all), "{every}");
    let text = repo.good(&["skill", "try-pump", "src/pump.rs"]);
    assert!(
        text.contains("Turn it on.") && !text.contains("right now"),
        "{text}"
    );
    assert!(!repo.run(&["skill", "nothing"]).status.success());
    assert!(
        !repo
            .run(&["skill", "diagnose-bug", "src/none.rs"])
            .status
            .success()
    );
    // An agent hears of the kinds once, at its first task.
    let text = repo.hook("UserPromptSubmit", json!({ "prompt": "fix it" }));
    assert!(
        text.contains("undercar skill KIND, such as bug, continue")
            && text.contains(": undercar skill\n"),
        "{text}"
    );
}

#[test]
fn check_names_what_is_wrong_with_a_skill() {
    let repo = Repo::new();
    let here = |name: &str, text: &str| {
        repo.write(&format!("repo/undercar/skills/{name}/SKILL.md"), text);
    };
    here(
        "good",
        &skill("Good.", "  tasks: bug\n  next: diagnose-bug\n", "x"),
    );
    repo.good(&["check"]);
    here("test", &skill("A kind.", "  tasks: test\n", "x"));
    here("Big", &skill("A name.", "  tasks: test\n", "x"));
    here(
        "lost",
        &skill("No task.", "  context: rules, weather\n", "x"),
    );
    here("none", "Only text.\n");
    here("other", "---\nname: another\ndescription: x\n---\nx\n");
    here(
        "words",
        &skill(
            "x",
            "  tasks: cooking\n  next: nowhere\n  replaces: true\n  status: new\n",
            "x",
        ),
    );
    let out = repo.run(&["check"]);
    assert!(!out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    for part in [
        "test/SKILL.md: a kind of task has this name",
        "Big/SKILL.md: a skill has a name of small letters",
        "lost/SKILL.md: metadata needs tasks",
        "lost/SKILL.md: context has weather",
        "none/SKILL.md: no general skill has this name",
        "other/SKILL.md: its name must be that of its folder",
        "words/SKILL.md: tasks has cooking",
        "words/SKILL.md: next has nowhere",
        "words/SKILL.md: replaces is set",
        "words/SKILL.md: status must be",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
}

#[test]
fn a_skill_shows_the_rules_of_every_file_and_says_what_it_left_out() {
    let repo = Repo::new();
    let rule = "---\nid: 01985b1c-0000-7000-8000-000000000001\ncode: AP-00-04-00-220-001\ntitle: \"What must the pump never do?\"\nstatus: current\nfiles: [\"src/pump.rs\"]\n---\n\n# What must the pump never do?\n\nIt must never run dry.\n";
    let at = "repo/undercar/00-common/AP-00-04-00-220-001-limits.md";
    repo.write(at, rule);
    for name in ["a", "b", "c"] {
        repo.write(&format!("repo/src/{name}.rs"), "fn x() {}\n");
    }
    let root = fs::canonicalize(repo.0.path().join("repo")).unwrap();
    let pump = root.join("src/pump.rs");
    let all = ["src/a.rs", "./src/b.rs", "src/c.rs", pump.to_str().unwrap()];
    let text = repo.good(&[&["skill", "diagnose-bug"], &all[..]].concat());
    assert!(text.contains("never run dry"), "{text}");
    assert!(
        text.contains("Not looked up, except for their rules: 1 more file"),
        "{text}"
    );
}

#[test]
fn an_agent_gets_the_first_part_of_a_guide_once_with_the_first_code_file() {
    let repo = Repo::new();
    repo.here(
        "pumps",
        "---\nwhen: you change a pump\nfiles: [code]\n---\n# Pumps\n\nStop it first.\n\n## Details\n\nA long text.\n",
    );
    repo.write("repo/notes.txt", "x\n");
    repo.good(&["check"]);
    assert!(!repo.open("notes.txt").contains("Stop it first"));
    let text = repo.open("src/pump.rs");
    assert!(
        text.contains("Stop it first.") && !text.contains("A long text"),
        "{text}"
    );
    assert!(text.contains("More: undercar guide pumps"), "{text}");
    repo.write("repo/src/tank.rs", "fn fill() {}\n");
    assert!(!repo.open("src/tank.rs").contains("Stop it first"));
    assert!(repo.good(&["guide", "pumps"]).contains("A long text"));
}

#[test]
fn the_code_guide_comes_in_any_language_and_with_a_new_file() {
    let patch = "*** Begin Patch\n*** Add File: lib/new/main.go\n+package main\n*** End Patch";
    for (tool, input) in [
        ("Write", json!({ "file_path": "lib/new/main.go" })),
        ("apply_patch", json!({ "command": patch })),
        ("Read", json!({ "file_path": "run.sh" })),
    ] {
        let repo = Repo::new();
        repo.write("repo/run.sh", "echo\n");
        let input = json!({ "tool_name": tool, "tool_input": input });
        let text = repo.hook("PreToolUse", input.clone());
        assert!(text.contains("**First list**"), "{tool}: {text}");
        assert_eq!(repo.hook("PreToolUse", input), "", "{tool}");
    }
    let repo = Repo::new();
    for path in ["notes.txt", "../outside.go"] {
        let input = json!({ "tool_name": "Write", "tool_input": { "file_path": path } });
        let text = repo.hook("PreToolUse", input);
        assert!(!text.contains("**First list**"), "{path}: {text}");
    }
}

const SCOPED: &str = "---\ntitle: Ours\nstatus: proposed\nby: [owner, agent]\nscope: acme\nwhen: you begin any task\nat: task\n---\n- Show one sample first.\n";

#[test]
fn a_persons_guide_with_a_scope_comes_only_in_that_organization() {
    let repo = Repo::new();
    repo.mine("ours", SCOPED);
    // A repository can call itself anything, so its own name doesn't count.
    let list = repo.good(&["guide"]);
    assert!(
        list.contains("your own ours.md is not for this repository") && !list.contains("\nours:"),
        "{list}"
    );
    repo.git(&["remote", "add", "origin", "git@github.com:Acme/shop.git"]);
    let text = repo.good(&["guide", "ours"]);
    order(
        &text,
        &["(Suggested, not confirmed by a person.)", "- Show one"],
    );
    let said = repo.hook("UserPromptSubmit", json!({ "prompt": "Fix it" }));
    order(&said, &["(Suggested, not confirmed", "- Show one"]);
    repo.mine("ours", &SCOPED.replace("proposed", "current"));
    assert!(!repo.good(&["guide", "ours"]).contains("Suggested"));
    // One that is only named says it in the list.
    repo.mine("ours", &SCOPED.replace("\nat: task", ""));
    let list = repo.good(&["guide"]);
    assert!(
        list.contains("ours: when you begin any task (suggested, not confirmed)"),
        "{list}"
    );
    repo.mine("ours", &SCOPED.replace("scope: acme", "scope: acme/shop"));
    assert!(repo.good(&["guide", "ours"]).contains("- Show one"));
    for (scope, want) in [
        ("https://acme", "must look like OWNER"),
        ("acme/shop@fix", "only a task can be about a branch"),
    ] {
        repo.mine(
            "ours",
            &SCOPED.replace("scope: acme", &format!("scope: {scope}")),
        );
        let list = repo.good(&["guide"]);
        assert!(
            list.contains("left out: your own ours.md") && list.contains(want),
            "{list}"
        );
    }
    repo.git(&[
        "remote",
        "set-url",
        "origin",
        "https://github.com/other/shop",
    ]);
    repo.mine("ours", SCOPED);
    let list = repo.good(&["guide"]);
    assert!(
        list.contains("this one comes from github.com/other/shop") && !list.contains("\nours:"),
        "{list}"
    );
}

#[test]
fn a_shared_guide_is_for_this_repository_only() {
    let repo = Repo::new();
    repo.here(
        "goal",
        &SCOPED
            .replace("proposed", "current")
            .replace("scope: acme", "scope: org/app"),
    );
    repo.good(&["check"]);
    for (scope, want) in [
        ("org", "a whole organization"),
        ("org/b", "another repository"),
    ] {
        repo.here(
            "goal",
            &SCOPED
                .replace("proposed", "current")
                .replace("scope: acme", &format!("scope: {scope}")),
        );
        let out = repo.run(&["check"]);
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(!out.status.success() && text.contains(want), "{text}");
    }
}
