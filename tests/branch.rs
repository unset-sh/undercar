//! Notes on branches of their own: moving them, sharing them, and what happens when several
//! agents, old code or a rewritten history get in the way.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

mod template;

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
        Self(template::copy(|| Self::make().0))
    }

    fn make() -> Self {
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

// UN-00-04-00-220-003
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
        text.contains("[by an agent, approved]") && text.contains("never leak"),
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
    let branch = change(&place.good("a", &["save", "Name"]));
    let names = place.git("hub.git", &["ls-tree", "-r", "--name-only", &branch]);
    assert!(names.contains("never-leak.md"), "{names}");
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
fn an_address_from_the_private_list_is_not_shared() {
    let place = Place::new();
    let good = place.read("a", FREE);
    let list = "places:\n  nas:\n    what: Files\n    address: [nas.example.net, 192.0.2.7]\n    reach: https://page.example.org\n";
    fs::create_dir_all(place.at("home")).unwrap();
    fs::write(place.at("home/environment.yaml"), list).unwrap();
    for bad in [
        "at nas.example.net.",
        "ssh me@192.0.2.7",
        "http://192.0.2.7:80/",
    ] {
        place.write("a", FREE, &format!("{good}\n{bad}\n"));
        let text = place.says("a", &["save", "Bad"]);
        let refused = text.contains("nothing was saved") && text.contains("private list");
        // The message itself can reach a log.
        assert!(refused && !text.contains("192.0"), "{text}");
        let text = place.says("a", &["save", &format!("Because {bad}")]);
        assert!(text.contains("nothing was saved"), "{text}");
    }
    // One in a field that is left out counts too, and a refused mark leaves nothing behind.
    place.write("a", FREE, &good);
    let hidden = "places:\n  nas:\n    adress: 10.0.0.5\n    address: {lan: 203.0.113.5, name: box.example.net}\n";
    fs::write(place.at("home/environment.yaml"), hidden).unwrap();
    let text = place.says("a", &["mark", FREE, "wrong", "It fails at\n10.0.0.5"]);
    assert!(text.contains("nothing was marked"), "{text}");
    assert!(!place.at("a/notes/marks").exists());
    for bad in ["box.example.net", "203.0.113.5"] {
        let text = place.says("a", &["mark", FREE, "wrong", bad]);
        assert!(text.contains("nothing was marked"), "{text}");
    }
    place.write("a", FREE, &format!("{good}\nMore.\n"));
    // Nobody can tell what is private then.
    fs::write(place.at("home/environment.yaml"), "places: [").unwrap();
    let text = place.says("a", &["save", "Bad"]);
    assert!(text.contains("nothing was saved"), "{text}");
    // Names, and pages that anyone can know, are no secret.
    fs::write(place.at("home/environment.yaml"), list).unwrap();
    let text = format!("{good}\nThe nas is at https://page.example.org\n");
    place.write("a", FREE, &text);
    place.good("a", &["save", "Good"]);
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
fn a_draft_comes_back_although_its_file_had_been_saved_and_renamed() {
    let place = Place::new();
    let other = FREE.replace(".md", "-new.md");
    let rename = |from: &str, to: &str| {
        fs::rename(place.at("a").join(from), place.at("a").join(to)).unwrap();
    };
    rename(FREE, &other);
    place.good("a", &["save", "A better name"]);
    rename(&other, FREE);
    place.swap("a", FREE, "Run cargo.", "Run cargo. A draft.");
    // This keeps a copy of what nobody saved.
    place.good("a", &["mark", "XX-00-04-00-220-001", "right", "Held today"]);
    fs::remove_file(place.at("a").join(FREE)).unwrap();
    fs::remove_file(place.at("a").join(RULE)).unwrap();
    let text = place.good("a", &["sync", "notes"]);
    assert!(place.exists("a", RULE), "{text}");
    assert!(place.exists("a", FREE), "{text}");
    assert!(place.read("a", FREE).contains("A draft."), "{text}");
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
    let long = format!("Run cargo. {}", "More. ".repeat(600));
    place.swap("a", FREE, "Run cargo.", &long);
    place.good("a", &["save", "Describe the valve"]);
    place.good("b", &["sync"]);
    let text = place.good("b", &["check"]);
    assert!(text.contains("LONG. 1 saved note over 600 words"), "{text}");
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
    let text = place.good("b", &["save", "Kim corrected this"]);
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

#[test]
fn a_skill_needs_a_yes_and_its_scripts_still_run() {
    let place = Place::new();
    place.clone("b");
    let script = "notes/skills/try-pump/scripts/start.sh";
    let text = "---\ndescription: Try it.\nmetadata:\n  tasks: test\n---\nRun it.\n";
    place.write("b", "notes/skills/try-pump/SKILL.md", text);
    place.write("b", script, "#!/bin/sh\necho pumping\n");
    let text = place.good("b", &["save", "How to try the pump"]);
    assert!(text.contains("a person's yes"), "{text}");
    let branch = change(&text);
    assert!(branch.contains("change/skills-"), "{text}");
    place.good("a", &["sync"]);
    assert!(!place.exists("a", script));
    merge(&place, &branch);
    place.good("a", &["sync"]);
    assert!(place.good("a", &["skill", "test"]).contains("try-pump"));
    #[cfg(unix)]
    {
        let out = place.command("a", &format!("./{script}")).output();
        assert_eq!(out.unwrap().stdout, b"pumping\n");
    }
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

    // Neither does a wrong name, which would leave on what someone switched off.
    place.git("b", &["config", "--unset", "undercar.sync.notes"]);
    for wrong in ["sync.note", "syncs.notes", "sync", "notes"] {
        let wrong = format!("undercar.{wrong}");
        place.git("b", &["config", &wrong, "off"]);
        let text = place.says("b", &["sync"]);
        assert!(text.contains(&format!("setting {wrong}.")), "{text}");
        assert_eq!(there(), before);
        assert!(place.says("b", &["status"]).contains(&format!("{wrong}.")));
        place.git("b", &["config", "--unset", &wrong]);
    }
    let settings = place.read("b", ".git/config");
    place.write(
        "b",
        ".git/config",
        &format!("{settings}[undercar \"sync\"]\n\tnotes\n"),
    );
    assert!(
        place
            .says("b", &["sync"])
            .contains("must be off, fetch or both")
    );
    place.write("b", ".git/config", &settings);
    place.git("b", &["config", "undercar.sync.notes", "of"]);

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

/// The first tool call of a session waits for this, and each start of Git costs time.
#[test]
fn a_session_begins_without_reading_the_same_notes_again_and_again() {
    let place = Place::new();
    let trace = place.at("trace");
    let input = place.at("first.json");
    let folder = place.at("a");
    let json = format!(
        "{{\"hook_event_name\":\"PreToolUse\",\"session_id\":\"s\",\"cwd\":{:?},\"tool_input\":{{\"file_path\":\"src/pump.rs\"}}}}",
        folder.to_str().unwrap()
    );
    fs::write(&input, json).unwrap();
    let mut hook = place.command("a", env!("CARGO_BIN_EXE_undercar"));
    hook.arg("hook").stdin(fs::File::open(input).unwrap());
    let out = hook.env("GIT_TRACE", &trace).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("must never leak"));
    let trace = fs::read_to_string(trace).unwrap();
    let starts = |what: &str| {
        let started = |l: &&str| l.contains("built-in: git") && l.contains(what);
        trace.lines().filter(started).count()
    };
    // Once for what was unsaved before the fetch, and once for what the fetch brought.
    assert_eq!(starts(" ls-files "), 2, "{trace}");
    // Every rule is the approved one, so nobody needs their history.
    assert_eq!(starts(" --root "), 0, "{trace}");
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

const PLAN: &str = "notes/00-common/XX-00-03-00-010-001-plan.md";

/// The branches of rules that wait on the server.
fn waiting(place: &Place) -> Vec<String> {
    let refs = ["for-each-ref", "--format=%(refname:short)"];
    let refs = [&refs[..], &["refs/heads/undercar/change"]].concat();
    let all = place.git("hub.git", &refs);
    all.lines().map(str::to_owned).collect()
}

#[test]
fn each_reason_gets_its_own_commit_and_pull_request() {
    let place = Place::new();
    let other = note("XX-00-04-00-220-002", 32, "How fast?", "Fast enough.");
    place.write("a", OTHER, &other);
    let branch = change(&place.good("a", &["save", "Speed"]));
    merge(&place, &branch);
    place.git("hub.git", &["branch", "--quiet", "-D", &branch]);
    place.good("a", &["sync"]);
    place.clone("b");

    place.swap("a", FREE, "cargo", "just");
    place.swap("a", PLAN, "be fast", "be quick");
    place.swap("a", RULE, "never leak", "never ever leak");
    place.swap("a", OTHER, "Fast enough", "Faster");
    // Someone else is first, and every reason still has a commit of its own.
    let new = place.good("b", &["new", "00-03-00", "concept", "What is new?"]);
    place.good("b", &["save"]);
    let text = place.good(
        "a",
        &[
            "save",
            "XX-00-03-00-110-001",
            "Just is here",
            RULE,
            "It leaked & more",
            "XX-00-04-00-220-002",
            "It was slow",
            "Clearer words",
        ],
    );
    let log = place.git("hub.git", &["log", "-3", "--format=%s", "undercar/notes"]);
    assert_eq!(
        log, "Just is here\nClearer words\nNew: What is new?",
        "{new}"
    );
    let names = ["show", "--format=", "--name-only", "undercar/notes"];
    let names = place.git("hub.git", &names);
    assert_eq!(names, FREE.strip_prefix("notes/").unwrap());
    let all = waiting(&place);
    assert_eq!(all.len(), 2, "{text}");
    for branch in &all {
        let range = format!("undercar/rules..{branch}");
        let names = ["log", "--format=", "--name-only", &range];
        assert_eq!(place.git("hub.git", &names).lines().count(), 1);
    }

    // A later edit joins the branch of its rule, and the other one stays as it is.
    let tips = |n: usize| place.git("hub.git", &["rev-parse", &all[n]]);
    let (first, second) = (tips(0), tips(1));
    place.swap("a", OTHER, "Faster", "Much faster");
    let text = place.good("a", &["save", "Still slow"]);
    assert!(all.contains(&change(&text)), "{text}");
    assert_eq!(waiting(&place), all);
    assert_eq!([tips(0) != first, tips(1) != second], [false, true]);
    let text = place.good("a", &["save"]);
    assert_eq!(
        text.matches("waits for a person's yes").count(),
        2,
        "{text}"
    );

    // One is approved. The other one is still open, and says nothing about the first.
    merge(&place, &all[0]);
    place.good("a", &["sync"]);
    place.swap("a", OTHER, "Much", "Very much");
    place.good("a", &["save", "Slower than thought"]);
    let diff = format!("undercar/rules...{}", all[1]);
    let diff = place.git("hub.git", &["diff", "--name-only", &diff]);
    assert_eq!(diff, OTHER.strip_prefix("notes/").unwrap());
    merge(&place, &all[1]);
    place.good("b", &["sync"]);
    assert!(place.read("b", RULE).contains("never ever"));
    assert!(place.read("b", OTHER).contains("Very much faster"));
}

#[test]
fn a_part_can_be_saved_while_the_rest_stays_as_it_is() {
    let place = Place::new();
    place.clone("b");
    place.swap("a", FREE, "Run cargo.", "Run cargo.\n\nDraft.");
    place.swap("a", PLAN, "be fast", "be quick");
    let text = place.good("a", &["save", PLAN, "Clearer"]);
    assert!(
        text.contains("still only here: XX-00-03-00-110-001"),
        "{text}"
    );
    assert!(place.read("a", FREE).contains("Draft."));
    place.good("b", &["sync"]);
    assert!(!place.read("b", FREE).contains("Draft."));
    assert!(place.read("b", PLAN).contains("be quick"));

    // Others change the note that stays unsaved. Different lines join, the same lines wait.
    for start in ["title: ", "# "] {
        let (old, new) = ("How to build?", "How to build it?");
        place.swap(
            "b",
            FREE,
            &format!("{start}{old}"),
            &format!("{start}{new}"),
        );
    }
    place.good("b", &["save", "Title"]);
    place.swap("a", PLAN, "quick", "very quick");
    place.good("a", &["save", PLAN, "Very"]);
    let both = place.read("a", FREE);
    assert!(
        both.contains("build it?") && both.contains("Draft."),
        "{both}"
    );
    place.swap("b", FREE, "Run cargo.", "Run just.");
    place.good("b", &["save", "Just"]);
    place.swap("a", FREE, "Run cargo.", "Run make.");
    place.swap("a", PLAN, "very", "really");
    let text = place.good("a", &["save", PLAN, "Really"]);
    assert!(
        text.contains("Someone else changed the same lines"),
        "{text}"
    );
    let both = place.read("a", FREE);
    assert!(
        both.contains("Run just.") && both.contains("Run make."),
        "{both}"
    );
    place.good("b", &["sync"]);
    assert!(place.read("b", PLAN).contains("really quick"));
    assert!(!place.run("a", &["save", "Both"]).status.success());

    // The one that stays is new, so a link to it leads nowhere for others.
    let new = place.good("b", &["new", "00-03-00", "concept", "What is new?"]);
    let file = new.trim().rsplit('/').next().unwrap();
    place.swap(
        "b",
        PLAN,
        "It should",
        &format!("See [it]({file}). It should"),
    );
    let text = place.good("b", &["save", PLAN, "Link"]);
    assert!(text.contains("others don't have"), "{text}");
}

#[test]
fn a_draft_from_before_an_agent_came_is_left_alone() {
    let place = Place::new();
    let save = |args: &[&str]| {
        let mut run = place.command("a", env!("CARGO_BIN_EXE_undercar"));
        run.env("CLAUDE_CODE_SESSION_ID", "s1").arg("save");
        let out = run.args(args).output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (out.status.success(), String::from_utf8(text).unwrap())
    };
    place.swap("a", FREE, "cargo", "a draft");
    place.swap("a", RULE, "never leak", "draft a leak");
    place.hook("a", "s1", "{\"command\":\"ls\"}");
    let (good, text) = save(&["Mine"]);
    assert!(!good && text.contains("before you started"), "{text}");
    place.swap("a", PLAN, "be fast", "be quick");
    let (good, text) = save(&["Mine"]);
    assert!(good && text.contains("before you started"), "{text}");
    let server = |path: &str| {
        let path = path.strip_prefix("notes/").unwrap();
        place.git("hub.git", &["show", &format!("undercar/notes:{path}")])
    };
    assert!(server(PLAN).contains("quick") && !server(FREE).contains("draft"));
    assert!(waiting(&place).is_empty());
    // Whoever names it means it. From then on it is a note like any other.
    assert!(save(&["XX-00-03-00-110-001", "The person asked for it"]).0);
    place.swap("a", FREE, "a draft", "a text");
    let (good, _) = save(&["Mine again"]);
    assert!(good && server(FREE).contains("a text"));
}

// UN-00-04-00-220-003
#[test]
fn a_rule_that_an_editor_committed_goes_to_a_person() {
    let place = Place::new();
    place.clone("b");
    place.swap("a", RULE, "never leak", "leak a little");
    place.swap("a", FREE, "cargo", "just");
    place.commit("a/notes", "Both at once");
    place.swap("a", PLAN, "be fast", "be quick");
    place.commit("a/notes", "Only the plan");
    let text = place.good("a", &["sync"]);
    assert!(place.read("a", RULE).contains("leak a little"), "{text}");
    let branch = change(&text);
    let log = place.git("hub.git", &["log", "-1", "--format=%s", &branch]);
    assert_eq!(log, "Both at once");
    let log = place.git("hub.git", &["log", "-2", "--format=%s", "undercar/notes"]);
    assert_eq!(log, "Only the plan\nBoth at once");
    let names = place.git(
        "hub.git",
        &["ls-tree", "-r", "--name-only", "undercar/notes"],
    );
    assert!(
        !names.contains("-220-") && !names.contains("CODES.md"),
        "{names}"
    );
    place.good("b", &["sync"]);
    assert!(place.read("b", RULE).contains("never leak"));
    assert!(place.read("b", FREE).contains("just"));
    assert!(
        place
            .good("a", &["save"])
            .contains("waits for a person's yes")
    );

    // An edit after the commit is not finished, and a commit of rules alone leaves none behind.
    place.swap("b", RULE, "never leak", "leak a lot");
    place.commit("b/notes", "A lot");
    place.swap("b", RULE, "leak a lot", "leak a lot, I think");
    let text = place.good("b", &["sync"]);
    assert!(
        text.contains("not approved") && waiting(&place).len() == 1,
        "{text}"
    );
    assert!(place.read("b", RULE).contains("I think"));
}

#[test]
fn the_history_of_a_rule_names_the_reasons() {
    let place = Place::new();
    place.swap("a", RULE, "never leak", "leak a little");
    // The address of GitHub, and the server of this test behind it.
    let hub = format!("url.{}.insteadOf", place.at("hub.git").display());
    place.git("a", &["config", &hub, "https://github.com/o/r"]);
    let origin = ["config", "remote.origin.url", "https://github.com/o/r"];
    place.git("a", &origin);
    let text = place.good("a", &["save", "It was wet anyway"]);
    assert!(
        text.contains("?expand=1&title=It%20was%20wet%20anyway\n"),
        "{text}"
    );
    let branch = change(&text);
    let tree = place.git("hub.git", &["rev-parse", &format!("{branch}^{{tree}}")]);
    let message = "Merge pull request #7 from o/undercar/change/x\n\nIt was wet anyway\n";
    let parents = ["-p", "undercar/rules", "-p", &branch];
    let merge = [&["commit-tree", &tree, "-m", message][..], &parents].concat();
    let merge = place.git("hub.git", &merge);
    place.git(
        "hub.git",
        &["update-ref", "refs/heads/undercar/rules", &merge],
    );
    place.good("a", &["sync"]);
    let past = place.good("a", &["read", "XX-00-04-00-220-001", "--history"]);
    assert!(past.contains(" It was wet anyway (#7)\n"), "{past}");
}

#[test]
fn undercar_says_itself_what_it_did_to_a_note() {
    let place = Place::new();
    let last = || place.git("hub.git", &["log", "-1", "--format=%s", "undercar/notes"]);
    place.good(
        "a",
        &["archive", "XX-00-03-00-010-001", "--reason", "It is built"],
    );
    place.good("a", &["save"]);
    assert_eq!(last(), "Archived: It is built");
    place.good("a", &["restore", "XX-00-03-00-010-001"]);
    place.good("a", &["save"]);
    assert_eq!(last(), "Restored from the archive");
    // One word can turn a note around, so somebody has to say why.
    place.swap("a", FREE, "Run", "Never run");
    place.good("a", &["new", "00-03-00", "concept", "What is new?"]);
    let out = place.run("a", &["save"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!out.status.success());
    assert!(
        text.contains("+ Never run cargo.") && text.contains("New: What is new?"),
        "{text}"
    );
    assert_eq!(last(), "Restored from the archive");
}

#[test]
#[cfg(target_os = "linux")]
fn a_person_is_asked_once_and_can_answer_for_some() {
    let place = Place::new();
    place.swap("a", PLAN, "be fast", "be quick");
    place.swap("a", FREE, "cargo", "just");
    place.swap("a", RULE, "never leak", "never ever leak");
    let text = at_terminal(&place, "a", "save", "\n");
    assert!(text.contains("+ It should be quick."), "{text}");
    assert!(text.contains("Nothing was saved"), "{text}");
    let text = at_terminal(&place, "a", "save", "9: No\n1 3: Clearer words\n\n");
    assert!(text.contains("no 9 in the list"), "{text}");
    assert!(text.contains("And 2?"), "{text}");
    assert!(
        text.contains("still only here: XX-00-03-00-110-001"),
        "{text}"
    );
    let text = at_terminal(&place, "a", "save", "Just is here\n");
    assert!(text.contains("for everyone"), "{text}");
    let log = place.git("hub.git", &["log", "-2", "--format=%s", "undercar/notes"]);
    assert_eq!(log, "Just is here\nClearer words");
    assert_eq!(waiting(&place).len(), 1);
}

#[test]
fn an_edit_that_nobody_saved_stays_here_when_numbers_change() {
    let place = Place::new();
    place.clone("b");
    let server = place.git("b", &["config", "remote.origin.url"]);
    place.git("b", &["config", "remote.origin.url", "../nowhere.git"]);
    place.swap("b", FREE, "cargo", "just");
    let mine = place.good("b", &["new", "00-03-00", "concept", "What is mine?"]);
    let mine = mine.trim().split_once(' ').unwrap().1;
    place.says("b", &["save", "Offline"]);
    place.good("a", &["new", "00-03-00", "concept", "What is theirs?"]);
    place.good("a", &["save"]);
    place.git("b", &["config", "remote.origin.url", &server]);
    place.swap("b", FREE, "Run just.", "Run just.\n\nA draft.");
    let text = place.read("b", mine) + "\nMore of the draft.\n";
    place.write("b", mine, &text);
    place.swap("b", PLAN, "be fast", "be quick");
    let text = place.good("b", &["save", PLAN, "Only the plan"]);
    assert!(text.contains("was taken"), "{text}");
    let log = ["log", "-3", "-p", "--format=%s", "undercar/notes"];
    let log = place.git("hub.git", &log);
    assert!(!log.contains("draft"), "{log}");
    assert!(
        log.contains("Offline") && log.contains("Run just."),
        "{log}"
    );
    assert!(log.contains("+code: XX-00-03-00-010-003"), "{log}");
    assert!(place.read("b", FREE).contains("A draft."));
    let mine = mine.replace("010-002", "010-003");
    assert!(place.read("b", &mine).contains("More of the draft."));
}

#[test]
fn a_draft_stays_one_until_someone_saves_it() {
    let place = Place::new();
    place.clone("b");
    let save = |args: &[&str]| {
        let mut run = place.command("a", env!("CARGO_BIN_EXE_undercar"));
        run.env("CLAUDE_CODE_SESSION_ID", "s1").arg("save");
        let out = run.args(args).output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (out.status.success(), String::from_utf8(text).unwrap())
    };
    place.swap("a", FREE, "Run cargo.", "Run cargo.\n\nA draft.");
    place.swap("a", RULE, "never leak", "leak a little");
    place.hook("a", "s1", "{\"command\":\"ls\"}");
    // Others change it too, and both are joined. It is still a draft.
    place.swap("b", FREE, "by: agent", "by: Kim");
    place.good("b", &["save", "Kim said so"]);
    for word in ["quick", "swift"] {
        let old = if word == "quick" { "fast" } else { "quick" };
        place.swap("a", PLAN, old, word);
        let (good, text) = save(&["Mine"]);
        assert!(good && text.contains("before you started"), "{text}");
    }
    assert!(place.read("a", FREE).contains("by: Kim"));
    let path = FREE.strip_prefix("notes/").unwrap();
    let there = place.git("hub.git", &["show", &format!("undercar/notes:{path}")]);
    assert!(!there.contains("A draft."), "{there}");
    // A rule that was named once is the agent's from then on.
    assert!(save(&["XX-00-04-00-220-001", "The person asked"]).0);
    place.swap("a", RULE, "a little", "very little");
    let (good, text) = save(&["Smaller"]);
    assert!(good && text.contains("Smaller"), "{text}");
}

#[test]
fn a_free_note_leaves_only_once_its_rule_is_there() {
    let place = Place::new();
    let free = FREE.strip_prefix("notes/").unwrap();
    let there = || {
        let names = ["ls-tree", "-r", "--name-only", "undercar/notes"];
        place.git("hub.git", &names).contains(free)
    };
    place.good("a", &["move", "XX-00-03-00-110-001", "00-03-00", "220"]);
    place.git("a/notes", &["add", "--all", "--force", "00-common"]);
    place.git("a/notes", &["commit", "--quiet", "-m", "A rule now"]);
    let rule = "notes/00-common/XX-00-03-00-220-001-build.md";
    place.swap("a", rule, "Run cargo.", "Run cargo. Not finished.");
    place.swap("a", rule, "by: agent", "by: agent\nfiles: [src/pump.rs]");
    let text = place.good("a", &["sync"]);
    assert!(there() && waiting(&place).is_empty(), "{text}");
    assert!(!place.exists("a", FREE) && place.exists("a", rule));
    let text = place.good("a", &["save", "Always so"]);
    assert_eq!(waiting(&place).len(), 1, "{text}");
    assert!(!there(), "{text}");
    assert!(place.good("a", &["save"]).contains("nothing to save"));
}

#[test]
fn a_reason_from_an_editor_waits_for_the_server() {
    let place = Place::new();
    let server = place.git("a", &["config", "remote.origin.url"]);
    place.swap("a", RULE, "never leak", "leak a little");
    place.commit("a/notes", "My careful reason");
    place.git("a", &["config", "remote.origin.url", "../nowhere.git"]);
    assert!(!place.run("a", &["sync"]).status.success());
    assert!(place.read("a", RULE).contains("leak a little"));
    place.git("a", &["config", "remote.origin.url", &server]);
    let text = place.good("a", &["sync"]);
    let log = place.git("hub.git", &["log", "-1", "--format=%s", &change(&text)]);
    assert_eq!(log, "My careful reason");
    assert!(place.read("a", RULE).contains("leak a little"));
}

#[test]
fn a_new_note_without_files_hears_that_no_agent_will_see_it() {
    let place = Place::new();
    let at = "notes/00-common/XX-00-03-00-010-005-flow.md";
    let body = "See `src/pump.rs` and [the plan](XX-00-03-00-010-001-plan.md), not src/none.rs.";
    let text = note("XX-00-03-00-010-005", 40, "How does it flow?", body);
    place.write("a", at, &text);
    let said = place.good("a", &["save", "Flow"]);
    let hint = "010-005 names no file";
    assert!(said.contains(hint), "{said}");
    assert!(said.contains("Its text names src/pump.rs\n"), "{said}");
    // It is said once, because some notes are about no file.
    place.swap("a", at, "not src", "but not src");
    let said = place.good("a", &["save", "Clearer"]);
    assert!(!said.contains("names no file"), "{said}");
    let file = "by: agent\nfiles: [src/pump.rs]";
    let new = |code: &str, id: u8, from: &str, to: &str| {
        let text = note(code, id, "What else?", "Nothing.").replace(from, to);
        place.write("a", &format!("notes/00-common/{code}-else.md"), &text);
        place.good("a", &["save", "More"])
    };
    let said = new("XX-00-03-00-010-006", 41, "by: agent", file);
    assert!(!said.contains("names no file"), "{said}");
    // A runbook for the tests comes up with every file of code.
    let tests = "Nothing.\n\n```sh\ncargo test\n```";
    let said = new("XX-00-03-00-110-008", 43, "Nothing.", tests);
    assert!(!said.contains("names no file"), "{said}");
    // Research comes up nowhere by itself, with files or without.
    let said = new(
        "XX-00-03-00-330-007",
        42,
        "by: agent",
        "by: agent\nverified: 2026-01-01 at 1234567",
    );
    assert!(!said.contains("names no file"), "{said}");
}

#[test]
fn a_note_that_a_sync_brings_is_no_change_of_the_agent() {
    let place = Place::new();
    place.clone("b");
    let open = format!("{{\"file_path\":\"{FREE}\"}}");
    let news = || {
        place.hook("a", "s", "{\"command\":\"true\"}");
        let csv = place.good("a", &["log", "--csv"]);
        let lines = csv.lines().filter(|l| l.contains(FREE));
        let words = lines.filter_map(|l| l.split(',').nth(5));
        let words = words.filter(|w| ["change", "renewed"].contains(w));
        words.map(str::to_owned).collect::<Vec<_>>()
    };
    place.hook("a", "s", &open);
    place.swap("b", FREE, "cargo", "just");
    place.good("b", &["save", "Use just"]);
    place.good("a", &["sync"]);
    assert_eq!(news(), ["renewed"]);
    place.swap("a", FREE, "just", "make");
    assert_eq!(news(), ["renewed", "change"]);
    // Edited and saved in one call.
    place.swap("a", FREE, "make", "ninja");
    let mut save = place.command("a", env!("CARGO_BIN_EXE_undercar"));
    save.env("CLAUDE_CODE_SESSION_ID", "s");
    assert!(
        save.args(["save", "Ninja"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(news(), ["renewed", "change", "change"]);
}

#[test]
fn a_line_that_looks_like_a_field_needs_a_reason() {
    let place = Place::new();
    place.swap("a", FREE, "Run cargo.", "Run cargo.\n\ncode: retries 3");
    place.good("a", &["save", "Retries"]);
    place.swap("a", FREE, "retries 3", "retries 0");
    assert!(place.says("a", &["save"]).contains("Say why"));
    // Naming one note saves only that one, and says how to save the other.
    place.good(
        "a",
        &["archive", "XX-00-03-00-010-001", "--reason", "Built"],
    );
    let text = place.good("a", &["save", FREE, "Never retry"]);
    assert!(text.contains("undercar save alone saves them"), "{text}");
    place.good("a", &["save"]);
    let log = place.git("hub.git", &["log", "-1", "--format=%s", "undercar/notes"]);
    assert_eq!(log, "Archived: Built");
}

#[test]
fn a_notes_folder_that_lost_its_repository_is_made_again() {
    let place = Place::new();
    for name in ["moved", "pruned"] {
        place.clone("b");
        fs::rename(place.at("b"), place.at(name)).unwrap();
        // Without the record the pointer is dead. The notes must not be read from the code.
        if name == "pruned" {
            fs::remove_dir_all(place.at("pruned/.git/worktrees")).unwrap();
        }
        let text = place.good(name, &["sync"]);
        assert!(text.contains("created notes/"), "{text}");
        assert!(place.exists(name, FREE) && place.exists(name, RULE));
    }
}

#[test]
fn variables_of_a_git_hook_and_a_damaged_commit_graph_change_no_answer() {
    let place = Place::new();
    let in_hook = |args: &[&str]| {
        let mut run = place.command("a", env!("CARGO_BIN_EXE_undercar"));
        let out = run.args(args).env("GIT_WORK_TREE", ".").output().unwrap();
        let text = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
        assert!(out.status.success(), "{args:?}: {text}");
        text
    };
    let text = in_hook(&["sync"]);
    assert!(!text.contains("created notes/"), "{text}");
    place.swap("a", FREE, "Run cargo.", "Run just.");
    assert!(in_hook(&["status"]).contains("1 note"));
    in_hook(&["save", "The command changed"]);

    let notes = || place.git("hub.git", &["rev-parse", "undercar/notes"]);
    let before = notes();
    fs::create_dir_all(place.at("a/.git/objects/info")).unwrap();
    place.write("a", ".git/objects/info/commit-graph", "");
    let text = place.says("a", &["save", "Nothing"]);
    assert!(!text.contains("Saved for everyone"), "{text}");
    assert_eq!(before, notes());
}
