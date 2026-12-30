//! What an agent hears about files that changed elsewhere at the same time.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime},
};

fn git(folder: &Path, args: &[&str]) -> String {
    let user = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let mut git = Command::new("git");
    git.current_dir(folder)
        .args(user)
        .args(["-c", "commit.gpgsign=false"]);
    let out = git.args(args).output().unwrap();
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?}: {error}");
    String::from_utf8(out.stdout).unwrap()
}

/// A server and two clones of it, `me` and `other`.
struct World(tempfile::TempDir);

impl World {
    fn new() -> Self {
        let world = Self(tempfile::tempdir().unwrap());
        git(
            world.0.path(),
            &["init", "--quiet", "--bare", "-b", "main", "hub.git"],
        );
        world.clone_as("other", &[]);
        world.write("other", "pump.rs", "one\ntwo\nthree\nfour\nfive\nsix\n");
        world.write("other", "valve.rs", "open\n");
        world.write(
            "other",
            ".undercar.toml",
            "name = \"org/water\"\nproduct = \"WA\"\n",
        );
        // The guide for code comes with the first code file, and is not what is tested here.
        fs::create_dir_all(world.at("other").join("undercar/guides")).unwrap();
        let off = "---\nstatus: archived\n---\n";
        world.write("other", "undercar/guides/code.md", off);
        git(&world.at("other"), &["checkout", "--quiet", "-B", "main"]);
        world.push("other", "main", "first");
        world.clone_as("me", &[]);
        world
    }

    fn at(&self, who: &str) -> PathBuf {
        self.0.path().join(who)
    }

    fn clone_as(&self, who: &str, more: &[&str]) {
        // As an address, because Git ignores --depth for a folder.
        let hub = format!("file://{}", self.at("hub.git").display());
        let args = [&["clone", "--quiet"], more, &[&hub, who]].concat();
        git(self.0.path(), &args);
    }

    fn write(&self, who: &str, path: &str, text: &str) {
        fs::write(self.at(who).join(path), text).unwrap();
    }

    fn commit(&self, who: &str, why: &str) {
        git(&self.at(who), &["add", "."]);
        git(&self.at(who), &["commit", "--quiet", "-m", why]);
    }

    fn push(&self, who: &str, branch: &str, why: &str) {
        self.commit(who, why);
        let to = format!("HEAD:refs/heads/{branch}");
        git(
            &self.at(who),
            &["push", "--quiet", "--force", "origin", &to],
        );
    }

    /// Pushes a branch whose newest commit is this many hours old, and goes back to the main one.
    fn push_old(&self, branch: &str, hours: u64) {
        let other = self.at("other");
        git(&other, &["add", "."]);
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let then = now.unwrap().as_secs() - hours * 3600;
        let done = Command::new("git")
            .current_dir(&other)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(["commit", "--quiet", "-m", branch])
            .env("GIT_COMMITTER_DATE", format!("@{then} +0000"))
            .status();
        assert!(done.unwrap().success());
        let to = format!("HEAD:refs/heads/{branch}");
        git(&other, &["push", "--quiet", "origin", &to]);
        git(&other, &["reset", "--quiet", "--hard", "origin/main"]);
    }

    fn hook(&self, who: &str, session: &str, event: &str, extra: Value) -> Value {
        let mut input =
            json!({ "hook_event_name": event, "session_id": session, "cwd": self.at(who) });
        let extra = extra.as_object().unwrap().clone();
        input.as_object_mut().unwrap().extend(extra);
        let mut child = Command::new(env!("CARGO_BIN_EXE_undercar"))
            .arg("hook")
            .env("UNDERCAR_HOME", self.0.path().join("home"))
            .env("XDG_CONFIG_HOME", self.0.path().join("home/config"))
            // Cargo sets this too, but not for a test program that is started without it.
            .env("UNDERCAR_LOAD", "0/1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.to_string().as_bytes()).unwrap();
        drop(stdin);
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        serde_json::from_slice(&out.stdout).unwrap_or_default()
    }

    /// Starts a session of `me` and waits for the fetch that it starts.
    fn start(&self, session: &str) {
        self.hook("me", session, "UserPromptSubmit", json!({ "prompt": "go" }));
        let there = git(&self.at("hub.git"), &["for-each-ref", "refs/heads"]);
        let there = there.replace("refs/heads/", "refs/undercar/heads/");
        let since = Instant::now();
        while git(&self.at("me"), &["for-each-ref", "refs/undercar/heads"]) != there {
            assert!(
                since.elapsed() < Duration::from_secs(20),
                "nothing was fetched"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn open(&self, session: &str, path: &str) -> String {
        let input =
            json!({ "tool_name": "Read", "tool_input": { "file_path": self.at("me").join(path) } });
        let said = self.hook("me", session, "PreToolUse", input);
        let text = &said["hookSpecificOutput"]["additionalContext"];
        text.as_str().unwrap_or_default().to_owned()
    }

    fn stop(&self, session: &str) -> String {
        let said = self.hook("me", session, "Stop", json!({}));
        said["reason"].as_str().unwrap_or_default().to_owned()
    }
}

#[test]
fn a_file_says_once_that_it_changed_on_another_branch() {
    let world = World::new();
    let before = git(&world.at("me"), &["rev-parse", "origin/main"]);
    world.write("other", "pump.rs", "ONE\ntwo\nthree\nfour\nfive\nsix\n");
    world.push("other", "faster", "Start the pump faster");
    world.start("a");
    let text = world.open("a", "pump.rs");
    assert!(
        text.starts_with("pump.rs also changed on the branch faster, ")
            && text.contains(": \"Start the pump faster\". See it: git diff "),
        "{text}"
    );
    // The command works as it is shown.
    let command = text.trim().split("See it: git ").nth(1).unwrap();
    let words: Vec<_> = command.split(' ').collect();
    assert!(git(&world.at("me"), &words).contains("+ONE"));
    assert_eq!(world.open("a", "pump.rs"), "");
    assert_eq!(world.open("a", "valve.rs"), "");
    // UN-00-04-00-220-003: only Undercar's own copies moved.
    assert_eq!(git(&world.at("me"), &["rev-parse", "origin/main"]), before);
    assert_eq!(git(&world.at("me"), &["branch", "-r"]).lines().count(), 2);
}

// UN-00-04-00-220-011
#[test]
fn a_branch_name_never_becomes_a_command() {
    let world = World::new();
    world.write("other", "pump.rs", "ONE\ntwo\nthree\nfour\nfive\nsix\n");
    world.push("other", "x;$(touch${IFS}bad)", "faster");
    world.start("a");
    let text = world.open("a", "pump.rs");
    assert!(text.contains("\"faster\".\n"), "{text}");
    assert!(!text.contains("git diff"), "{text}");
}

#[test]
fn work_that_arrived_or_is_ones_own_is_silent() {
    let world = World::new();
    let changed = "ONE\ntwo\nthree\nfour\nfive\nsix\n";
    world.write("other", "pump.rs", changed);
    world.push("other", "faster", "faster");
    // The main branch takes it as a new commit, and goes on in the same file.
    git(
        &world.at("other"),
        &["reset", "--quiet", "--hard", "origin/main"],
    );
    world.write("other", "pump.rs", changed);
    world.push("other", "main", "faster (#1)");
    world.write("other", "pump.rs", &changed.replace("six", "SIX"));
    world.push("other", "main", "last step");
    // An older form of my own branch.
    let me = world.at("me");
    git(&me, &["pull", "--quiet", "origin", "main"]);
    git(&me, &["checkout", "--quiet", "-b", "mine"]);
    world.write("me", "valve.rs", "close\n");
    world.push("me", "mine", "draft");
    world.write("me", "valve.rs", "shut\n");
    git(
        &me,
        &["commit", "--quiet", "--all", "--amend", "-m", "done"],
    );
    // A branch that nobody touched for days.
    world.write("other", "valve.rs", "old\n");
    git(&world.at("other"), &["add", "."]);
    let old = [
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.com",
        "commit",
        "--quiet",
        "-m",
        "old",
    ];
    let done = Command::new("git")
        .current_dir(world.at("other"))
        .args(old)
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
        .status();
    assert!(done.unwrap().success());
    git(
        &world.at("other"),
        &["push", "--quiet", "origin", "HEAD:refs/heads/old"],
    );
    world.start("a");
    assert_eq!(world.open("a", "pump.rs"), "");
    assert_eq!(world.open("a", "valve.rs"), "");
}

#[test]
fn a_newer_main_branch_is_named_and_a_conflict_holds_back_once() {
    let world = World::new();
    world.write("other", "pump.rs", "ONE\ntwo\nthree\nfour\nfive\nsix\n");
    world.push("other", "main", "faster");
    world.start("a");
    let text = world.open("a", "pump.rs");
    assert!(
        text.starts_with("pump.rs is newer on main, changed ") && text.contains("\"faster\""),
        "{text}"
    );
    // Nothing was committed in this session.
    assert_eq!(world.stop("a"), "");
    world.write("me", "pump.rs", "1\ntwo\nthree\nfour\nfive\nsix\n");
    world.commit("me", "slower");
    let text = world.stop("a");
    assert!(
        text.starts_with("Your commits conflict with main in pump.rs."),
        "{text}"
    );
    assert_eq!(git(&world.at("me"), &["status", "--short"]), "");
    assert_eq!(world.stop("a"), "");
}

#[test]
fn changes_that_fit_together_do_not_hold_back() {
    let world = World::new();
    world.write("other", "pump.rs", "ONE\ntwo\nthree\nfour\nfive\nsix\n");
    world.push("other", "main", "faster");
    world.start("a");
    world.write("me", "pump.rs", "one\ntwo\nthree\nfour\nfive\nSIX\n");
    world.commit("me", "last step");
    assert_eq!(world.stop("a"), "");
}

#[test]
fn a_shallow_clone_and_a_switch_keep_it_silent() {
    let world = World::new();
    world.write("other", "pump.rs", "ONE\ntwo\nthree\nfour\nfive\nsix\n");
    world.push("other", "faster", "faster");
    fs::remove_dir_all(world.at("me")).unwrap();
    world.clone_as("me", &["--depth", "1", "--no-single-branch"]);
    world.hook("me", "a", "UserPromptSubmit", json!({ "prompt": "go" }));
    assert_eq!(world.open("a", "pump.rs"), "");
    fs::remove_dir_all(world.at("me")).unwrap();
    world.clone_as("me", &[]);
    let off =
        "name = \"org/water\"\nproduct = \"WA\"\n\n[hooks]\nfile_open = false\nfinish = false\n";
    world.write("me", ".undercar.toml", off);
    world.hook("me", "b", "UserPromptSubmit", json!({ "prompt": "go" }));
    assert_eq!(world.open("b", "pump.rs"), "");
    std::thread::sleep(Duration::from_millis(300));
    let own = git(&world.at("me"), &["for-each-ref", "refs/undercar"]);
    assert_eq!(own, "");
}

#[test]
fn a_quiet_branch_is_named_once_per_session() {
    let world = World::new();
    world.write("other", "pump.rs", "1\ntwo\nthree\nfour\nfive\nsix\n");
    world.write("other", "valve.rs", "paused\n");
    world.push_old("paused", 20);
    world.start("a");
    let text = world.open("a", "pump.rs");
    assert!(
        text.starts_with("pump.rs also changed on the branch paused, 20 hours ago"),
        "{text}"
    );
    assert!(
        text.contains("quiet, maybe dropped, and not named again for other files"),
        "{text}"
    );
    // The command for the rest of its files works as it is shown.
    let command = text.trim().split("All its files: git ").nth(1).unwrap();
    let words: Vec<_> = command.split(' ').collect();
    assert!(git(&world.at("me"), &words).contains("valve.rs"));
    // Little text, because it rarely matters.
    assert_eq!(text.lines().count(), 1, "{text}");
    assert_eq!(world.open("a", "valve.rs"), "");
    // Another session has not heard of it.
    let text = world.open("b", "valve.rs");
    assert!(text.contains("the branch paused, "), "{text}");
}

#[test]
fn a_quiet_branch_that_gets_a_new_commit_is_named_again() {
    let world = World::new();
    world.write("other", "pump.rs", "1\ntwo\nthree\nfour\nfive\nsix\n");
    world.write("other", "valve.rs", "paused\n");
    world.write("other", "tank.rs", "paused\n");
    world.push_old("paused", 20);
    world.write("me", "tank.rs", "mine\n");
    world.start("a");
    assert!(world.open("a", "pump.rs").contains("the branch paused, "));
    assert_eq!(world.open("a", "valve.rs"), "");
    let other = world.at("other");
    git(&other, &["fetch", "--quiet"]);
    git(&other, &["reset", "--quiet", "--hard", "origin/paused"]);
    world.write("other", "new.rs", "new\n");
    world.push("other", "paused", "goes on");
    // The hook does this itself after some minutes.
    let copies = "+refs/heads/*:refs/undercar/heads/*";
    git(&world.at("me"), &["fetch", "--quiet", "origin", copies]);
    let text = world.open("a", "tank.rs");
    assert!(text.contains("the branch paused, "), "{text}");
    assert!(!text.contains("dropped"), "{text}");
}

#[test]
fn a_quiet_branch_is_named_again_after_an_older_commit_or_a_shortened_history() {
    let world = World::new();
    world.write("other", "pump.rs", "1\ntwo\nthree\nfour\nfive\nsix\n");
    world.write("other", "valve.rs", "paused\n");
    world.push_old("paused", 20);
    let files = ["valve.rs", "one.rs", "two.rs"];
    for file in &files[1..] {
        world.write("me", file, "mine\n");
    }
    world.start("a");
    assert!(world.open("a", "pump.rs").contains("the branch paused, "));
    // It got a commit that was made some time ago.
    let other = world.at("other");
    git(&other, &["fetch", "--quiet"]);
    git(&other, &["reset", "--quiet", "--hard", "origin/paused"]);
    for file in files {
        world.write("other", file, "later\n");
    }
    world.push_old("paused", 13);
    let copies = "+refs/heads/*:refs/undercar/heads/*";
    git(&world.at("me"), &["fetch", "--quiet", "origin", copies]);
    assert!(world.open("a", "valve.rs").contains("the branch paused, "));
    assert_eq!(world.open("a", "one.rs"), "");
    let short = json!({ "source": "compact" });
    world.hook("me", "a", "SessionStart", short);
    let text = world.open("a", "two.rs");
    assert!(text.contains("the branch paused, "), "{text}");
}

#[test]
fn a_branch_that_rests_for_a_night_or_goes_on_is_named_at_every_file() {
    let world = World::new();
    let pump = "1\ntwo\nthree\nfour\nfive\nsix\n";
    world.write("other", "pump.rs", pump);
    world.write("other", "valve.rs", "short\n");
    world.push_old("short", 11);
    // These changes are old, but the branch got a new commit in another file.
    world.write("other", "pump.rs", &pump.replace("six", "6"));
    world.write("other", "valve.rs", "awake\n");
    world.push_old("awake", 30);
    let other = world.at("other");
    git(&other, &["fetch", "--quiet"]);
    git(&other, &["reset", "--quiet", "--hard", "origin/awake"]);
    world.write("other", "new.rs", "new\n");
    world.push("other", "awake", "goes on");
    world.start("a");
    for path in ["pump.rs", "valve.rs"] {
        let text = world.open("a", path);
        assert!(text.contains("the branch short, "), "{path}: {text}");
        assert!(text.contains("the branch awake, "), "{path}: {text}");
        assert!(!text.contains("quiet"), "{path}: {text}");
    }
}

#[test]
fn quiet_branches_do_not_push_work_that_goes_on_out_of_the_list() {
    let world = World::new();
    world.write("other", "valve.rs", "1\n");
    world.push_old("awake", 40);
    let other = world.at("other");
    git(&other, &["fetch", "--quiet"]);
    git(&other, &["reset", "--quiet", "--hard", "origin/awake"]);
    world.write("other", "new.rs", "new\n");
    world.push("other", "awake", "goes on");
    git(&other, &["reset", "--quiet", "--hard", "origin/main"]);
    for (branch, hours) in [("one", 20), ("two", 25), ("three", 30)] {
        world.write("other", "valve.rs", &format!("{branch}\n"));
        world.push_old(branch, hours);
    }
    world.start("a");
    let text = world.open("a", "valve.rs");
    assert!(
        text.starts_with("valve.rs also changed on the branch awake, "),
        "{text}"
    );
    assert!(text.contains("the branch one, "), "{text}");
    assert!(!text.contains("the branch two, "), "{text}");
}

#[test]
fn the_main_branch_is_found_behind_old_names_and_dead_references() {
    let world = World::new();
    world.write("other", "pump.rs", "ONE\ntwo\nthree\nfour\nfive\nsix\n");
    world.push("other", "main", "Start the pump faster");
    let me = world.at("me");
    git(&me, &["fetch", "--quiet", "origin"]);
    world.start("a");
    git(&me, &["update-ref", "-d", "refs/undercar/heads/main"]);
    for (name, to) in [
        ("refs/undercar/heads/main", "refs/undercar/heads/gone"),
        ("refs/remotes/origin/trunk", "refs/remotes/origin/main"),
        ("refs/remotes/origin/HEAD", "refs/remotes/origin/trunk"),
    ] {
        git(&me, &["symbolic-ref", name, to]);
    }
    let text = world.open("a", "pump.rs");
    assert!(text.starts_with("pump.rs is newer on main, "), "{text}");
}
