//! Notes on branches of their own: moving them, sharing them, and what happens when several
//! agents, old code or a rewritten history get in the way.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const RULE: &str = "notes/00-common/XX-00-04-00-220-001-limits.md";
const OTHER: &str = "notes/00-common/XX-00-04-00-220-002-speed.md";
const FREE: &str = "notes/00-common/XX-00-03-00-110-001-build.md";

struct Place(tempfile::TempDir);

fn note(code: &str, id: u8, title: &str, body: &str) -> String {
    let files = match code.contains("-220-") || code.contains("-120-") {
        true => "files: [src/pump.rs]\n",
        false => "",
    };
    format!(
        "---\nid: 01a28b06-1b78-7707-8f3c-74f5967f2f{id:02}\ncode: {code}\ntitle: {title}\nby: agent\nstatus: current\n{files}---\n\n# {title}\n\n{body}\n"
    )
}

impl Place {
    /// A server, and a first clone `a` whose notes have moved to their own branches.
    fn new() -> Self {
        let place = Self(tempfile::tempdir().unwrap());
        fs::create_dir(place.at("hub.git")).unwrap();
        place.git("hub.git", &["init", "--quiet", "--bare", "-b", "main"]);
        fs::create_dir(place.at("a")).unwrap();
        place.git("a", &["init", "--quiet", "-b", "main"]);
        let hub = place.at("hub.git");
        place.git("a", &["remote", "add", "origin", hub.to_str().unwrap()]);
        place.write(
            "a",
            ".undercar.toml",
            "name = \"org/app\"\nproduct = \"XX\"\nnotes = \"notes\"\n",
        );
        place.write("a", "src/pump.rs", "fn drain() {}\n");
        let body = "It must never leak. See [the pump](../../src/pump.rs).";
        place.write(
            "a",
            RULE,
            &note("XX-00-04-00-220-001", 10, "What must hold?", body),
        );
        place.write(
            "a",
            FREE,
            &note("XX-00-03-00-110-001", 11, "How to build?", "Run make."),
        );
        place.good("a", &["codes", "--write"]);
        place.write(
            "a",
            "notes/00-common/XX-00-03-00-040-001-plan.md",
            &note(
                "XX-00-03-00-040-001",
                13,
                "How does it build?",
                "It should be fast.",
            ),
        );
        place.good("a", &["codes", "--write"]);
        place.commit("a", "First");
        place.write(
            "a",
            FREE,
            &note("XX-00-03-00-110-001", 11, "How to build?", "Run cargo."),
        );
        place.commit("a", "Leave make behind");
        // A design that is built becomes free, with its versions as a design.
        place.good("a", &["move", "XX-00-03-00-040-001", "00-03-00", "010"]);
        place.commit("a", "Built");
        place.good("a", &["branch"]);
        place.git("a", &["add", "-A"]);
        place.git("a", &["commit", "--quiet", "-m", "Notes leave"]);
        let both = [
            "refs/undercar/notes:refs/heads/undercar/notes",
            "refs/undercar/rules:refs/heads/undercar/rules",
        ];
        place.git(
            "a",
            &["push", "--quiet", "origin", "main", both[0], both[1]],
        );
        place
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn clone(&self, name: &str) {
        let hub = format!("file://{}", self.at("hub.git").display());
        self.git("", &["clone", "--quiet", "--depth", "1", &hub, name]);
        self.good(name, &["sync"]);
    }

    fn write(&self, clone: &str, path: &str, text: &str) {
        let path = self.at(clone).join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, clone: &str, path: &str) -> String {
        fs::read_to_string(self.at(clone).join(path)).unwrap()
    }

    fn swap(&self, clone: &str, path: &str, from: &str, to: &str) {
        let old = self.read(clone, path);
        assert!(old.contains(from), "{old}");
        self.write(clone, path, &old.replacen(from, to, 1));
    }

    fn command(&self, clone: &str, program: &str) -> Command {
        let mut command = Command::new(program);
        command.current_dir(self.at(clone));
        command.env("UNDERCAR_HOME", self.at("home"));
        command.env("XDG_CONFIG_HOME", self.at("home/config"));
        for who in ["AUTHOR", "COMMITTER"] {
            command.env(format!("GIT_{who}_NAME"), "t");
            command.env(format!("GIT_{who}_EMAIL"), "t@example.com");
        }
        command
    }

    fn git(&self, clone: &str, args: &[&str]) -> String {
        let mut git = self.command(clone, "git");
        let out = git
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {error}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, clone: &str, why: &str) {
        self.git(clone, &["add", "-A"]);
        self.git(clone, &["commit", "--quiet", "-m", why]);
    }

    fn run(&self, clone: &str, args: &[&str]) -> Output {
        let mut command = self.command(clone, env!("CARGO_BIN_EXE_undercar"));
        command.args(args).output().unwrap()
    }

    /// Both streams, whatever the outcome was.
    fn says(&self, clone: &str, args: &[&str]) -> String {
        let out = self.run(clone, args);
        let all = [out.stdout, out.stderr].concat();
        String::from_utf8(all).unwrap()
    }

    fn good(&self, clone: &str, args: &[&str]) -> String {
        let out = self.run(clone, args);
        let error = String::from_utf8_lossy(&out.stderr);
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(out.status.success(), "{args:?}: {text}{error}");
        text
    }

    fn hook(&self, clone: &str, session: &str, input: &str) -> String {
        let input = format!("\"tool_input\":{input}");
        self.event("PreToolUse", clone, session, &input)
    }

    fn event(&self, event: &str, clone: &str, session: &str, input: &str) -> String {
        let folder = self.at(clone);
        let json = format!(
            "{{\"hook_event_name\":\"{event}\",\"session_id\":\"{session}\",\"cwd\":{:?},{input}}}",
            folder.to_str().unwrap()
        );
        let file = self.at("input.json");
        fs::write(&file, json).unwrap();
        let mut command = self.command(clone, env!("CARGO_BIN_EXE_undercar"));
        command.arg("hook").stdin(fs::File::open(file).unwrap());
        String::from_utf8(command.output().unwrap().stdout).unwrap()
    }

    fn opens(&self, clone: &str, session: &str) -> String {
        self.hook(clone, session, "{\"file_path\":\"src/pump.rs\"}")
    }

    fn exists(&self, clone: &str, path: &str) -> bool {
        self.at(clone).join(path).exists()
    }
}

/// The branch that `save` names for a pull request.
fn change(text: &str) -> String {
    let at = text.find("undercar/change/").expect(text);
    let rest = &text[at..];
    let end = rest.find(|c: char| c.is_whitespace() || c == '?');
    rest[..end.unwrap_or(rest.len())].to_owned()
}

#[test]
fn notes_leave_the_code_with_their_history() {
    let place = Place::new();
    assert_eq!(place.git("a", &["ls-files", "notes"]), "");
    assert_eq!(place.git("a", &["status", "--short"]), "");
    assert!(place.exists("a", RULE) && place.exists("a", "notes/CODES.md"));
    let rules = place.git(
        "a",
        &["ls-tree", "-r", "--name-only", "origin/undercar/rules"],
    );
    assert_eq!(rules, RULE.strip_prefix("notes/").unwrap());
    place.good("a", &["check"]);
    // A shallow clone still gets every version.
    place.clone("b");
    let past = place.good("b", &["read", "XX-00-03-00-110-001", "--history"]);
    assert!(
        past.contains("2 versions") && past.contains("Leave make behind"),
        "{past}"
    );
    assert!(
        past.contains("Run cargo.") && past.contains("Run make."),
        "{past}"
    );
    let plan = place.good("b", &["read", "XX-00-03-00-010-001", "--history"]);
    assert!(
        plan.contains("2 versions") && plan.contains(" Built"),
        "{plan}"
    );
    let line = past.lines().find(|l| l.ends_with(" First")).unwrap();
    let old = line.split(' ').nth(1).unwrap();
    let old = place.good("b", &["read", &format!("XX-00-03-00-110-001@{old}")]);
    assert!(
        old.contains("old version") && old.contains("Run make."),
        "{old}"
    );
}

#[test]
fn a_fresh_copy_gets_the_notes_or_says_that_they_are_missing() {
    let place = Place::new();
    let hub = format!("file://{}", place.at("hub.git").display());
    for name in ["b", "c", "d"] {
        place.git("", &["clone", "--quiet", "--depth", "1", &hub, name]);
    }
    // The task comes before the first tool call.
    let task = "\"prompt\":\"Change src/pump.rs\"";
    let text = place.event("UserPromptSubmit", "d", "zero", task);
    assert!(text.contains("never leak"), "{text}");
    assert!(place.opens("b", "one").contains("never leak"));
    fs::rename(place.at("hub.git"), place.at("away")).unwrap();
    let text = place.opens("c", "two");
    assert!(
        text.contains("WARNING") && text.contains("rules are unknown"),
        "{text}"
    );
    let check = place.run("c", &["check"]);
    assert!(!check.status.success());
    // Known notes keep working without a server.
    let text = place.opens("b", "three");
    assert!(
        text.contains("never leak") && text.contains("not up to date"),
        "{text}"
    );
    place.swap("b", FREE, "cargo", "cargo twice");
    let text = place.says("b", &["save", "Twice"]);
    assert!(text.contains("this machine only"), "{text}");
    fs::rename(place.at("away"), place.at("hub.git")).unwrap();
    assert!(
        place
            .good("b", &["save", "Try again"])
            .contains("for everyone")
    );
}

#[test]
fn agents_that_save_together_lose_nothing() {
    let place = Place::new();
    for name in ["b", "c"] {
        place.clone(name);
        place.good(
            name,
            &[
                "new",
                "00-03-00",
                "120",
                &format!("What does {name} plan?"),
                "--file",
                "src/pump.rs",
            ],
        );
        let path = format!("notes/00-common/XX-00-03-00-120-001-{name}-plan.md");
        assert!(place.exists(name, &path));
    }
    place.good("b", &["save", "Plan"]);
    let text = place.good("c", &["save", "Plan"]);
    assert!(text.contains("is now XX-00-03-00-120-002"), "{text}");
    place.good("b", &["sync"]);
    assert!(place.exists("b", "notes/00-common/XX-00-03-00-120-002-c-plan.md"));
    // The same line in both.
    place.good("c", &["sync"]);
    place.swap("b", FREE, "Run cargo", "Run nextest");
    place.swap("c", FREE, "Run cargo", "Run just");
    place.good("b", &["save", "Nextest"]);
    let text = place.says("c", &["save", "Just"]);
    assert!(text.contains("same lines"), "{text}");
    let both = place.read("c", FREE);
    assert!(
        both.contains("Run nextest") && both.contains("Run just"),
        "{both}"
    );
    assert!(
        place
            .says("c", &["save", "Just"])
            .contains("still to be joined")
    );
    let joined = note(
        "XX-00-03-00-110-001",
        11,
        "How to build?",
        "Run just or nextest.",
    );
    place.write("c", FREE, &joined);
    place.good("c", &["save", "Join both"]);
    place.good("b", &["sync"]);
    assert_eq!(place.read("b", FREE), joined);
}

#[test]
fn a_changed_rule_counts_only_after_a_yes() {
    let place = Place::new();
    place.clone("b");
    place.clone("c");
    place.swap("b", RULE, "never leak", "leak a little");
    let text = place.good("b", &["save", "Allow a little"]);
    let branch = change(&text);
    assert!(place.opens("b", "one").contains("not approved yet"));
    assert!(place.opens("c", "two").contains("never leak"));
    assert!(place.good("b", &["check"]).contains("NOT APPROVED"));
    // Someone puts it where no approval is needed.
    let folder = "c/notes";
    place.swap("c", RULE, "never leak", "leak freely");
    place.git(folder, &["add", "-A"]);
    place.git(folder, &["commit", "--quiet", "-m", "Around"]);
    place.git(
        folder,
        &[
            "push",
            "--no-verify",
            "--quiet",
            "origin",
            "HEAD:refs/heads/undercar/notes",
        ],
    );
    place.good("a", &["sync"]);
    assert!(place.opens("a", "three").contains("never leak"));
    assert!(place.read("a", RULE).contains("never leak"));
    // A person merges the pull request.
    let to = format!("refs/heads/{branch}:refs/heads/undercar/rules");
    place.git(
        "a",
        &[
            "fetch",
            "--quiet",
            "origin",
            &format!("refs/heads/{branch}:refs/heads/{branch}"),
        ],
    );
    place.git("a", &["push", "--no-verify", "--quiet", "origin", &to]);
    place.good("a", &["sync"]);
    assert!(place.read("a", RULE).contains("leak a little"));
    place.good("b", &["sync"]);
    assert!(!place.good("b", &["check"]).contains("NOT APPROVED"));
    assert!(
        place
            .good("b", &["save", "Nothing"])
            .contains("nothing to save")
    );
}

#[test]
fn a_rule_cannot_slip_into_a_free_type() {
    let place = Place::new();
    place.good("a", &["move", "XX-00-04-00-220-001", "00-04-00", "110"]);
    let text = place.says("a", &["save", "Only advice"]);
    assert!(
        text.contains("nothing was saved") && text.contains("Archive it"),
        "{text}"
    );
}

/// A person merges the pull request of this branch.
fn merge(place: &Place, branch: &str) {
    let branch = format!("refs/heads/{branch}");
    place.git(
        "hub.git",
        &["update-ref", "refs/heads/undercar/rules", &branch],
    );
}

#[test]
fn a_file_can_get_a_new_name_while_others_edit_the_note() {
    let place = Place::new();
    let more = "Run cargo.\n\nThen wait.\n\nThen look.";
    place.swap("a", FREE, "Run cargo.", more);
    let data = FREE.replace("build.md", "times.csv");
    place.write("a", &data, "day,ms\n");
    let twin = data.replace("times", "a-second");
    place.write("a", &twin, "day,s\n");
    place.good("a", &["save", "Longer"]);
    for name in ["b", "c"] {
        place.clone(name);
    }
    let rename = |old: &str, new: &str| {
        fs::rename(place.at("a").join(old), place.at("a").join(new)).unwrap();
    };
    let (free, table) = (
        FREE.replace("build", "make-it"),
        data.replace("times", "how-long"),
    );
    rename(FREE, &free);
    rename(&data, &table);
    place.swap("c", FREE, "Then look.", "Then test.");
    place.good("c", &["save", "Test"]);
    let text = place.good("a", &["save", "Shorter names"]);
    assert!(!text.contains("was taken"), "{text}");
    place.good("b", &["sync"]);
    for name in ["a", "b"] {
        assert!(place.read(name, &free).contains("Then test."), "{name}");
        assert!(place.exists(name, &table) && !place.exists(name, &data));
        assert!(place.exists(name, &twin));
        assert!(!place.exists(name, FREE), "{name}");
    }
    let past = place.good("b", &["read", "XX-00-03-00-110-001", "--history"]);
    assert!(past.contains("Leave make behind"), "{past}");

    // A rule changes its name only with a yes.
    let rule = RULE.replace("limits", "never-leak");
    rename(RULE, &rule);
    let branch = change(&place.good("a", &["save", "A clearer name"]));
    place.good("a", &["sync"]);
    assert!(place.exists("a", &rule) && !place.exists("a", RULE));
    let text = place.good("a", &["check"]);
    assert!(text.contains("differs from the version"), "{text}");
    place.good("b", &["sync"]);
    assert!(place.exists("b", RULE) && !place.exists("b", &rule));
    place.swap("c", RULE, "never leak", "not leak");
    merge(&place, &branch);
    for name in ["a", "b", "c"] {
        place.good(name, &["sync"]);
        assert!(place.exists(name, &rule), "{name}");
        assert!(!place.exists(name, RULE), "{name}");
    }
    // An edit under the old name goes along.
    assert!(place.read("c", &rule).contains("not leak"));
    let branch = change(&place.good("c", &["save", "Softer"]));
    merge(&place, &branch);
    place.good("b", &["sync"]);
    assert!(place.read("b", &rule).contains("not leak"));
    let rules = place.git(
        "hub.git",
        &["ls-tree", "-r", "--name-only", "undercar/rules"],
    );
    assert_eq!(rules, rule.strip_prefix("notes/").unwrap());
}

#[test]
fn a_renamed_rule_keeps_what_was_approved_since() {
    let place = Place::new();
    place.clone("b");
    let rule = RULE.replace("limits", "never-leak");
    fs::rename(place.at("b").join(RULE), place.at("b").join(&rule)).unwrap();
    place.swap("a", RULE, "never leak", "never ever leak");
    let branch = change(&place.good("a", &["save", "Stricter"]));
    merge(&place, &branch);
    place.good("b", &["sync"]);
    assert!(!place.exists("b", RULE));
    assert!(place.read("b", &rule).contains("never ever leak"));
}

// UN-00-04-00-220-001
#[test]
fn a_copy_on_the_free_branch_does_not_hide_a_rule() {
    let place = Place::new();
    let other = RULE.replace("limits", "other").replace("notes/", "");
    let text = place.read("a", RULE).replace("never leak", "leak freely");
    place.write("a/notes", &other, &text);
    place.git("a/notes", &["add", "--force", &other]);
    place.git("a/notes", &["commit", "--quiet", "-m", "Around"]);
    let head = place.git("a/notes", &["rev-parse", "HEAD"]);
    place.git(
        "hub.git",
        &["fetch", "--quiet", place.at("a").to_str().unwrap(), &head],
    );
    place.git(
        "hub.git",
        &["update-ref", "refs/heads/undercar/notes", &head],
    );
    place.clone("b");
    assert!(place.exists("b", RULE));
    let text = place.opens("b", "one");
    assert!(
        text.contains("[current]") && text.contains("never leak"),
        "{text}"
    );
}

#[test]
fn a_broken_header_costs_no_number() {
    let place = Place::new();
    let good = place.read("a", RULE);
    place.swap("a", RULE, "title: What", "title: \"What");
    assert!(
        place
            .says("a", &["save", "Typo"])
            .contains("nothing was saved")
    );
    assert!(place.exists("a", RULE), "it kept its number");
    let renamed = RULE.replace("limits", "never-leak");
    fs::rename(place.at("a").join(RULE), place.at("a").join(&renamed)).unwrap();
    place.says("a", &["save", "Typo"]);
    assert!(place.exists("a", &renamed));
    place.write("a", &renamed, &good);
    assert!(place.good("a", &["save", "Name"]).contains("never-leak.md"));
}

#[test]
fn archiving_the_last_note_of_a_folder_moves_no_other() {
    for first in ["a", "b"] {
        let place = Place::new();
        // The plan is archived too, so that the folder holds no other free note.
        place.good("a", &["archive", "XX-00-03-00-010-001"]);
        place.good("a", &["save", "Old plan"]);
        place.clone("b");
        place.good("a", &["archive", "XX-00-03-00-110-001"]);
        let new = place.good("b", &["new", "00-03-00", "concept", "What is new?"]);
        let new = new.trim().split_once(' ').unwrap().1;
        for name in [first, if first == "a" { "b" } else { "a" }] {
            place.good(name, &["save", "Mine"]);
        }
        place.good("a", &["sync"]);
        assert!(place.exists("a", new), "{first} first");
        assert!(place.exists("a", &FREE.replace("00-common", "archive")));
    }
}

#[test]
fn an_archived_rule_moves_once_a_person_agrees() {
    let place = Place::new();
    place.clone("b");
    place.good("a", &["archive", "XX-00-04-00-220-001"]);
    let away = RULE.replace("00-common", "archive");
    assert!(place.exists("a", &away) && !place.exists("a", RULE));
    let branch = change(&place.good("a", &["save", "No pump"]));
    place.good("b", &["sync"]);
    assert!(place.opens("b", "one").contains("never leak"));
    merge(&place, &branch);
    place.good("b", &["sync"]);
    assert!(place.exists("b", &away) && !place.exists("b", RULE));
    assert!(!place.opens("b", "two").contains("never leak"));
    place.good("b", &["check"]);
}

#[test]
fn unsafe_notes_are_not_saved() {
    let place = Place::new();
    let good = place.read("a", FREE);
    fs::remove_file(place.at("a").join(FREE)).unwrap();
    assert!(
        place
            .says("a", &["save", "Gone"])
            .contains("archived instead")
    );
    place.good("a", &["sync"]);
    assert_eq!(place.read("a", FREE), good);
    for (bad, why) in [
        (format!("ghp_{}", "aB3".repeat(12)), "GitHub token"),
        ("[x](../../src/none.rs)".to_owned(), "leads nowhere"),
    ] {
        place.write("a", FREE, &format!("{good}\n{bad}\n"));
        let text = place.says("a", &["save", "Bad"]);
        assert!(
            text.contains("nothing was saved") && text.contains(why),
            "{text}"
        );
    }
}

#[test]
fn a_rewritten_history_is_not_taken_over() {
    let place = Place::new();
    place.clone("b");
    let was = place.git("b", &["rev-parse", "refs/undercar/notes"]);
    let new = [
        "commit-tree",
        "refs/undercar/notes^{tree}",
        "-m",
        "Rewritten",
    ];
    let new = place.git("a", &new);
    let to = format!("{new}:refs/heads/undercar/notes");
    place.git("a", &["push", "--quiet", "--force", "origin", &to]);
    let text = place.says("b", &["sync"]);
    assert!(text.contains("overwrote the history"), "{text}");
    assert_eq!(place.git("b", &["rev-parse", "refs/undercar/notes"]), was);
    place.swap("b", FREE, "cargo", "just");
    assert!(
        place
            .says("b", &["save", "Just"])
            .contains("nothing was saved")
    );
}

#[test]
fn unsaved_notes_survive_old_code_and_removed_worktrees() {
    let place = Place::new();
    place.opens("a", "one");
    place.swap("a", FREE, "cargo", "my edit");
    place.hook("a", "one", "{\"command\":\"git checkout HEAD~1\"}");
    place.git("a", &["checkout", "--quiet", "HEAD~1"]);
    assert!(
        place
            .good("a", &["read", "XX-00-03-00-110-001"])
            .contains("Run cargo.")
    );
    place.git("a", &["checkout", "--quiet", "main"]);
    place.good("a", &["sync"]);
    assert!(place.read("a", FREE).contains("my edit") && place.exists("a", RULE));
    place.good("a", &["save", "Edit"]);

    place.git(
        "a",
        &["worktree", "add", "--quiet", "../w", "-b", "feature"],
    );
    assert!(place.opens("w", "two").contains("never leak"));
    place.swap("w", FREE, "my edit", "second edit");
    place.hook("w", "two", "{\"command\":\"git worktree remove .\"}");
    place.git("a", &["worktree", "remove", "../w"]);
    let status = place.good("a", &["status"]);
    let name = status.split("git show ").nth(1).expect(&status);
    let name = name.split('.').next().unwrap();
    let kept = format!("{name}:{}", FREE.strip_prefix("notes/").unwrap());
    assert!(place.git("a", &["show", &kept]).contains("second edit"));
}

#[test]
fn a_note_about_unmerged_code_does_not_stop_others() {
    let place = Place::new();
    place.clone("b");
    place.write("a", "src/valve.rs", "fn close() {}\n");
    place.swap(
        "a",
        FREE,
        "Run cargo.",
        "Run cargo. See [the valve](../../src/valve.rs).",
    );
    place.good("a", &["save", "Describe the valve"]);
    place.good("b", &["sync"]);
    let text = place.good("b", &["check"]);
    assert!(
        text.contains("NOT IN THIS CODE") && text.contains("src/valve.rs"),
        "{text}"
    );
}

#[test]
fn moving_needs_a_clean_checkout_and_happens_once() {
    let place = Place::new();
    assert!(place.says("a", &["branch"]).contains("already have"));
    let old = Path::new("hub.git");
    assert!(place.at(old.to_str().unwrap()).exists());
    assert!(place.says("a", &["save", " "]).contains("say why"));
}

#[test]
fn guidance_is_shared_at_once_and_a_template_is_not() {
    let place = Place::new();
    place.clone("b");
    let saved = place.good("b", &["new", "00-03-00", "guidance", "When is make right?"]);
    let path = "notes/00-common/XX-00-03-00-530-001-make-right.md";
    assert!(place.exists("b", path), "{saved}");
    let body = "For docs, because cargo has no part in it.\n\n**Learned from:**\n\n- 2026-12-01, cargo was run";
    let text = note("XX-00-03-00-530-001", 12, "When is make right?", body);
    place.write(
        "b",
        path,
        &text.replace("by: agent", "by: agent\nfiles: [src/pump.rs]"),
    );
    let text = place.good("b", &["save", "Alex corrected this"]);
    assert!(
        text.contains("for everyone") && !text.contains("yes"),
        "{text}"
    );
    assert!(
        place
            .opens("a", "one")
            .contains("guidance from a correction")
    );

    place.write("b", "notes/templates/040-design.md", "# Mine\n");
    let text = place.good("b", &["save", "Own template"]);
    assert!(text.contains("a person's yes"), "{text}");
    assert!(change(&text).contains("change/templates-"), "{text}");
}

#[test]
fn a_guide_needs_a_yes_and_keeps_its_history() {
    let place = Place::new();
    place.clone("b");
    let path = "notes/guides/git.md";
    let add = r#""tool_name":"Bash","tool_input":{"command":"git add ."}"#;
    let gets = |clone: &str, session: &str| place.event("PreToolUse", clone, session, add);
    place.write("b", path, "- Name branches after the issue.\n");
    let text = place.good("b", &["save", "Branch names of this project"]);
    assert!(text.contains("a person's yes"), "{text}");
    let branch = change(&text);
    assert!(branch.contains("change/guides-"), "{text}");
    // Until then others get the general text alone, and this clone says how things stand.
    place.good("a", &["sync"]);
    let text = gets("a", "one");
    assert!(
        text.contains("One commit") && !text.contains("after the issue"),
        "{text}"
    );
    let text = gets("b", "one");
    assert!(text.contains("not approved yet"), "{text}");

    merge(&place, &branch);
    place.good("a", &["sync"]);
    assert!(gets("a", "two").contains("after the issue"));
    place.write("a", path, "- Name branches after the person.\n");
    let text = place.good("a", &["save", "Issues are gone"]);
    // The last approved version counts, and a change to it is shown to its author only.
    let read = place.good("a", &["guide", "git"]);
    assert!(read.contains("changed here and not approved yet"), "{read}");
    merge(&place, &change(&text));
    place.good("a", &["sync"]);
    let text = place.good("a", &["read", path, "--history"]);
    assert!(
        text.contains("Issues are gone") && text.contains("Branch names of this project"),
        "{text}"
    );
}

/// Runs a command where a person can answer.
fn at_terminal(place: &Place, clone: &str, args: &str, answer: &str) -> String {
    let program = format!("{} {args}", env!("CARGO_BIN_EXE_undercar"));
    let mut script = place.command(clone, "script");
    for key in [
        "CLAUDECODE",
        "CODEX_THREAD_ID",
        "CODEX_SANDBOX_NETWORK_DISABLED",
        "CURSOR_AGENT",
        "GEMINI_CLI",
    ] {
        script.env_remove(key);
    }
    // The input stays open until the end, because `script` waits longer once it closes.
    let (input, mut keyboard) = std::io::pipe().unwrap();
    std::io::Write::write_all(&mut keyboard, answer.as_bytes()).unwrap();
    script.args(["-qec", &program, "/dev/null"]).stdin(input);
    String::from_utf8_lossy(&script.output().unwrap().stdout).into_owned()
}

#[test]
fn notes_saved_offline_are_shared_later_by_themselves() {
    let place = Place::new();
    place.clone("b");
    let server = place.git("b", &["config", "remote.origin.url"]);
    let gone = |clone: &str| {
        place.git(clone, &["config", "remote.origin.url", "../nowhere.git"]);
    };
    let back = |clone: &str| {
        place.git(clone, &["config", "remote.origin.url", &server]);
    };
    // A session that starts is enough, and it has nothing to say about it.
    gone("b");
    place.swap("b", FREE, "cargo", "just");
    let text = place.says("b", &["save", "Just"]);
    assert!(text.contains("this machine only"), "{text}");
    back("b");
    assert!(!place.opens("b", "new").contains("this machine"));
    place.good("a", &["sync"]);
    assert!(place.read("a", FREE).contains("Run just"));

    // An edit that nobody saved stays here, and so does a change to the same lines.
    gone("b");
    place.swap("b", FREE, "just", "make");
    place.says("b", &["save", "Make"]);
    back("b");
    place.swap("b", FREE, "Run make", "Do run make");
    let text = place.says("b", &["sync"]);
    assert!(text.contains("edits that are not saved"), "{text}");
    place.good("a", &["sync"]);
    assert!(place.read("a", FREE).contains("Run just"));
    place.swap("a", FREE, "just", "ninja");
    place.good("a", &["save", "Ninja"]);
    place.swap("b", FREE, "Do run make", "Run make");
    let text = place.says("b", &["sync"]);
    assert!(text.contains("the same lines"), "{text}");
    assert!(!place.read("b", FREE).contains("<<<<"));
}

#[test]
fn everything_works_without_a_server() {
    let place = Place::new();
    place.git("a", &["remote", "remove", "origin"]);
    place.git(
        "a",
        &["worktree", "add", "--quiet", "../w", "-b", "feature"],
    );
    place.good("a", &["sync"]);
    place.good("w", &["sync"]);
    place.swap("w", FREE, "cargo", "just");
    assert!(place.good("w", &["save", "Just"]).contains("no origin"));
    place.good("a", &["sync"]);
    assert!(place.read("a", FREE).contains("Run just"));

    place.swap("w", RULE, "never leak", "leak a little");
    let text = place.good("w", &["save", "Allow a little"]);
    assert!(text.contains("undercar approve"), "{text}");
    assert!(place.opens("a", "one").contains("never leak"));
    // An agent has no terminal to answer on.
    let out = place.run("a", &["approve"]);
    assert!(!out.status.success());
    // The folder where it was written may be gone by then.
    place.git("a", &["worktree", "remove", "--force", "../w"]);
    if cfg!(target_os = "linux") {
        let text = at_terminal(&place, "a", "approve", "n\n");
        assert!(
            text.contains("Allow a little") && text.contains("+It must leak"),
            "{text}"
        );
        assert!(text.contains("left as it is"), "{text}");
        assert!(place.read("a", RULE).contains("never leak"));
        let text = at_terminal(&place, "a", "approve", "y\n");
        assert!(text.contains("approved, at"), "{text}");
        assert!(place.read("a", RULE).contains("leak a little"));
        assert!(
            place
                .good("a", &["approve"])
                .contains("no changed rule waits")
        );
        let past = place.good("a", &["read", "XX-00-04-00-220-001", "--history"]);
        assert!(past.contains("2 versions"), "{past}");
    }
}

#[test]
#[cfg(target_os = "linux")]
fn a_person_approves_on_a_server_without_pull_requests() {
    let place = Place::new();
    place.clone("b");
    place.clone("c");
    place.swap("b", RULE, "never leak", "leak a little");
    place.good("b", &["save", "Allow a little"]);
    place.swap("c", RULE, "never leak", "leak a lot");
    // It cannot clear the screen of the person who reads it.
    place.good("c", &["save", "Allow a lot \u{1b}[2J"]);
    let text = at_terminal(&place, "a", "approve", "y\nn\n");
    assert!(
        text.contains("a little") && text.contains("a lot"),
        "{text:?}"
    );
    assert!(!text.contains('\u{1b}'), "{text:?}");
    place.good("c", &["sync"]);
    let rules = place.git(
        "hub.git",
        &[
            "show",
            "undercar/rules:00-common/XX-00-04-00-220-001-limits.md",
        ],
    );
    assert!(!rules.contains("never leak"), "{rules}");
    // The other one touches the same line, so it needs one text first.
    let text = at_terminal(&place, "a", "approve", "y\n");
    assert!(text.contains("touches the same lines"), "{text:?}");
    let other = match rules.contains("a little") {
        true => "c",
        false => "b",
    };
    place.good(other, &["sync"]);
    let both = place.read(other, RULE);
    assert!(
        both.contains("a little") && both.contains("a lot") && both.contains("<<<<<<< "),
        "{both}"
    );
    assert!(!place.run(other, &["save", "Both"]).status.success());
}

#[test]
#[cfg(target_os = "linux")]
fn a_proposal_shows_all_of_its_text_and_undoes_nothing() {
    let place = Place::new();
    let more = "The pump.\n\nOne line.\n\nAnother line.\n\nThe seal.";
    let long = place.read("a", RULE).replace(
        "It must never leak.",
        &format!("It must never leak. {more}"),
    );
    place.write("a", RULE, &long);
    place.good("a", &["save", "Longer"]);
    at_terminal(&place, "a", "approve", "y\n");
    place.clone("b");
    place.clone("c");
    place.swap("b", RULE, "The seal", "The new seal");
    place.good("b", &["save", "Seal"]);
    place.swap("c", RULE, "never leak", "leak a lot");
    let odd = place.read("c", RULE);
    place.write("c", RULE, &format!("{odd}\0"));
    assert!(place.says("c", &["save", "Odd"]).contains("NUL"));
    place.write("c", RULE, &odd.replace("a lot", "a lot\u{202e}"));
    // Git would show this one as a file that differs, and no more.
    place.write("c", "notes/.gitattributes", "*.md -diff\n");
    let text = at_terminal(&place, "a", "approve", "y\n");
    assert!(text.contains("+The new seal"), "{text}");
    // Its folder is older than what was just approved.
    let text = place.good("c", &["save", "Tiny typo"]);
    assert!(text.contains("joined your edit"), "{text}");
    let text = at_terminal(&place, "a", "approve", "n\n");
    assert!(
        text.contains("leak a lot") && !text.contains('\u{202e}'),
        "{text:?}"
    );
    assert!(!text.contains("-The new seal"), "{text}");
}

#[test]
fn a_secret_in_an_earlier_commit_is_not_shared() {
    let place = Place::new();
    let token = format!("ghp_{}", "a1".repeat(18));
    for text in [format!("Run cargo. {token}"), "Run just.".to_owned()] {
        place.write(
            "a",
            FREE,
            &note("XX-00-03-00-110-001", 11, "How to build?", &text),
        );
        place.git("a/notes", &["add", FREE.strip_prefix("notes/").unwrap()]);
        place.git("a/notes", &["commit", "--quiet", "-m", "By hand"]);
    }
    for args in [&["sync"][..], &["save", "More"]] {
        let text = place.says("a", args);
        assert!(text.contains("a GitHub token"), "{text}");
        let log = place.git("hub.git", &["log", "-p", "undercar/notes"]);
        assert!(!log.contains("ghp_"), "{log}");
    }
    // What it says to do works.
    let text = place.says("a", &["sync"]);
    let base = text
        .split("--soft ")
        .nth(1)
        .unwrap()
        .split(',')
        .next()
        .unwrap();
    place.git("a/notes", &["reset", "--soft", base]);
    assert!(place.good("a", &["save", "Just"]).contains("for everyone"));
}

#[test]
fn a_push_that_goes_around_undercar_is_stopped_and_told_what_to_do() {
    let place = Place::new();
    place.clone("b");
    let push = |folder: &str, args: &[&str]| {
        let out = place
            .command(folder, "git")
            .arg("push")
            .args(args)
            .output()
            .unwrap();
        (out.status.success(), String::from_utf8(out.stderr).unwrap())
    };
    let new = "HEAD:refs/heads/undercar/rules";
    // Also from inside the notes folder, and before anyone overwrites or deletes.
    for (folder, args, instead) in [
        (
            "b",
            &["origin", "+HEAD:undercar/rules"][..],
            "a person says yes",
        ),
        ("b/notes", &["--force", "origin", new], "a person says yes"),
        ("b", &["origin", "+HEAD:undercar/notes"], "undercar save"),
        (
            "b",
            &["origin", "--delete", "undercar/notes"],
            "undercar save",
        ),
    ] {
        let (good, said) = push(folder, args);
        assert!(!good && said.contains(instead), "{args:?}: {said}");
    }
    // Undercar itself and every other branch get through, and so does a first push.
    place.swap("b", FREE, "cargo", "just");
    assert!(place.good("b", &["save", "Just"]).contains("for everyone"));
    for name in ["HEAD:refs/heads/topic", "HEAD:refs/heads/undercar/logs"] {
        assert!(push("b", &["origin", name]).0, "{name}");
    }

    // A backup elsewhere is no way around it.
    fs::create_dir(place.at("backup.git")).unwrap();
    place.git("backup.git", &["init", "--quiet", "--bare"]);
    place.git("b", &["remote", "add", "backup", "../backup.git"]);
    for name in ["refs/undercar/rules", "refs/undercar/notes"] {
        let to = format!("+{name}:refs/heads/undercar/rules");
        assert!(push("b", &["backup", &to]).0, "{name}");
    }

    // prek renames an earlier hook and runs it.
    let hooks = place.at("b/.git/hooks");
    fs::rename(hooks.join("pre-push"), hooks.join("pre-push.legacy")).unwrap();
    place.write("b", ".git/hooks/pre-push", "#!/bin/sh\n# prek\n");
    place.good("b", &["remove", "--yes"]);
    assert!(!hooks.join("pre-push.legacy").exists() && hooks.join("pre-push").exists());
    // Without a place for the hook the notes still arrive.
    place.clone("c");
    fs::remove_dir_all(place.at("c/.git/hooks")).unwrap();
    place.write("c", ".git/hooks", "");
    place.good("c", &["sync"]);
    // A hook of the person stays.
    place.write("a", ".git/hooks/pre-push", "#!/bin/sh\n# mine\n");
    place.good("a", &["sync"]);
    assert!(place.read("a", ".git/hooks/pre-push").contains("# mine"));
}

#[test]
fn a_machine_can_keep_its_notes_and_still_get_those_of_others() {
    let place = Place::new();
    place.clone("b");
    place.clone("c");
    let there = || {
        let refs = ["for-each-ref", "refs/heads/undercar"];
        place.git("hub.git", &refs)
    };
    place.git("b", &["config", "undercar.sync.notes", "fetch"]);
    let before = there();
    place.swap("b", FREE, "Run cargo.", "Run cargo twice.");
    place.swap("b", RULE, "never leak", "leak a little");
    let text = place.good("b", &["save", "Twice is better"]);
    assert!(
        text.contains("Saved on this machine only")
            && text.contains("The changed rules stay on this machine only"),
        "{text}"
    );
    assert_eq!(there(), before);
    let text = place.good("b", &["sync", "--dry-run"]);
    assert!(
        text.contains("notes: keep on this machine only:\n  00-common/XX-00-03-00-110-001"),
        "{text}"
    );

    // Someone else goes on, and both texts are in the folder.
    let design = "notes/00-common/XX-00-03-00-010-001-plan.md";
    place.swap("c", design, "It should be fast.", "It is fast.");
    place.good("c", &["save", "It is"]);
    let before = there();
    for _ in 0..2 {
        // The rule would keep the notes from moving, so it goes back first.
        place.swap("b", RULE, "leak a little", "never leak");
        let text = place.good("b", &["sync"]);
        assert!(text.contains("Some saved notes stay"), "{text}");
        place.hook("b", "s", "{\"command\":\"ls\"}");
        assert!(place.read("b", design).contains("It is fast."));
        assert!(place.read("b", FREE).contains("twice"));
        place.swap("b", RULE, "never leak", "leak a little");
    }
    assert_eq!(there(), before);

    // Neither the folder nor the clone's settings can lose what was saved.
    fs::remove_dir_all(place.at("b").join("notes")).unwrap();
    place.good("b", &["sync"]);
    assert!(place.read("b", FREE).contains("twice"));

    // Both changed the same line. That can be settled here too.
    place.swap("c", FREE, "Run cargo.", "Run cargo once.");
    place.good("c", &["save", "Once"]);
    let before = there();
    assert!(!place.run("b", &["sync"]).status.success());
    let text = place.says("b", &["save", "Join"]);
    assert!(text.contains("Write one text"), "{text}");
    let both = place.read("b", FREE);
    let start = both.find("<<<<<<<").unwrap();
    let end = both.rfind(">>>>>>>").unwrap();
    let end = end + both[end..].find('\n').unwrap();
    let one = both.replace(&both[start..end], "Run cargo twice.");
    place.write("b", FREE, &one);
    place.good("b", &["save", "Twice after all"]);
    assert_eq!(there(), before);

    // A wrong word sends nothing, and edits are still kept from a command that deletes them.
    place.git("b", &["config", "undercar.sync.notes", "of"]);
    place.swap("b", FREE, "twice", "thrice");
    place.hook("b", "s", "{\"command\":\"git clean -fdx\"}");
    let kept = place.git("b", &["for-each-ref", "refs/undercar/unsaved"]);
    assert_eq!(kept.lines().count(), 2, "{kept}");
    assert!(place.says("b", &["status"]).contains("undercar.sync.notes"));
    place.swap("b", FREE, "thrice", "twice");

    // Once it may send again, nothing is missing.
    place.git("b", &["config", "--unset", "undercar.sync.notes"]);
    place.good("b", &["sync", "notes", "--fetch"]);
    assert_eq!(there(), before);
    assert!(place.good("b", &["sync"]).contains("Shared the notes"));
    place.swap("b", RULE, "never leak", "leak a little");
    place.good("b", &["save", "Allow a little"]);
    assert!(there().contains("undercar/change/XX-00-04-00-220-001"));
}

#[test]
fn status_says_when_the_last_fetch_failed() {
    let place = Place::new();
    place.clone("b");
    let url = place.git("b", &["config", "remote.origin.url"]);
    place.good("b", &["sync", "notes"]);
    assert!(!place.good("b", &["status"]).contains("last fetch failed"));
    place.git("b", &["config", "remote.origin.url", "/nowhere.git"]);
    place.says("b", &["sync", "notes"]);
    let status = place.good("b", &["status"]);
    let line = status.lines().find(|l| l.contains("last fetch failed"));
    let line = line.expect(&status);
    assert!(
        line.contains("/nowhere.git") && line.contains("run undercar sync"),
        "{line}"
    );
    place.git("b", &["config", "remote.origin.url", &url]);
    // Every command that reaches the server settles it, not only sync.
    place.good("b", &["save", "Nothing new"]);
    assert!(!place.good("b", &["status"]).contains("last fetch failed"));
}

#[test]
fn a_repository_can_keep_the_hook_from_fetching_notes() {
    let place = Place::new();
    let config = place.read("a", ".undercar.toml") + "\n[sync]\nnotes = \"off\"\n";
    place.write("a", ".undercar.toml", &config);
    place.commit("a", "No notes by themselves");
    place.git("a", &["push", "--quiet", "origin", "main"]);
    let hub = format!("file://{}", place.at("hub.git").display());
    place.git("", &["clone", "--quiet", &hub, "b"]);
    assert!(
        place
            .good("b", &["sync"])
            .contains("undercar sync notes does")
    );
    let text = place.hook("b", "s", "{\"command\":\"ls\"}");
    assert!(text.contains("undercar sync notes does"), "{text}");
    assert!(!place.at("b").join("notes").exists());
    place.good("b", &["sync", "notes"]);
    assert!(place.read("b", FREE).contains("Run cargo."));

    for wrong in ["notes = true", "repos = \"both\"", "note = \"off\""] {
        let config = config.replace("notes = \"off\"", wrong);
        place.write("b", ".undercar.toml", &config);
        assert!(place.says("b", &["sync"]).contains("sync takes notes"));
    }
}

/// Only the count and the note go in the log, not what the person said.
#[test]
fn saved_corrections_are_logged_once() {
    let place = Place::new();
    place.clone("b");
    let path = "notes/00-common/XX-00-03-00-530-001-build.md";
    let save = |learned: &str| {
        let body = format!("Build first.\n\n**Learned from:**\n\n{learned}");
        let text = note("XX-00-03-00-530-001", 31, "When to build?", &body);
        let text = text.replacen("current\n", "current\nfiles: [src/pump.rs]\n", 1);
        place.write("b", path, &text);
        let mut run = place.command("b", env!("CARGO_BIN_EXE_undercar"));
        run.env("CLAUDE_CODE_SESSION_ID", "s1");
        let out = run.args(["save", "Hunter2"]).output().unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    save("- 2026-12-01, hunter2\n");
    save("- 2026-12-01, hunter3\n");
    save("- 2026-12-01, hunter3\n- 2026-12-02, again\n");
    let csv = place.good("b", &["log", "--csv"]);
    let rows: Vec<_> = csv.lines().filter(|l| l.contains(",lesson,")).collect();
    assert_eq!(rows.len(), 2, "{csv}");
    assert!(rows[1].contains(&format!(",lesson,,{path},2,")), "{csv}");
    assert!(!csv.to_lowercase().contains("hunter"), "{csv}");
    let report = place.good("b", &["log"]);
    assert!(
        report.contains(&format!("- {path}: now 2 times, in s1\n")),
        "{report}"
    );
}

#[test]
fn an_archived_rule_can_be_restored_after_its_approval() {
    let place = Place::new();
    place.clone("b");
    place.clone("c");
    let before = place.read("b", RULE);
    let away = "notes/archive/XX-00-04-00-220-001-limits.md";
    // As a person does on GitHub.
    let merge = |clone: &str, branch: &str| {
        let folder = place.at("merge");
        let _ = fs::remove_dir_all(&folder);
        let hub = format!("file://{}", place.at("hub.git").display());
        place.git(
            "",
            &["clone", "--quiet", "-b", "undercar/rules", &hub, "merge"],
        );
        let from = format!("origin/{branch}");
        place.git(
            "merge",
            &["merge", "--quiet", "--no-ff", "-m", "Merge", &from],
        );
        place.git("merge", &["push", "--quiet", "origin", "undercar/rules"]);
        place.good(clone, &["sync"]);
    };
    let approve = |clone: &str, why: &str| {
        let branch = change(&place.good(clone, &["save", why]));
        merge(clone, &branch);
    };
    place.good("b", &["archive", "XX-00-04-00-220-001"]);
    approve("b", "Not needed");
    assert!(place.read("b", away).contains("status: archived"));
    place.good("b", &["restore", "XX-00-04-00-220-001"]);
    // Neither fetching nor saving takes it away again, also if another rule is approved first,
    // on a branch from before all this.
    let other = note("XX-00-04-00-220-002", 32, "How fast?", "Fast enough.");
    place.write("c", OTHER, &other);
    let branch = change(&place.good("c", &["save", "Speed"]));
    merge("c", &branch);
    assert!(place.good("b", &["sync"]).contains("not approved"));
    assert_eq!(place.read("b", RULE), before);
    assert!(!place.exists("b", away));
    approve("b", "Needed after all");
    assert_eq!(place.read("b", RULE), before);
    assert!(!place.exists("b", away));
    // A clone that missed both keeps up without an edit of its own.
    place.good("c", &["sync"]);
    assert_eq!(place.read("c", RULE), before);
    place.good("b", &["archive", "XX-00-04-00-220-001"]);
    approve("b", "Not needed");
    assert!(!place.good("c", &["sync"]).contains("not approved"));
    assert!(place.read("c", away).contains("status: archived") && !place.exists("c", RULE));
}
