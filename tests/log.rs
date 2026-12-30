//! What is written down about agents, what stays out of it, and what leaves the machine.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const NOTE: &str = "undercar/WA-01-01-01-220-001-slow.md";

fn git(folder: &Path, args: &[&str]) -> String {
    let user = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let mut git = Command::new("git");
    let git = git.current_dir(folder).args(user);
    let out = git.args(["-c", "commit.gpgsign=false"]).args(args).output();
    let out = out.unwrap();
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?} {error}");
    String::from_utf8(out.stdout).unwrap()
}

/// One checkout with a home folder of its own, as on one machine.
struct Machine {
    folder: PathBuf,
    home: PathBuf,
}

impl Machine {
    fn clone(all: &Path, name: &str) -> Self {
        let folder = all.join(name);
        let origin = all.join("origin.git");
        git(all, &["clone", "--quiet", origin.to_str().unwrap(), name]);
        let home = all.join(format!("{name}-home"));
        Self { folder, home }
    }

    fn run(&self, args: &[&str], session: Option<&str>, input: &str) -> (bool, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_undercar"));
        child.args(args).current_dir(&self.folder);
        child.env("UNDERCAR_HOME", &self.home);
        child.env_remove("CLAUDE_CODE_SESSION_ID");
        if let Some(id) = session {
            child.env("CLAUDE_CODE_SESSION_ID", id);
        }
        let pipes = child.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = pipes.stderr(Stdio::piped()).spawn().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        drop(stdin);
        let out = child.wait_with_output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (out.status.success(), String::from_utf8(text).unwrap())
    }

    fn good(&self, args: &[&str]) -> String {
        let (good, text) = self.run(args, None, "");
        assert!(good, "{args:?} {text}");
        text
    }

    fn tool(&self, session: &str, name: &str, input: Value) {
        let input = json!({
            "hook_event_name": "PreToolUse", "session_id": session, "cwd": self.folder,
            "tool_name": name, "tool_input": input, "transcript_path": "/x/.claude/projects/y.jsonl",
        });
        let (good, text) = self.run(&["hook"], None, &input.to_string());
        assert!(good, "{text}");
    }

    /// Keeps the yes of a person to sending logs to this address.
    fn agree(&self, there: &Path) {
        let place = format!("origin ({})", there.display());
        git(&self.folder, &["config", "undercar.share", &place]);
    }

    fn csv(&self) -> String {
        self.good(&["log", "--csv"])
    }
}

/// An origin with two files and a rule about one of them, and a setting for the log.
fn origin(share: &str) -> tempfile::TempDir {
    let all = tempfile::tempdir().unwrap();
    git(
        all.path(),
        &["init", "--quiet", "--bare", "-b", "main", "origin.git"],
    );
    let first = Machine::clone(all.path(), "first");
    let write = |path: &str, text: &str| {
        let path = first.folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write("src/pump.rs", "fn start() {}\n");
    write("src/valve.rs", "fn open() {}\n");
    write(
        NOTE,
        "---\nid: 019b4794-4c05-7000-8000-000000000001\ncode: WA-01-01-01-220-001\ntitle: Why slowly?\nby: agent\nstatus: current\nfiles: [src/pump.rs]\n---\n\n# Why slowly?\n\nIt protects [the pump](../src/pump.rs).\n",
    );
    write(
        ".undercar.toml",
        &format!(
            "name = \"org/water\"\nproduct = \"WA\"\nnotes = \"undercar\"\n\n[systems]\n01 = \"pumps\"\n\n[components]\n01-01-01 = {{ name = \"Pump\", holds = \"the pump\" }}\n{share}"
        ),
    );
    git(&first.folder, &["checkout", "--quiet", "-B", "main"]);
    git(&first.folder, &["add", "."]);
    git(&first.folder, &["commit", "--quiet", "-m", "x"]);
    git(&first.folder, &["push", "--quiet", "origin", "main"]);
    all
}

#[test]
fn the_log_names_files_notes_and_programs_and_nothing_else() {
    let all = origin("");
    let here = Machine::clone(all.path(), "here");
    here.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    here.tool(
        "s1",
        "Bash",
        json!({ "command": "KEY=hunter2 git log --grep 'my secret' | cat && nosuchprogram src/valve.rs <<E\nhunter3\nE" }),
    );
    here.tool(
        "s1",
        "Edit",
        json!({ "file_path": "src/valve.rs", "old_string": "hunter4" }),
    );
    let csv = here.csv();
    let lines: Vec<_> = csv.lines().collect();
    assert_eq!(
        lines[0],
        "time,session,repository,commit,agent,event,tool,target,result,ms,detail"
    );
    let has = |part: &str| csv.contains(part);
    assert!(has(",start,claude,"), "{csv}");
    assert!(has(",open,Read,src/pump.rs,"), "{csv}");
    assert!(
        has(&format!(",shown,Read,{NOTE},current,,src/pump.rs")),
        "{csv}"
    );
    assert!(has(",run,Bash,git cat,"), "{csv}");
    assert!(has(",change,Edit,src/valve.rs,"), "{csv}");
    for secret in [
        "hunter",
        "secret",
        "KEY",
        "nosuchprogram",
        "protects",
        "fn ",
    ] {
        assert!(!has(secret), "{secret} in {csv}");
    }
    // A person who opens it in another repository's checkout sees that one's sessions only.
    assert_eq!(here.good(&["log", "--csv", "--all"]), csv);
}

#[test]
fn a_file_that_a_shell_command_changed_is_noticed_at_the_next_call() {
    let all = origin("");
    let here = Machine::clone(all.path(), "here");
    here.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    here.tool("s1", "Bash", json!({ "command": "true" }));
    assert!(!here.csv().contains("change"));
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(here.folder.join("src/pump.rs"), "fn stop() {}\n").unwrap();
    here.tool("s1", "Bash", json!({ "command": "true" }));
    here.tool("s1", "Bash", json!({ "command": "true" }));
    let csv = here.csv();
    assert_eq!(csv.matches(",change,,src/pump.rs,,").count(), 1, "{csv}");
    let report = here.good(&["log"]);
    let line = format!("- {NOTE}: shown in 1 session, file changed in 1\n");
    assert!(report.contains(&line), "{report}");
}

/// What the log says about a file that is newer than before, call by call.
fn news(csv: &str, path: &str) -> Vec<String> {
    let lines = csv.lines().filter(|l| l.contains(&format!(",{path},")));
    let words = lines.filter_map(|l| l.split(',').nth(5));
    let news = words.filter(|w| ["change", "renewed"].contains(w));
    news.map(str::to_owned).collect()
}

#[test]
fn only_what_the_agent_wrote_itself_counts_as_its_change() {
    let all = origin("");
    let (here, other) = (
        Machine::clone(all.path(), "here"),
        Machine::clone(all.path(), "other"),
    );
    let edit = |at: &Machine, path: &str, text: &str| {
        // Git's times have whole seconds, and a commit just before must not count as later.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(at.folder.join(path), text).unwrap();
    };
    let commit = |at: &Machine| {
        git(&at.folder, &["add", "."]);
        git(&at.folder, &["commit", "--quiet", "-m", "x"]);
    };
    let publish = |text: &str| {
        git(&other.folder, &["pull", "--quiet", "--no-rebase"]);
        for path in ["src/pump.rs", "src/valve.rs", "src/seal.rs"] {
            edit(&other, path, text);
        }
        commit(&other);
        git(&other.folder, &["push", "--quiet", "origin", "main"]);
    };
    let open = |path: &str| here.tool("s", "Read", json!({ "file_path": path }));
    // The next call sees what the one before did.
    let seen = |path: &str| {
        here.tool("s", "Bash", json!({ "command": "true" }));
        news(&here.csv(), path)
    };
    let rows = |top: &str, end: &str| format!("{top}\n\n\n\n\n\n\n{end}\n");
    publish(&rows("1", "1"));
    git(&here.folder, &["pull", "--quiet"]);
    fs::write(here.folder.join(".gitignore"), "out\n").unwrap();
    fs::write(here.folder.join("out"), "1").unwrap();
    commit(&here);
    for path in ["src/pump.rs", "src/valve.rs", "src/seal.rs", "out"] {
        open(path);
    }
    // What a build makes.
    edit(&here, "out", "2");
    assert_eq!(seen("out"), ["renewed"]);
    assert_eq!(seen("out"), ["renewed"], "once");

    // One file is edited, one is edited and committed in the same call, and the merge brings all.
    edit(&here, "src/pump.rs", &rows("1", "mine"));
    assert_eq!(seen("src/pump.rs"), ["change"]);
    edit(&here, "src/valve.rs", &rows("1", "mine"));
    commit(&here);
    assert_eq!(seen("src/valve.rs"), ["change"]);
    publish(&rows("2", "1"));
    git(
        &here.folder,
        &["pull", "--quiet", "--no-rebase", "--no-edit"],
    );
    assert_eq!(seen("src/seal.rs"), ["renewed"]);
    assert_eq!(seen("src/pump.rs"), ["change", "renewed"], "joined by Git");
    assert_eq!(seen("src/valve.rs"), ["change", "renewed"]);

    // In a merge with a conflict, only what the agent resolved is its own.
    edit(&here, "src/pump.rs", &rows("here", "mine"));
    edit(&here, "src/seal.rs", &rows("2", "mine"));
    commit(&here);
    assert_eq!(seen("src/seal.rs"), ["renewed", "change"]);
    publish(&rows("3", "1"));
    git(&here.folder, &["fetch", "--quiet"]);
    let merge = || {
        let mut merge = Command::new("git");
        let args = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let merge = merge.current_dir(&here.folder).args(args);
        let done = merge.args(["merge", "--quiet", "origin/main"]).status();
        assert!(!done.unwrap().success(), "a conflict");
    };
    merge();
    let mut pump = vec!["change", "renewed", "change", "renewed"];
    let mut seal = vec!["renewed", "change", "renewed"];
    assert_eq!(seen("src/pump.rs"), pump, "marks of a conflict");
    assert_eq!(seen("src/seal.rs"), seal, "joined by Git");
    edit(&here, "src/pump.rs", &rows("both", "mine"));
    pump.push("change");
    assert_eq!(seen("src/pump.rs"), pump, "resolved");
    commit(&here);
    assert_eq!(seen("src/pump.rs"), pump);

    // The same in one call.
    publish(&rows("4", "1"));
    git(&here.folder, &["fetch", "--quiet"]);
    merge();
    edit(&here, "src/pump.rs", &rows("again", "mine"));
    commit(&here);
    pump.push("change");
    seal.push("renewed");
    assert_eq!(seen("src/pump.rs"), pump);
    assert_eq!(seen("src/seal.rs"), seal);

    // Another branch, and back.
    git(&here.folder, &["checkout", "--quiet", "HEAD~1"]);
    seal.push("renewed");
    assert_eq!(seen("src/seal.rs"), seal);
    let report = here.good(&["log"]);
    assert!(!report.contains("out: "), "{report}");
}

#[test]
fn work_in_a_rebase_or_beside_a_merge_counts_and_what_was_only_brought_does_not() {
    let all = origin("");
    let (here, other) = (
        Machine::clone(all.path(), "here"),
        Machine::clone(all.path(), "other"),
    );
    let edit = |at: &Machine, path: &str, text: &str| {
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(at.folder.join(path), text).unwrap();
    };
    let commit = |at: &Machine| {
        git(&at.folder, &["add", "."]);
        git(&at.folder, &["commit", "--quiet", "-m", "x"]);
    };
    let publish = |text: &str| {
        for path in ["src/pump.rs", "src/valve.rs"] {
            edit(&other, path, text);
        }
        commit(&other);
        git(&other.folder, &["push", "--quiet", "origin", "main"]);
        git(&here.folder, &["fetch", "--quiet"]);
    };
    // Each start is a session of its own.
    let open = |session: &str| {
        for path in ["src/pump.rs", "src/valve.rs", "new"] {
            here.tool(session, "Read", json!({ "file_path": path }));
        }
    };
    let seen = |session: &str, path: &str| {
        here.tool(session, "Bash", json!({ "command": "true" }));
        let csv = here.csv();
        let own = format!(",{session},");
        let own: Vec<_> = csv.lines().filter(|l| l.contains(&own)).collect();
        news(&own.join("\n"), path)
    };
    let stops = |args: &[&str]| {
        let mut git = Command::new("git");
        let user = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let git = git.current_dir(&here.folder).args(user).args(args);
        assert!(!git.output().unwrap().status.success(), "a conflict");
    };
    fs::write(here.folder.join("new"), "1").unwrap();
    git(&here.folder, &["update-index", "--refresh"]);

    // The state of the main branch, open, as after a squash.
    publish("fn one() {}\n");
    open("squash");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    git(
        &here.folder,
        &["merge", "--quiet", "--squash", "origin/main"],
    );
    assert_eq!(seen("squash", "src/pump.rs"), ["renewed"]);
    git(&here.folder, &["reset", "--quiet", "--hard", "origin/main"]);

    // An agent resolves a conflict and goes on with the rebase, without a commit of its own.
    edit(&here, "src/pump.rs", "fn mine() {}\n");
    git(&here.folder, &["commit", "--quiet", "-am", "x"]);
    publish("fn two() {}\n");
    open("rebase");
    stops(&["rebase", "--quiet", "origin/main"]);
    assert_eq!(seen("rebase", "src/pump.rs"), ["renewed"], "marks");
    edit(&here, "src/pump.rs", "fn both() {}\n");
    git(&here.folder, &["add", "src"]);
    git(
        &here.folder,
        &["-c", "core.editor=true", "rebase", "--continue"],
    );
    assert_eq!(seen("rebase", "src/pump.rs"), ["renewed", "change"]);
    assert_eq!(seen("rebase", "src/valve.rs"), ["renewed"]);

    // A file that Git does not know is written beside a merge that waits.
    publish("fn three() {}\n");
    open("merge");
    stops(&["merge", "--quiet", "origin/main"]);
    edit(&here, "new", "2");
    assert_eq!(seen("merge", "new"), ["change"]);
    assert_eq!(seen("merge", "src/valve.rs"), ["renewed"]);
    git(&here.folder, &["merge", "--abort"]);

    // A repository inside this one says nothing about the other files, and Git nothing about it.
    git(&here.folder, &["init", "--quiet", "sub"]);
    edit(&here, "sub/x.rs", "1");
    here.tool("sub", "Read", json!({ "file_path": "sub/x.rs" }));
    open("sub");
    edit(&here, "sub/x.rs", "2");
    git(&here.folder, &["reset", "--quiet", "--hard", "origin/main"]);
    assert_eq!(seen("sub", "sub/x.rs"), ["change"]);
    assert_eq!(seen("sub", "src/valve.rs"), ["renewed"]);

    // What the agent commits is its own, also once main has it in another form.
    open("push");
    edit(&here, "src/pump.rs", "fn own() {}\n");
    git(&here.folder, &["commit", "--quiet", "-am", "x"]);
    edit(&other, "src/valve.rs", "fn far() {}\n");
    commit(&other);
    git(&other.folder, &["push", "--quiet", "origin", "main"]);
    git(&here.folder, &["pull", "--quiet", "--rebase"]);
    git(&here.folder, &["push", "--quiet", "origin", "HEAD:main"]);
    assert_eq!(seen("push", "src/pump.rs"), ["change"]);
    assert_eq!(seen("push", "src/valve.rs"), ["renewed"]);
    // The main branch as the agent fetched it, which can be newer than Undercar's copy.
    git(&other.folder, &["pull", "--quiet", "--rebase"]);
    publish("fn late() {}\n");
    git(
        &here.folder,
        &["checkout", "--quiet", "origin/main", "--", "src/valve.rs"],
    );
    assert_eq!(seen("push", "src/valve.rs"), ["renewed", "renewed"]);
    git(&here.folder, &["reset", "--quiet", "--hard", "origin/main"]);

    // Nothing is said while Git writes. Without its record, the agent gets the change.
    open("lock");
    edit(&here, "src/pump.rs", "fn four() {}\n");
    git(&here.folder, &["commit", "--quiet", "-am", "x"]);
    let lock = here.folder.join(".git/index.lock");
    fs::write(&lock, "").unwrap();
    assert!(seen("lock", "src/pump.rs").is_empty());
    // Also not when a helper opens it, or gets a note that was edited.
    let note = fs::read_to_string(here.folder.join(NOTE)).unwrap();
    edit(&here, NOTE, &format!("{note}\nMore.\n"));
    let helper = json!({
        "hook_event_name": "PreToolUse", "session_id": "lock", "cwd": here.folder,
        "agent_id": "a1", "tool_name": "Read", "tool_input": { "file_path": "src/pump.rs" },
    });
    let (_, text) = here.run(&["hook"], None, &helper.to_string());
    assert!(text.contains("WA-01-01-01-220-001"), "{text}");
    open("lock");
    fs::remove_file(lock).unwrap();
    git(&here.folder, &["reflog", "expire", "--expire=now", "--all"]);
    assert_eq!(seen("lock", "src/pump.rs"), ["change"]);
    assert_eq!(seen("lock", NOTE), ["change"]);
}

#[test]
fn what_git_brought_is_neither_a_repair_nor_a_saved_lesson() {
    let all = origin("");
    let (here, other) = (
        Machine::clone(all.path(), "here"),
        Machine::clone(all.path(), "other"),
    );
    let finding = NOTE.replace("220", "410");
    let note = fs::read_to_string(here.folder.join(NOTE)).unwrap();
    let note = note.replace("220", "410").replace("0001\n", "0002\n");
    let call = |agent: &str, tool: &str, input: Value| {
        let input = json!({
            "hook_event_name": "PreToolUse", "session_id": "s1", "cwd": here.folder,
            "agent_id": agent, "tool_name": tool, "tool_input": input,
        });
        here.run(&["hook"], None, &input.to_string()).1
    };
    let file = |path: &str| json!({ "file_path": path });
    let asked = || {
        let commit = json!({ "command": "git commit -m x" });
        call("", "Bash", commit).contains("Files changed after a helper looked at your work")
    };
    let write = |at: &Machine, path: &str, text: &str| {
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(at.folder.join(path), text).unwrap();
        git(&at.folder, &["add", "."]);
        git(&at.folder, &["commit", "--quiet", "-m", "x"]);
        git(&at.folder, &["push", "--quiet", "origin", "HEAD:main"]);
    };
    write(&here, &finding, &note);
    call("", "Read", file(&finding));
    call("", "Edit", file("src/pump.rs"));
    write(&here, "src/pump.rs", "fn own() {}\n");
    call("a", "Read", file("src/pump.rs"));

    git(&other.folder, &["pull", "--quiet"]);
    write(&other, "src/pump.rs", "fn far() {}\n");
    write(&other, &finding, &format!("{note}\nMore.\n"));
    git(&here.folder, &["pull", "--quiet"]);
    assert!(!asked(), "only Git changed the file");
    let csv = here.csv();
    assert_eq!(news(&csv, &finding), ["renewed"], "{csv}");
    call("", "Edit", file("src/pump.rs"));
    assert!(asked(), "the agent wrote no finding");
}

#[test]
fn only_calls_of_an_agent_are_logged_and_failures_keep_their_reason() {
    let all = origin("");
    let here = Machine::clone(all.path(), "here");
    here.good(&["links", "src/pump.rs"]);
    assert!(
        here.good(&["log"])
            .starts_with("No agent has used Undercar")
    );
    assert!(here.run(&["links", "src/pump.rs"], Some("s1"), "").0);
    assert!(!here.run(&["links", "nowhere"], Some("s1"), "").0);
    assert!(here.run(&["search", "hunter2"], Some("s1"), "").0);
    fs::write(here.folder.join("undercar/x.md"), "[x](nowhere.md)\n").unwrap();
    assert!(!here.run(&["check"], Some("s1"), "").0);
    let csv = here.csv();
    assert!(csv.contains(",call,links,src/pump.rs,ok,"), "{csv}");
    assert!(csv.contains(",call,check,,problems,"), "{csv}");
    assert!(csv.contains(",failed,links,,"), "{csv}");
    assert!(!csv.contains("hunter2"), "{csv}");
    let report = here.good(&["log"]);
    assert!(report.contains("- links, 1 time: no file"), "{report}");
    // Nobody knows which files this session opened, so nothing is said about notes.
    let blind = "The hook did not run in 1 of them";
    assert!(report.contains(blind), "{report}");
    assert!(!report.contains("never shown"), "{report}");
    here.tool("s2", "Read", json!({ "file_path": "src/valve.rs" }));
    let report = here.good(&["log"]);
    assert!(report.contains(blind), "{report}");
    let quiet = format!("- {NOTE}: none of its files was opened\n");
    assert!(report.contains(&quiet), "{report}");
    // Without a terminal it has to end, or an agent would wait forever.
    let live = here.good(&["watch"]);
    assert!(
        live.contains("asks      undercar links src/pump.rs ok"),
        "{live}"
    );
}

#[test]
fn logs_of_two_machines_meet_on_a_branch_and_nothing_else_moves() {
    let all = origin("\n[log]\nshare = \"origin\"\n");
    let (a, b) = (
        Machine::clone(all.path(), "a"),
        Machine::clone(all.path(), "b"),
    );
    fs::write(a.folder.join("new-customer.rs"), "").unwrap();
    git(&a.folder, &["add", "new-customer.rs"]);
    a.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    a.tool("s1", "Read", json!({ "file_path": "new-customer.rs" }));
    assert!(!a.run(&["links", "hunter2"], Some("s1"), "").0);
    b.tool("s2", "Read", json!({ "file_path": "src/valve.rs" }));

    let before = git(&a.folder, &["status", "--porcelain=2", "--branch"]);
    let branches = git(&a.folder, &["branch", "--list"]);
    let text = a.good(&["sync", "logs", "--yes"]);
    assert_eq!(text, "shared 1 log with origin, branch undercar/logs\n");
    assert!(
        b.good(&["sync", "logs", "--yes"])
            .starts_with("shared 1 log")
    );
    assert!(
        a.good(&["sync", "logs", "--yes"])
            .starts_with("nothing new")
    );
    assert_eq!(
        git(&a.folder, &["status", "--porcelain=2", "--branch"]),
        before
    );
    assert_eq!(git(&a.folder, &["branch", "--list"]), branches);

    for machine in [&a, &b] {
        let csv = machine.csv();
        assert!(csv.contains("s1,") && csv.contains("s2,"), "{csv}");
        let report = machine.good(&["log"]);
        assert!(report.starts_with("org/water: 2 sessions"), "{report}");
    }
    let there = all.path().join("origin.git");
    let shared = git(&there, &["log", "-p", "undercar/logs"]);
    assert!(shared.contains("src/pump.rs") && shared.contains("failed,links"));
    for secret in ["hunter2", "customer", "t@example.com"] {
        assert!(!shared.contains(secret), "{secret} in {shared}");
    }
}

// UN-00-04-00-220-001
#[test]
fn files_whose_names_were_not_shared_are_not_counted_as_one() {
    let all = origin("\n[log]\nshare = \"origin\"\n");
    let (a, b) = (
        Machine::clone(all.path(), "a"),
        Machine::clone(all.path(), "b"),
    );
    // Neither the new file nor the new note is in a commit, so their names stay on this machine.
    fs::write(a.folder.join("new.rs"), "").unwrap();
    let note = NOTE.replace("-220-001", "-220-002");
    let text = fs::read_to_string(a.folder.join(NOTE)).unwrap();
    let text = text
        .replace("-220-001", "-220-002")
        .replace("001\ncode", "002\ncode");
    fs::write(a.folder.join(&note), text).unwrap();
    // A note that others have, about a file that they don't.
    let known = NOTE.replace("-220-001", "-220-003");
    let text = fs::read_to_string(a.folder.join(NOTE)).unwrap();
    let text = text
        .replace("-220-001", "-220-003")
        .replace("001\ncode", "003\ncode")
        .replace("src/pump.rs", "late.rs");
    fs::write(a.folder.join("late.rs"), "").unwrap();
    fs::write(a.folder.join(&known), text).unwrap();
    git(&a.folder, &["add", &known]);
    git(&a.folder, &["commit", "-qm", "note"]);
    for session in ["s1", "s2"] {
        for file in ["new.rs", "late.rs", "src/valve.rs", "src/pump.rs"] {
            a.tool(session, "Edit", json!({ "file_path": file }));
        }
    }
    let own = a.good(&["log"]);
    assert!(own.contains("- new.rs: changed in 2 sessions"), "{own}");
    assert!(own.contains(&format!("- {note}: shown in 2")), "{own}");
    assert!(!own.contains("Left out"), "{own}");

    a.good(&["sync", "logs", "--yes"]);
    b.good(&["sync", "logs", "--fetch"]);
    let csv = b.csv();
    assert!(csv.contains(",change,Edit,,"), "{csv}");
    assert!(csv.contains(",shown,Edit,,"), "{csv}");
    let report = b.good(&["log"]);
    let line = "- src/valve.rs: changed in 2 sessions";
    assert!(report.contains(line), "{report}");
    assert!(!report.contains("\n- :"), "{report}");
    let line = format!("- {known}: shown in 2 sessions, file not known");
    assert!(report.contains(&line), "{report}");
    // The report says what it leaves out: the change of the new file and its note, in both sessions.
    let lines = csv.lines().filter(|l| l.contains(",Edit,,")).count();
    let left = format!("Left out of the lists by name: {lines} lines without");
    assert!(lines >= 4 && report.contains(&left), "{report}");
}

#[test]
fn a_repository_cannot_take_the_logs_of_another_by_using_its_name() {
    let all = origin("\n[log]\nshare = \"origin\"\n");
    let own = Machine::clone(all.path(), "own");
    let mut other = Machine::clone(all.path(), "other");
    other.home = own.home.clone();
    own.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    let text = other.good(&["sync", "logs", "--yes"]);
    assert_eq!(
        text,
        "no log of an agent to share yet\nno logs at origin yet\n"
    );
}

#[test]
fn a_new_machine_without_logs_of_its_own_gets_those_of_the_others() {
    let all = origin("\n[log]\nshare = \"origin\"\n");
    let old = Machine::clone(all.path(), "old");
    old.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    old.good(&["sync", "logs", "--yes"]);
    let new = Machine::clone(all.path(), "new");
    assert_eq!(
        new.good(&["sync", "logs", "--yes"]),
        "no log of an agent to share yet\nfetched the logs of others from origin\n"
    );
    let report = new.good(&["log"]);
    assert!(report.starts_with("org/water: 1 session"), "{report}");
}

#[test]
fn a_new_machine_without_logs_goes_on_when_it_cannot_reach_the_others() {
    let all = origin("\n[log]\nshare = \"origin\"\n");
    let new = Machine::clone(all.path(), "new");
    fs::remove_dir_all(all.path().join("origin.git")).unwrap();
    let text = new.good(&["sync", "logs", "--yes"]);
    assert!(text.starts_with("no log of an agent to share yet\ncannot fetch logs from origin"));
    // Whoever only asks for the logs of the others has to see that it failed.
    assert!(!new.run(&["sync", "logs", "--fetch"], None, "").0);
}

#[test]
fn nothing_is_shared_unless_the_repository_says_where() {
    let all = origin("");
    let here = Machine::clone(all.path(), "here");
    here.tool("s1", "Bash", json!({ "command": "git push" }));
    assert!(
        here.good(&["sync", "logs", "--yes"])
            .starts_with("logs stay on this machine")
    );
    let there = all.path().join("origin.git");
    assert_eq!(git(&there, &["branch", "--list", "undercar/*"]), "");
    assert!(!here.csv().contains(",share,"));
}

#[test]
fn a_push_of_the_agent_shares_in_the_background_and_a_failure_is_reported() {
    let all = origin("\n[log]\nshare = \"origin\"\n");
    let here = Machine::clone(all.path(), "here");
    let there = all.path().join("origin.git");
    let wait = |done: &dyn Fn() -> bool| {
        (0..200).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            done()
        })
    };
    // The repository alone cannot decide this. Someone has to agree once.
    here.tool("s1", "Bash", json!({ "command": "git push origin x" }));
    assert!(!here.csv().contains(",share,"));
    here.agree(&there);
    // A yes is for an address. The name can lead somewhere else later.
    let other = all.path().join("other.git");
    git(
        &here.folder,
        &[
            "remote",
            "set-url",
            "--push",
            "origin",
            other.to_str().unwrap(),
        ],
    );
    here.tool("s1", "Bash", json!({ "command": "git push origin x" }));
    assert!(!here.csv().contains(",share,"));
    git(
        &here.folder,
        &["config", "--unset", "remote.origin.pushurl"],
    );
    here.tool("s1", "Bash", json!({ "command": "git push origin x" }));
    assert!(wait(&|| !git(
        &there,
        &["branch", "--list", "undercar/logs"]
    )
    .is_empty()));
    assert!(here.csv().contains(",share,"));
    fs::rename(&there, all.path().join("gone.git")).unwrap();
    here.tool("s1", "Bash", json!({ "command": "git push origin x" }));
    assert!(wait(&|| here
        .good(&["log"])
        .contains("The last sharing of logs failed: origin:")));
}

#[test]
fn a_yes_ends_when_git_leads_the_address_somewhere_else() {
    let all = origin("\n[log]\nshare = \"github.com/o/n\"\n");
    let here = Machine::clone(all.path(), "here");
    here.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    git(
        &here.folder,
        &["config", "undercar.share", "github.com/o/n"],
    );
    let plan = here.good(&["sync", "--dry-run"]);
    assert!(plan.contains("logs: send to github.com/o/n"), "{plan}");
    for key in ["insteadOf", "pushInsteadOf"] {
        let key = format!("url.https://{key}.example.com/.{key}");
        git(&here.folder, &["config", &key, "https://github.com/"]);
        let plan = here.good(&["sync", "--dry-run"]);
        let asks = "logs: send, once a person agrees, to github.com/o/n (https://";
        assert!(plan.contains(asks), "{plan}");
        // The server of a pushInsteadOf goes before the other one.
        let server = key.split('/').nth(2).unwrap().to_lowercase();
        assert!(plan.to_lowercase().contains(&server), "{plan}");
    }
    // Git takes the first of two that fit equally well.
    let second = "url.https://second.example/a b/.pushInsteadOf";
    git(&here.folder, &["config", second, "https://github.com/"]);
    let plan = here.good(&["sync", "--dry-run"]);
    assert!(!plan.contains("second.example"), "{plan}");
    let own = "remote.https://github.com/o/n.pushurl";
    git(&here.folder, &["config", own, "https://third.example/x"]);
    let plan = here.good(&["sync", "--dry-run"]);
    assert!(plan.contains("(https://third.example/x)"), "{plan}");
}

#[test]
fn numbers_of_a_session_are_logged_and_shared_without_its_text() {
    let all = origin("\n[log]\nshare = \"origin\"\n");
    let here = Machine::clone(all.path(), "a");
    let own = all.path().join("session.jsonl");
    let step = |id: &str| {
        let call = json!({ "type": "tool_use", "id": id, "name": "Bash", "input": { "command": "hunter2" } });
        let answer = json!({ "type": "tool_result", "tool_use_id": id, "content": "sh: hunter2: command not found" });
        let lines = [call, answer].map(|p| json!({ "message": { "content": [p] } }).to_string());
        lines.join("\n") + "\n"
    };
    let stop = || {
        let input = json!({ "hook_event_name": "Stop", "session_id": "s1", "cwd": here.folder, "transcript_path": own });
        let (good, text) = here.run(&["hook"], None, &input.to_string());
        assert!(good && text.is_empty(), "{text}");
    };
    here.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    // Without the file, and with one that is not known, nothing is counted.
    stop();
    fs::write(&own, "{\"new\": \"tool_format\"}\n").unwrap();
    stop();
    assert!(!here.csv().contains(",count,"));

    fs::write(&own, step("1")).unwrap();
    stop();
    stop();
    assert_eq!(here.csv().matches(",count,commands,").count(), 1);
    fs::write(&own, step("1") + &step("2")).unwrap();
    stop();
    let report = here.good(&["log"]);
    assert!(
        report.contains("- commands: 2, in 1 of 1 session\n"),
        "{report}"
    );
    assert!(
        report.contains("- missing programs: 1, in 1 of 1 session (hunter2)\n"),
        "{report}"
    );

    here.good(&["sync", "logs", "--yes"]);
    let there = all.path().join("origin.git");
    let shared = git(&there, &["log", "-p", "undercar/logs"]);
    assert!(shared.contains(",count,missing programs,,1,"), "{shared}");
    assert!(!shared.contains("hunter2"), "{shared}");
}

/// Logs can be public, so this also checks UN-00-04-00-220-001: a command, a person's own skill
/// and a skill that is not committed yet stay out.
#[test]
fn followed_runbooks_and_loaded_skills_are_logged_by_name_only() {
    let all = origin("\n[log]\nshare = \"origin\"\n");
    let here = Machine::clone(all.path(), "a");
    let write = |path: &str, text: &str| {
        let path = here.folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    let runbook = |number: &str, commands: &str| {
        let path = format!("undercar/WA-01-01-01-110-{number}-test.md");
        write(
            &path,
            &format!(
                "---\nid: 019b4794-4c05-7000-8000-000000000{number}\ncode: WA-01-01-01-110-{number}\ntitle: How {number}?\nby: agent\nstatus: current\n---\n\n# How {number}?\n\n```sh\n{commands}\n```\n"
            ),
        );
        path
    };
    let own = runbook("101", "cargo test\npython3 try-pump.py &\nsh both.sh");
    let plain = runbook("102", "cargo test\ncargo fmt");
    let other = runbook("103", "sh both.sh");
    // An archived one is out of use, so its script identifies the runbook that is left.
    let old = runbook("104", "python3 try-pump.py");
    let text = fs::read_to_string(here.folder.join(&old)).unwrap();
    write(&old, &text.replace("status: current", "status: archived"));
    let skill = "undercar/skills/pump/SKILL.md";
    write(skill, "---\nname: pump\n---\n");
    git(&here.folder, &["add", "."]);
    git(&here.folder, &["commit", "--quiet", "-m", "x"]);
    write("undercar/skills/draft-hunter5/SKILL.md", "x");
    let personal = all.path().join("home/skills/hunter6");
    fs::create_dir_all(&personal).unwrap();
    fs::write(personal.join("SKILL.md"), "x").unwrap();

    let session = all.path().join("session.jsonl");
    let runs = |command: &str| {
        let call = json!({ "type": "tool_use", "id": "1", "name": "Bash", "input": { "command": command } });
        let answer = json!({ "type": "tool_result", "tool_use_id": "1", "content": "" });
        let lines = [call, answer].map(|p| json!({ "message": { "content": [p] } }).to_string());
        lines.join("\n") + "\n"
    };
    let loads = |folder: &Path, meta: bool| {
        let text = format!(
            "Base directory for this skill: {}\n\nhunter7",
            folder.display()
        );
        json!({ "isMeta": meta, "message": { "content": [{ "type": "text", "text": text }] } })
            .to_string()
            + "\n"
    };
    let stop = || {
        let input = json!({ "hook_event_name": "Stop", "session_id": "s1", "cwd": here.folder, "transcript_path": session });
        let (good, text) = here.run(&["hook"], None, &input.to_string());
        assert!(good, "{text}");
    };
    here.tool("s1", "Read", json!({ "file_path": "src/valve.rs" }));

    // Two runbooks name both.sh, and a person can quote what the client says.
    let nothing = [
        runs("cargo test && cargo fmt; cat try-pump.py"),
        runs("sh both.sh; sh elsewhere.sh"),
        loads(&here.folder.join("undercar/skills/pump"), false),
        loads(&personal, true),
    ];
    fs::write(&session, nothing.concat()).unwrap();
    stop();
    let csv = here.csv();
    assert!(
        !csv.contains(",followed,") && !csv.contains(",skill,"),
        "{csv}"
    );

    // A helper followed the runbook, and Claude Code finds the skill through a link.
    let helpers = all.path().join("session/subagents");
    fs::create_dir_all(&helpers).unwrap();
    let command = runs("KEY=hunter8 python3 /tmp/hunter9/try-pump.py hunter10");
    fs::write(helpers.join("agent-1.jsonl"), command).unwrap();
    let skills = here.folder.join("undercar/skills");
    #[cfg(unix)]
    let linked = {
        fs::create_dir_all(here.folder.join(".claude")).unwrap();
        std::os::unix::fs::symlink(&skills, here.folder.join(".claude/skills")).unwrap();
        here.folder.join(".claude/skills/pump")
    };
    #[cfg(not(unix))]
    let linked = skills.join("pump");
    let lines = loads(&linked, true) + &loads(&skills.join("draft-hunter5"), true);
    fs::write(&session, nothing.concat() + &lines).unwrap();
    stop();
    stop();
    let csv = here.csv();
    assert_eq!(
        csv.matches(&format!(",followed,,{own},")).count(),
        1,
        "{csv}"
    );
    assert_eq!(
        csv.matches(&format!(",skill,,{skill},")).count(),
        1,
        "{csv}"
    );
    assert_eq!(csv.matches(",followed,").count(), 1, "{csv}");
    assert!(!csv.contains(&plain) && !csv.contains(&other), "{csv}");
    assert!(
        !csv.contains("hunter6") && !csv.contains("try-pump"),
        "{csv}"
    );

    let report = here.good(&["log"]);
    for line in [
        format!("- {own}: in 1 session on 1 day\n"),
        format!("- {skill}: in 1 session on 1 day\n"),
    ] {
        assert!(report.contains(&line), "{line} {report}");
    }
    here.tool("s2", "Read", json!({ "file_path": skill }));
    let report = here.good(&["log"]);
    let head = "Skills that an agent opened as a file and did not change:";
    let line = format!("{head}\n- {skill}: in 1 session on 1 day\n");
    assert!(report.contains(&line), "{report}");
    here.tool("s1", "Edit", json!({ "file_path": own }));
    let report = here.good(&["log"]);
    let line = format!("- {own}: in 1 session on 1 day, 1 of them also changed it\n");
    assert!(report.contains(&line), "{report}");

    here.good(&["sync", "logs", "--yes"]);
    let there = all.path().join("origin.git");
    let shared = git(&there, &["log", "-p", "undercar/logs"]);
    assert!(shared.contains(&format!(",followed,,{own},,")), "{shared}");
    assert!(shared.contains(&format!(",skill,,{skill},,")), "{shared}");
    assert!(
        !shared.contains("hunter") && !shared.contains("try-pump"),
        "{shared}"
    );
}

/// A cloud machine can be deleted after the agent's last word.
#[test]
fn the_end_shares_the_models_and_tokens_of_a_session() {
    let all = origin("\n[log]\nshare = \"origin\"\n");
    let here = Machine::clone(all.path(), "a");
    let own = all.path().join("session.jsonl");
    let answer = |id: &str, model: &str| {
        json!({ "message": { "id": id, "model": model, "content": [{ "text": "hunter2" }], "usage": { "input_tokens": 1, "output_tokens": 2, "cache_read_input_tokens": 3, "cache_creation_input_tokens": 4 } } }).to_string() + "\n"
    };
    here.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    here.good(&["sync", "logs", "--yes"]);
    fs::write(&own, answer("1", "opus") + &answer("2", "opus")).unwrap();
    let helpers = all.path().join("session/subagents");
    fs::create_dir_all(&helpers).unwrap();
    fs::write(helpers.join("agent-1.jsonl"), answer("3", "haiku")).unwrap();
    let input = json!({ "hook_event_name": "Stop", "session_id": "s1", "cwd": here.folder, "transcript_path": own });
    let (good, text) = here.run(&["hook"], None, &input.to_string());
    assert!(good && text.is_empty(), "{text}");

    let there = all.path().join("origin.git");
    let line = ",,used,opus,,input=2 output=4 cache_read=6 cache_write=8,";
    let mut shared = String::new();
    for _ in 0..100 {
        shared = git(&there, &["log", "-p", "undercar/logs"]);
        if shared.contains(line) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(shared.contains(line), "{shared}");
    assert!(shared.contains(",helpers,used,haiku,,input=1 "), "{shared}");
    assert!(!shared.contains("hunter2"), "{shared}");

    let report = here.good(&["log"]);
    for line in [
        "- opus, 1 session: 2 in, 4 out, 6 from cache, 8 into cache\n",
        "- haiku in helpers, 1 session: 1 in, 2 out, 3 from cache, 4 into cache\n",
        "- s1, opus: 2 in, 4 out, 6 from cache, 8 into cache; haiku in helpers: 1 in,",
    ] {
        assert!(report.contains(line), "{line} {report}");
    }
}

#[test]
fn the_report_says_how_often_the_same_correction_came() {
    let all = origin("");
    let here = Machine::clone(all.path(), "here");
    let note = NOTE.replace("-220-", "-530-");
    let text = fs::read_to_string(here.folder.join(NOTE)).unwrap();
    let text = text
        .replace("-220-", "-530-")
        .replace("001\ncode", "002\ncode");
    let learned = "\n**Learned from:**\n\n- 2026-12-01, too fast\n- 2026-12-09, too fast again\n";
    fs::write(here.folder.join(&note), text + learned).unwrap();
    here.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    let report = here.good(&["log"]);
    let line = format!("- {note}: corrected 2 times, shown in 1 session\n");
    assert!(report.contains(&line), "{report}");
}

/// Whether the shared place has a log.
fn arrived(all: &Path) -> bool {
    !git(
        &all.join("origin.git"),
        &["branch", "--list", "undercar/logs"],
    )
    .is_empty()
}

#[test]
fn logs_leave_only_after_a_yes_and_never_where_a_machine_or_the_repository_says_less() {
    let share = "\n[log]\nshare = \"origin\"\n";
    let all = origin(share);
    let here = Machine::clone(all.path(), "here");
    here.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    for args in [
        &["sync"][..],
        &["sync", "logs"],
        &["sync", "logs", "--fetch"],
    ] {
        here.good(args);
        assert!(!arrived(all.path()), "{args:?}");
    }
    git(
        &here.folder,
        &[
            "config",
            "remote.origin.pushurl",
            "https://me:hunter2@example.com/a/b",
        ],
    );
    let text = here.good(&["sync", "--dry-run"]);
    assert!(
        text.contains("origin (https://example.com/a/b), branch"),
        "{text}"
    );
    git(
        &here.folder,
        &["config", "--unset", "remote.origin.pushurl"],
    );
    let text = here.good(&["sync", "--dry-run"]);
    assert!(
        text.contains("logs: send, once a person agrees, to origin (")
            && text.contains(".csv, 9 lines"),
        "{text}"
    );
    assert!(!arrived(all.path()));

    // Neither a yes nor an earlier one counts on a machine that keeps its logs.
    git(&here.folder, &["config", "undercar.sync.logs", "fetch"]);
    let text = here.good(&["sync", "logs", "--yes"]);
    assert!(text.starts_with("no logs at origin yet"), "{text}");
    here.agree(&all.path().join("origin.git"));
    here.tool("s1", "Bash", json!({ "command": "git push origin x" }));
    assert!(!here.csv().contains(",share,"));
    git(&here.folder, &["config", "undercar.sync.logs", "of"]);
    let (good, text) = here.run(&["sync", "logs"], None, "");
    assert!(!good && text.contains("undercar.sync.logs"), "{text}");
    here.tool("s1", "Bash", json!({ "command": "git push origin x" }));
    assert!(!here.csv().contains(",share,") && !arrived(all.path()));
    git(&here.folder, &["config", "--unset", "undercar.sync.logs"]);
    assert!(here.good(&["sync", "logs"]).starts_with("shared 1 log"));
    assert!(!here.good(&["sync", "--dry-run"]).contains(".csv"));

    // A machine cannot send more than the repository says.
    let all = origin(&format!("{share}\n[sync]\nlogs = \"fetch\"\n"));
    let here = Machine::clone(all.path(), "here");
    git(&here.folder, &["config", "undercar.sync.logs", "both"]);
    here.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    here.good(&["sync", "logs", "--yes"]);
    assert!(!arrived(all.path()));
}

#[test]
#[cfg(target_os = "linux")]
fn a_person_is_asked_once_about_logs() {
    let all = origin("\n[log]\nshare = \"origin\"\n");
    let here = Machine::clone(all.path(), "here");
    here.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    let ask = |args: &str, answer: &str| {
        let program = format!("{} {args}", env!("CARGO_BIN_EXE_undercar"));
        let mut script = Command::new("script");
        for key in [
            "CLAUDECODE",
            "CODEX_THREAD_ID",
            "CODEX_SANDBOX_NETWORK_DISABLED",
            "CURSOR_AGENT",
            "GEMINI_CLI",
        ] {
            script.env_remove(key);
        }
        script.current_dir(&here.folder);
        script.env("UNDERCAR_HOME", &here.home);
        // The input stays open until the end, because `script` waits longer once it closes.
        let (input, mut keyboard) = std::io::pipe().unwrap();
        keyboard.write_all(answer.as_bytes()).unwrap();
        script.args(["-qec", &program, "/dev/null"]).stdin(input);
        String::from_utf8_lossy(&script.output().unwrap().stdout).into_owned()
    };
    let question = "Share them from now on?";
    assert!(ask("sync", "n\n").contains(question));
    let text = ask("sync", "y\n");
    assert!(
        !text.contains(question) && text.contains("as you chose"),
        "{text}"
    );
    assert!(!arrived(all.path()));
    assert!(ask("sync logs", "y\n").contains(question));
    assert!(arrived(all.path()));
    assert!(!ask("sync logs", "").contains(question));
}

/// The rows of a push, a save and an end tell what became of the work.
#[test]
fn a_session_tells_its_branch_its_corrections_and_how_much_it_was_told() {
    let all = origin("\n[log]\nshare = \"origin\"\n");
    let here = Machine::clone(all.path(), "here");
    let there = all.path().join("origin.git");
    let folder = &here.folder;
    let work = |branch: &str| {
        git(
            folder,
            &["checkout", "--quiet", "-B", branch, "origin/main"],
        );
        fs::write(folder.join("src/valve.rs"), format!("fn {branch}() {{}}\n")).unwrap();
        git(folder, &["commit", "--quiet", "-am", branch]);
        here.tool("s1", "Bash", json!({ "command": "git push origin HEAD" }));
        here.tool("s1", "Bash", json!({ "command": "git push origin HEAD" }));
    };
    here.tool("s1", "Read", json!({ "file_path": "src/pump.rs" }));
    here.tool("s1", "Bash", json!({ "command": "git push" }));
    assert!(!here.csv().contains(",branch,"), "main is not logged");
    work("draft");
    git(folder, &["push", "--quiet", "origin", "draft"]);
    work("hunter2");
    work("wide");
    git(folder, &["checkout", "--quiet", "main"]);
    let subject = "Merge pull request #7 from org/wide";
    git(
        folder,
        &["merge", "--quiet", "--no-ff", "wide", "-m", subject],
    );
    git(folder, &["push", "--quiet", "origin", "main", "wide"]);
    let csv = here.csv();
    assert_eq!(csv.matches(",branch,,wide,").count(), 1, "{csv}");
    assert!(csv.contains(",told,PreToolUse,,"), "{csv}");

    let report = here.good(&["log"]);
    assert!(
        report.contains("- wide: merged as pull request 7, in s1\n"),
        "{report}"
    );
    assert!(
        report.contains("- draft: no merge seen, in s1\n"),
        "{report}"
    );
    assert!(report.contains(" characters in 1 session, "), "{report}");
    // A session on the same name that did nothing yet has no part in that.
    git(folder, &["checkout", "--quiet", "-B", "wide", "main"]);
    here.tool("s2", "Bash", json!({ "command": "git push" }));
    let report = here.good(&["log"]);
    assert!(
        report.contains("- wide: no merge seen, in s2\n"),
        "{report}"
    );
    git(folder, &["checkout", "--quiet", "main"]);
    git(folder, &["revert", "--no-edit", "-m", "1", "HEAD"]);
    git(folder, &["push", "--quiet", "origin", "main"]);
    let report = here.good(&["log"]);
    assert!(
        report.contains("- wide: merged as pull request 7, then reverted"),
        "{report}"
    );

    here.good(&["sync", "logs", "--yes"]);
    let shared = git(&there, &["log", "-p", "undercar/logs"]);
    assert!(shared.contains(",branch,,draft,"), "{shared}");
    // Its name stays after the merge, when the branch is gone.
    git(folder, &["push", "--quiet", "origin", "--delete", "wide"]);
    here.tool("s1", "Read", json!({ "file_path": "src/valve.rs" }));
    here.good(&["sync", "logs", "--yes"]);
    let now = git(&there, &["ls-tree", "-r", "--name-only", "undercar/logs"]);
    let now = git(
        &there,
        &[
            "show",
            &format!(
                "undercar/logs:{}",
                now.lines().find(|l| l.contains("s1")).unwrap()
            ),
        ],
    );
    assert!(now.contains(",branch,,wide,"), "{now}");
    // Nobody else knows this branch yet.
    assert!(
        shared.contains(",branch,,,") && !shared.contains("hunter2"),
        "{shared}"
    );
}

/// A change to Undercar is judged by the sessions after it, so older ones must not count.
#[test]
fn the_newest_sessions_can_be_counted_alone() {
    let all = origin("");
    let here = Machine::clone(all.path(), "here");
    let folder = here.home.join("log");
    fs::create_dir_all(&folder).unwrap();
    let head = "time,session,repository,commit,agent,event,tool,target,result,ms,detail";
    let write = |name: &str, rows: &[&str]| {
        let text = format!("{head}\n{}\n", rows.join("\n"));
        fs::write(folder.join(format!("{name}.csv")), text).unwrap();
    };
    // It began first and went on longest, and one of its lines cannot be read.
    write(
        "a",
        &[
            "2026-12-01T08:00:00.000Z,old,org/water,,,start,claude,,,1,",
            "2026-12-09T08:00:00.000Z,old,org/water,,,open,Read,src/old.rs,,1,",
            "2026-12-09T08:00:01.000Z,old,org/water,,,open,Read,src/old.rs,,much,",
        ],
    );
    // One session in two checkouts, so in two files.
    write(
        "b",
        &["2026-12-03T08:00:00.000Z,mid,org/water,,,start,claude,,,1,"],
    );
    write(
        "c",
        &["2026-12-05T08:00:00.000Z,mid,org/water,,,open,Read,src/pump.rs,,1,"],
    );
    write(
        "d",
        &["2026-12-04T08:00:00.000Z,new,org/water,,,start,claude,,,1,"],
    );
    write(
        "e",
        &["2026-12-06T08:00:00.000Z,far,org/air,,,start,claude,,,1,"],
    );

    let sessions = |args: &[&str]| {
        let csv = here.good(&[&["log", "--csv"], args].concat());
        assert_eq!(csv.lines().next(), Some(head));
        // What the table lacks comes beside it.
        let rows = csv.lines().filter(|l| l.contains(",org/"));
        let ids = rows.map(|l| l.split(',').nth(1).unwrap());
        ids.map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(sessions(&["--last", "1"]), ["new"]);
    assert_eq!(sessions(&["--last", "2"]), ["mid", "new", "mid"]);
    assert_eq!(sessions(&["--last", "2", "--all"]), ["new", "far"]);
    assert_eq!(sessions(&["--last", "9"]), sessions(&[]));

    let csv = here.good(&["log", "--csv", "--last", "2"]);
    let lacks = "Left out: 1 older session\n1 line in the logs of all sessions could not be read\n";
    assert!(csv.ends_with(lacks), "{csv}");
    let csv = here.good(&["log", "--csv"]);
    assert!(csv.ends_with("\n1 line could not be read\n"), "{csv}");

    let report = here.good(&["log", "--last", "2"]);
    let first = "org/water: the 2 of 3 sessions that started last, 2026-12-03 to 2026-12-05\n";
    assert!(report.starts_with(first), "{report}");
    let bad = "\n1 line in the logs of all sessions could not be read\n";
    assert!(report.contains(bad), "{report}");
    assert!(!report.contains("never shown"), "{report}");
    assert!(report.contains("not shown in these sessions"), "{report}");
    assert!(report.ends_with("Last active: mid, new\n"), "{report}");

    let report = here.good(&["log"]);
    assert_eq!(here.good(&["log", "--last", "3"]), report);
    assert!(report.starts_with("org/water: 3 sessions, "), "{report}");
    assert!(report.contains("1 line could not be read"), "{report}");
    for wrong in ["0", "-1", "few"] {
        assert!(!here.run(&["log", "--last", wrong], None, "").0, "{wrong}");
    }
}
