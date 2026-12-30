//! Notes about code that is not merged yet: safe at once, and shown to others with the code.
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output, Stdio},
};

mod template;

const OLD: &str = "notes/00-common/XX-00-00-00-010-001-pump.md";
const CODE: &str = "XX-00-00-00-010-001";

fn note(n: u8, id: u8, text: &str) -> String {
    format!(
        "---\nid: 01a28b06-1b78-7707-8f3c-74f5967f2f{id:02}\ncode: XX-00-00-00-010-{n:03}\ntitle: How does it work {id}?\nby: agent\nstatus: current\n---\n\n# How does it work {id}?\n\n{text}\n\nThe end.\n"
    )
}

/// A server and the clones `a` and `b`, each on a branch of its own name.
struct Place(tempfile::TempDir);

impl Place {
    fn new() -> Self {
        Self(template::copy(|| Self::make().0))
    }

    fn make() -> Self {
        let place = Self(tempfile::tempdir().unwrap());
        fs::create_dir(place.at("hub.git")).unwrap();
        place.git("hub.git", &["init", "--quiet", "--bare", "-b", "main"]);
        fs::create_dir(place.at("a")).unwrap();
        place.git("a", &["init", "--quiet", "-b", "main"]);
        place.git("a", &["remote", "add", "origin", &place.hub()]);
        let settings = "name = \"org/app\"\nproduct = \"XX\"\nnotes = \"notes\"\n";
        place.write("a", ".undercar.toml", settings);
        place.write("a", OLD, &note(1, 1, "It pumps."));
        place.good("a", &["codes", "--write"]);
        place.git("a", &["add", "-A"]);
        place.git("a", &["commit", "--quiet", "-m", "First"]);
        place.good("a", &["branch"]);
        place.git("a", &["add", "-A"]);
        place.git("a", &["commit", "--quiet", "-m", "Notes leave"]);
        let both = ["notes", "rules"].map(|n| format!("refs/undercar/{n}:refs/heads/undercar/{n}"));
        let push = ["push", "--quiet", "origin", "main", &both[0], &both[1]];
        place.git("a", &push);
        place.git("a", &["fetch", "--quiet", "origin"]);
        place.git("a", &["remote", "set-head", "origin", "main"]);
        place.git("a", &["switch", "--quiet", "-c", "a"]);
        place.clone("b");
        place.git("", &["clone", "--quiet", &place.hub(), "m"]);
        place
    }

    fn clone(&self, name: &str) {
        self.git("", &["clone", "--quiet", &self.hub(), name]);
        self.git(name, &["switch", "--quiet", "-c", name]);
        self.good(name, &["sync"]);
    }

    fn hub(&self) -> String {
        self.at("hub.git").to_str().unwrap().to_owned()
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn write(&self, clone: &str, path: &str, text: &str) {
        let path = self.at(clone).join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, clone: &str, path: &str) -> String {
        fs::read_to_string(self.at(clone).join(path)).unwrap()
    }

    fn swap(&self, clone: &str, path: &str, old: &str, new: &str) {
        let text = self.read(clone, path);
        assert!(text.contains(old), "{text}");
        self.write(clone, path, &text.replace(old, new));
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
        let out = git.args(["-c", "commit.gpgsign=false"]).args(args);
        let out = out.output().unwrap();
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {error}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    fn undercar(&self, clone: &str, args: &[&str]) -> Command {
        let mut run = self.command(clone, env!("CARGO_BIN_EXE_undercar"));
        run.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
        run
    }

    fn run(&self, clone: &str, args: &[&str]) -> (bool, String) {
        said(self.undercar(clone, args).output().unwrap())
    }

    fn good(&self, clone: &str, args: &[&str]) -> String {
        let (good, text) = self.run(clone, args);
        assert!(good, "{args:?}: {text}");
        text
    }

    fn bad(&self, clone: &str, args: &[&str]) -> String {
        let (good, text) = self.run(clone, args);
        assert!(!good, "{args:?}: {text}");
        text
    }

    /// A commit of code on the branch of this clone, and a push of it.
    fn code(&self, clone: &str, text: &str) {
        self.write(clone, "src/pump.rs", text);
        self.git(clone, &["add", "src"]);
        self.git(clone, &["commit", "--quiet", "-m", text]);
        self.git(clone, &["push", "--quiet", "origin", clone]);
    }

    /// Merges the branch of this clone, as a server does, and tells the other clone.
    fn merge(&self, clone: &str) {
        self.git("m", &["pull", "--quiet", "--no-rebase", "origin", clone]);
        self.git("m", &["push", "--quiet", "origin", "main"]);
        for clone in ["a", "b"] {
            self.git(clone, &["fetch", "--quiet", "origin"]);
        }
    }

    /// What everyone sees of a note.
    fn shared(&self, path: &str) -> String {
        let path = path.strip_prefix("notes/").unwrap();
        let mut git = self.command("hub.git", "git");
        let out = git.args(["show", &format!("undercar/notes:{path}")]);
        String::from_utf8(out.output().unwrap().stdout).unwrap()
    }

    /// How many texts wait on the server.
    fn waiting(&self) -> usize {
        let all = self.git(
            "hub.git",
            &["ls-tree", "-r", "--name-only", "undercar/notes"],
        );
        all.lines().filter(|l| l.starts_with("waiting/")).count()
    }

    fn clean(&self, clone: &str) {
        let status = self.git(&format!("{clone}/notes"), &["status", "--short"]);
        assert_eq!(status.replace("?? CODES.md", ""), "");
    }
}

fn said(out: Output) -> (bool, String) {
    let text = [out.stdout, out.stderr].concat();
    (out.status.success(), String::from_utf8(text).unwrap())
}

const NEW: &str = "notes/00-common/XX-00-00-00-010-002-valve.md";
const NEW_CODE: &str = "XX-00-00-00-010-002";
const WAITS_NEW: &str = "notes/waiting/b/next-XX-00-00-00-010-002-valve.md.txt";
const WAITS: &str = "notes/waiting/b/next-XX-00-00-00-010-001-pump.md.txt";

/// A note with two places far enough from each other for two edits.
fn long(top: &str, end: &str) -> String {
    note(1, 1, &format!("{top}\n\nOne.\n\nTwo.\n\nThree.\n\n{end}"))
}

#[test]
fn new_texts_take_their_place_once_their_code_is_merged() {
    let place = Place::new();
    place.write("b", OLD, &note(1, 1, "It pumps twice."));
    let text = place.bad("b", &["save", "--wait", "Twice"]);
    assert!(text.contains("Commit the code first"), "{text}");
    place.code("b", "twice");
    place.write("b", NEW, &note(2, 2, "It opens."));
    let text = place.good("b", &["save", "--wait", CODE, "Twice", "Opens"]);
    assert!(text.contains("wait for the code of b"), "{text}");
    assert_eq!(place.waiting(), 2);
    // Everyone sees the notes as they were, and so does this folder. Its agent hears of the text.
    place.good("a", &["sync", "notes"]);
    for clone in ["a", "b"] {
        assert_eq!(place.read(clone, OLD), note(1, 1, "It pumps."));
        assert!(!place.at(clone).join(NEW).exists());
        place.clean(clone);
        let own = place.good(clone, &["read", CODE]).contains(WAITS);
        assert_eq!(own, clone == "b");
        let found = place.run(clone, &["search", "twice opens"]).1;
        assert!(!found.contains("It opens"), "{found}");
        let (_, text) = place.run(clone, &["status"]);
        assert!(
            text.contains("has the code of b: XX-00-00-00-010-001, XX-00-00-00-010-002"),
            "{text}"
        );
    }

    // A second text would push the first one aside. It is a file to edit like any other.
    place.write("b", OLD, &note(1, 1, "It pumps three times."));
    let text = place.bad("b", &["save", "--wait", "Three"]);
    assert!(text.contains(WAITS), "{text}");
    place.write("b", OLD, &note(1, 1, "It pumps."));
    // The new text is about code that nobody else has, so the merge of the first is not enough.
    place.write("b", "src/pump.rs", "three times");
    place.git("b", &["commit", "--quiet", "-am", "Three"]);
    place.swap("b", WAITS, "twice", "three times");
    place.good("b", &["save", "Three"]);
    place.merge("b");
    let text = place.good("a", &["sync", "notes"]);
    assert!(text.contains(NEW_CODE), "{text}");
    assert_eq!(place.shared(OLD), note(1, 1, "It pumps."));

    place.git("b", &["push", "--quiet", "origin", "b"]);
    // Only the server knows of the merge. Whoever syncs hears of it.
    place.git("m", &["pull", "--quiet", "--no-rebase", "origin", "b"]);
    place.git("m", &["push", "--quiet", "origin", "main"]);
    let text = place.good("a", &["sync", "notes"]);
    assert!(text.contains(&format!("Shared {CODE}")), "{text}");
    for clone in ["a", "b"] {
        place.good(clone, &["sync", "notes"]);
        assert_eq!(place.read(clone, OLD), note(1, 1, "It pumps three times."));
        assert_eq!(place.read(clone, NEW), note(2, 2, "It opens."));
        place.clean(clone);
        assert!(!place.run(clone, &["status"]).1.contains("wait"));
    }
    assert_eq!(place.waiting(), 0);
    let why = place.git("hub.git", &["log", "-2", "--format=%B", "undercar/notes"]);
    assert!(why.contains("Three") && why.contains("Opens"), "{why}");
}

#[test]
fn what_others_change_meanwhile_is_joined() {
    let place = Place::new();
    place.write("a", OLD, &long("It pumps.", "It stops."));
    place.good("a", &["save", "Longer"]);
    place.good("b", &["sync", "notes"]);
    place.code("b", "twice");
    place.write("b", OLD, &long("It pumps twice.", "It stops."));
    place.good("b", &["save", "--wait", "Twice"]);
    // Another edit of the note is for everyone at once.
    place.write("b", OLD, &long("It pumps.", "It stops at once."));
    place.good("b", &["save", "At once"]);
    place.good("a", &["sync", "notes"]);
    assert_eq!(place.read("a", OLD), long("It pumps.", "It stops at once."));
    let new = OLD.replace("pump", "engine");
    fs::rename(place.at("a").join(OLD), place.at("a").join(&new)).unwrap();
    place.good("a", &["save", "A better name"]);
    place.merge("b");
    // An edit that nobody saved is not touched.
    place.write("a", &new, &long("It pumps.", "It stops at once. A draft."));
    let _ = place.run("a", &["sync", "notes"]);
    assert!(place.read("a", &new).contains("A draft."));
    assert_eq!(
        place.shared(&new),
        long("It pumps twice.", "It stops at once.")
    );
    assert_eq!((place.shared(OLD).as_str(), place.waiting()), ("", 0));
    place.good("b", &["sync", "notes"]);
    place.clean("b");
    place.good("a", &["save", "A draft"]);
    let both = long("It pumps twice.", "It stops at once. A draft.");
    assert_eq!(place.shared(&new), both);
}

#[test]
fn two_versions_of_a_line_wait_for_an_agent() {
    let place = Place::new();
    place.code("b", "twice");
    place.write("b", OLD, &note(1, 1, "It pumps twice."));
    place.good("b", &["save", "--wait", "Twice"]);
    place.write("a", OLD, &note(1, 1, "It pumps slowly."));
    place.good("a", &["save", "Slowly"]);
    place.merge("b");
    for clone in ["a", "b"] {
        let text = place.bad(clone, &["sync", "notes"]);
        assert!(text.contains("undercar save --merged=b"), "{text}");
        assert_eq!(place.read(clone, OLD), note(1, 1, "It pumps slowly."));
    }
    let text = place.bad("a", &["save", "--merged=b"]);
    assert!(text.contains(WAITS), "{text}");
    let both = place.read("a", WAITS);
    assert!(
        both.contains("twice") && both.contains("slowly") && both.contains("<<<<<<<"),
        "{both}"
    );
    // Nothing left the server until there is one text.
    assert_eq!(place.waiting(), 1);
    assert!(place.bad("a", &["save", "Both"]).contains("two versions"));
    assert!(
        place
            .bad("a", &["save", "--merged=b"])
            .contains("not saved")
    );
    let (head, _) = both.split_once("\n\n").unwrap();
    let one = note(1, 1, "It pumps twice, slowly.");
    place.write("a", WAITS, &format!("{head}\n\n{one}"));
    place.good("a", &["save", "Both"]);
    place.good("a", &["save", "--merged=b"]);
    assert_eq!((place.shared(OLD), place.waiting()), (one, 0));
    let text = place.bad("a", &["save", "--merged=b"]);
    assert!(text.contains("no notes wait for b"), "{text}");
}

#[test]
fn texts_wait_without_the_server_and_beside_other_edits() {
    let place = Place::new();
    place.code("b", "twice");
    place.write(
        "b",
        OLD,
        &note(1, 1, "It pumps twice. See XX-00-00-00-010-002."),
    );
    place.write("b", NEW, &note(2, 2, "A draft."));
    fs::rename(place.at("hub.git"), place.at("away.git")).unwrap();
    let text = place.bad("b", &["save", "--wait", CODE, "Twice"]);
    assert!(text.contains("on this machine only"), "{text}");
    assert_eq!(place.read("b", NEW), note(2, 2, "A draft."));
    place.bad("b", &["save", "--wait", "Valve"]);
    fs::rename(place.at("away.git"), place.at("hub.git")).unwrap();
    // Someone else takes the number, because the server does not know yet that it is taken. Later both machines notice the merge at the same time.
    let seal = NEW.replace("valve", "seal");
    place.write("a", &seal, &note(2, 3, "It seals."));
    place.good("a", &["save", "Seal"]);
    place.good("b", &["sync", "notes"]);
    assert_eq!(place.waiting(), 2);
    place.merge("b");
    std::thread::scope(|scope| {
        for clone in ["a", "b"] {
            let place = &place;
            scope.spawn(move || place.run(clone, &["sync", "notes"]));
        }
    });
    for clone in ["a", "b"] {
        place.good(clone, &["sync", "notes"]);
        let old = note(1, 1, "It pumps twice. See XX-00-00-00-010-003.");
        assert_eq!(place.read(clone, OLD), old);
        assert_eq!(place.read(clone, &seal), note(2, 3, "It seals."));
        let valve = NEW.replace("002", "003");
        assert_eq!(place.read(clone, &valve), note(3, 2, "A draft."));
        place.clean(clone);
    }
    let brought = ["log", "--format=%H", "--grep=^Waited for", "undercar/notes"];
    assert_eq!(place.git("hub.git", &brought).lines().count(), 2);
}

#[test]
fn only_the_newest_text_is_shared() {
    let place = Place::new();
    place.code("b", "twice");
    place.write("b", OLD, &note(1, 1, "It pumps twice."));
    place.good("b", &["save", "--wait", "Twice"]);
    place.good("a", &["sync", "notes"]);
    // b corrects the text, and a does not know it when it looks for merged code.
    place.swap("b", WAITS, "twice", "three times");
    place.good("b", &["save", "Three"]);
    place.merge("b");
    place.good("a", &["sync", "notes"]);
    assert_eq!(place.shared(OLD), note(1, 1, "It pumps three times."));
    place.good("b", &["sync", "notes"]);
    assert_eq!(place.read("b", OLD), place.shared(OLD));
    assert_eq!(place.waiting(), 0);
}

#[test]
fn a_correction_that_was_not_sent_in_time_stays() {
    let place = Place::new();
    place.code("b", "twice");
    place.write("b", OLD, &note(1, 1, "It pumps twice."));
    let text = note(1, 1, "It pumps twice.\n\nIt leaks.");
    place.write("b", OLD, &text);
    place.good("b", &["save", "--wait", "Twice"]);
    place.swap("b", WAITS, "It leaks.\n\nThe end.", "The very end.");
    place.merge("b");
    place.good("a", &["sync", "notes"]);
    assert_eq!(place.waiting(), 0);
    let _ = place.run("b", &["sync", "notes"]);
    assert!(place.read("b", WAITS).contains("very end"));
    let mut text = String::new();
    for _ in 0..3 {
        text += &place.run("b", &["save", "Very"]).1;
        text += &place.run("b", &["sync", "notes"]).1;
    }
    let shared = place.shared(OLD);
    assert!(!shared.contains("leaks"), "{text}");
    assert!(
        shared.contains("twice") && shared.contains("very end"),
        "{text}"
    );
}

#[test]
fn only_a_text_waits_and_a_squash_needs_a_word() {
    let place = Place::new();
    place.git("b", &["switch", "--quiet", "-c", "fix/$(id)"]);
    place.write("b", "src/pump.rs", "twice");
    place.git("b", &["add", "src"]);
    place.git("b", &["commit", "--quiet", "-m", "Twice"]);
    let new = OLD.replace("pump", "engine");
    fs::rename(place.at("b").join(OLD), place.at("b").join(&new)).unwrap();
    let text = place.bad("b", &["save", "--wait", "Engine"]);
    assert!(text.contains("only a text can wait"), "{text}");
    fs::rename(place.at("b").join(&new), place.at("b").join(OLD)).unwrap();
    place.write("b", OLD, &note(1, 1, "It pumps twice."));
    let key = format!("The key is AKIA{}", "A".repeat(16));
    let text = place.bad("b", &["save", "--wait", &key]);
    assert!(text.contains("an AWS key"), "{text}");
    assert_eq!(place.read("b", OLD), note(1, 1, "It pumps twice."));
    place.good("b", &["save", "--wait", "Twice"]);
    let (_, text) = place.run("a", &["sync", "notes"]);
    assert!(!text.contains("$("), "{text}");
    let (_, text) = place.run("a", &["status"]);
    assert!(
        text.contains("--merged with the name of the branch"),
        "{text}"
    );
    let text = place.good("a", &["save", "--merged=fix/$(id)"]);
    assert!(text.contains(&format!("Shared {CODE}")), "{text}");
    assert_eq!(place.read("a", OLD), note(1, 1, "It pumps twice."));
}

#[test]
fn a_new_note_keeps_its_number_while_it_waits() {
    let place = Place::new();
    place.code("b", "valve");
    place.write("b", NEW, &note(2, 2, "It opens."));
    place.good("b", &["save", "--wait", "Opens"]);
    let text = place.bad("b", &["read", NEW_CODE]);
    assert!(text.contains(WAITS_NEW), "{text}");
    // The next one gets the next number, by itself and if somebody chose it by hand.
    let text = place.good("b", &["new", "00-00-00", "010", "What is a seal?"]);
    assert!(text.contains("010-003"), "{text}");
    let seal = NEW.replace("valve", "seal");
    place.good("a", &["sync", "notes"]);
    place.write("a", &seal, &note(2, 3, "It seals."));
    let text = place.good("a", &["save", "Seal"]);
    assert!(text.contains("is now XX-00-00-00-010-003"), "{text}");
    // A broken file would never be found again.
    place.swap("b", WAITS_NEW, "Note: ", "Nte: ");
    let text = place.bad("b", &["save", WAITS_NEW, "Broken"]);
    assert!(text.contains("the first lines"), "{text}");
    place.swap("b", WAITS_NEW, "Nte: ", "Note: ");
    place.merge("b");
    let _ = place.run("b", &["sync", "notes"]);
    assert_eq!(place.shared(NEW), note(2, 2, "It opens."));
}

#[test]
fn a_text_that_nobody_needs_can_be_dropped() {
    let place = Place::new();
    place.code("b", "twice");
    place.write("b", OLD, &note(1, 1, "It pumps twice."));
    place.good("b", &["save", "--wait", "Twice"]);
    // It became a type that needs a yes, so no text can join it any more.
    place.good("a", &["move", CODE, "00-00-00", "040"]);
    place.run("a", &["save", "A design"]);
    place.merge("b");
    let text = place.bad("a", &["sync", "notes"]);
    assert!(text.contains("needs a person's yes"), "{text}");
    let text = place.bad("a", &["save", "--merged=b"]);
    assert!(text.contains(&format!("--drop {WAITS}")), "{text}");
    assert!(place.bad("a", &["save", "--drop=c"]).contains("nothing"));
    let text = place.good("a", &["save", &format!("--drop={WAITS}")]);
    assert!(text.contains("still prints it"), "{text}");
    assert_eq!(place.waiting(), 0);
    let (_, text) = place.run("b", &["sync", "notes"]);
    assert!(!text.contains("waited"), "{text}");
    assert!(!place.at("b").join(WAITS).exists());
}

#[test]
fn a_text_that_was_dropped_and_written_again_is_shared_whole() {
    let place = Place::new();
    place.write("a", OLD, &long("It pumps.", "It stops."));
    place.good("a", &["save", "Longer"]);
    place.good("b", &["sync", "notes"]);
    place.code("b", "leak");
    for _ in 0..2 {
        place.write("b", OLD, &long("It pumps and leaks.", "It stops."));
        place.good("b", &["save", "--wait", "Leak"]);
        place.swap("b", WAITS, "leaks", "leaks a lot");
        let text = place.bad("b", &["save", "--drop=b"]);
        assert!(text.contains("not saved"), "{text}");
        place.swap("b", WAITS, "leaks a lot", "leaks");
        place.good("b", &["save", "--drop=b"]);
    }
    place.write("b", OLD, &long("It pumps and leaks.", "It stops."));
    place.good("b", &["save", "--wait", "Leak"]);
    place.good("a", &["sync", "notes"]);
    place.write("a", OLD, &long("It pumps.", "It stops at once."));
    place.good("a", &["save", "At once"]);
    place.merge("b");
    place.good("a", &["sync", "notes"]);
    let both = long("It pumps and leaks.", "It stops at once.");
    assert_eq!(place.shared(OLD), both);
}

#[test]
fn an_earlier_change_has_to_be_sent_before_a_text_waits() {
    let place = Place::new();
    place.write("a", OLD, &long("It pumps.", "It stops."));
    place.good("a", &["save", "Longer"]);
    place.good("b", &["sync", "notes"]);
    place.code("b", "twice");
    fs::rename(place.at("hub.git"), place.at("away.git")).unwrap();
    place.write("b", OLD, &long("It pumps.", "It stops at once."));
    place.bad("b", &["save", "At once"]);
    let new = long("It pumps twice.", "It stops at once.");
    place.write("b", OLD, &new);
    let text = place.bad("b", &["save", "--wait", "Twice"]);
    assert!(text.contains("only on this machine"), "{text}");
    assert_eq!(place.read("b", OLD), new);
    fs::rename(place.at("away.git"), place.at("hub.git")).unwrap();
    place.swap("a", OLD, "Two.", "Two or three.");
    place.good("a", &["save", "Three"]);
    place.bad("b", &["save", "--wait", "Twice"]);
    assert_eq!(place.read("b", OLD), new);
    // The message says to take it out, and to write it again once the earlier one is there.
    place.swap("b", OLD, "pumps twice", "pumps");
    place.good("b", &["sync", "notes"]);
    place.swap("b", OLD, "pumps", "pumps twice");
    place.good("b", &["save", "--wait", "Twice"]);
    let shared = place.shared(OLD);
    assert!(shared.contains("at once") && shared.contains("Two or three"));
    assert!(!shared.contains("twice"), "{shared}");
    assert_eq!(place.read("b", OLD), shared);
    place.merge("b");
    place.good("a", &["sync", "notes"]);
    assert_eq!(place.shared(OLD), shared.replace("pumps", "pumps twice"));
}

#[test]
fn a_note_that_was_saved_with_its_rewritten_test_is_not_named() {
    let place = Place::new();
    let test = |n: u8| format!("// {CODE}\n#[test]\nfn pumps() {{\n    assert_eq!(1, {n});\n}}\n");
    place.write("b", "tests/pump.rs", &test(1));
    place.git("b", &["add", "tests"]);
    place.code("b", "one");
    place.write("b", "tests/pump.rs", &test(2));
    let named = || {
        let all = [["--since", "HEAD"], ["--review", "--since=HEAD"]].map(|args| {
            let text = place.run("b", &["check", args[0], args[1]]).1;
            text.contains(&format!("{CODE}: "))
        });
        assert_eq!(all[0], all[1], "both say the same");
        all[0]
    };
    assert!(named());
    // Git counts whole seconds.
    std::thread::sleep(std::time::Duration::from_millis(1100));

    place.write("b", OLD, &note(1, 1, "It pumps twice."));
    assert!(!named(), "it is edited here");
    place.good("b", &["save", "--wait", "Twice"]);
    assert_eq!(place.read("b", OLD), note(1, 1, "It pumps."));
    assert!(!named(), "its new text waits");
    place.git("b", &["switch", "--quiet", "--detach"]);
    assert!(!named(), "also without a branch, as in CI");
    place.git("b", &["switch", "--quiet", "b"]);
    place.good("b", &["save", "--drop", CODE]);
    assert!(named());
    place.git("b", &["add", "tests"]);
    place.git("b", &["commit", "--quiet", "-m", "two"]);
    let named = |since: &str| {
        let text = place.good("b", &["check", "--since", since]);
        text.contains(&format!("{CODE}: "))
    };
    let tagged = |text: &str| note(1, 1, text).replace("by:", "tags: [x]\nby:");
    place.write("b", OLD, &tagged("It pumps."));
    place.good("b", &["save", "Tag"]);
    assert!(named("HEAD~1"), "its text is as before");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    place.write("b", OLD, &tagged("It pumps twice."));
    place.good("b", &["save", "Twice"]);
    assert!(!named("HEAD~1"), "it is shared, so both versions have it");

    // The main branch moves on, and the work with it.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    place.git("m", &["commit", "--quiet", "--allow-empty", "-m", "x"]);
    place.git("m", &["push", "--quiet", "origin", "main"]);
    place.git("b", &["fetch", "--quiet", "origin"]);
    place.git(
        "b",
        &["rebase", "--quiet", "HEAD~2", "--onto", "origin/main"],
    );
    assert!(!named("HEAD~1"), "a rebase keeps when the work was written");
}

#[test]
fn a_saved_header_or_file_name_hides_no_rewritten_test() {
    let place = Place::new();
    let test =
        |name: &str, n: u8| format!("#[test]\nfn {name}() {{\n    assert_eq!(1, {n});\n}}\n");
    let of = |name: &str| {
        let guard = format!("checked_by: [\"tests/pump.rs#{name}\"]\nby:");
        note(1, 1, "It pumps.").replace("by:", &guard)
    };
    place.write("b", "tests/pump.rs", &test("one", 1));
    place.git("b", &["add", "tests"]);
    place.code("b", "one");
    place.write("b", OLD, &of("one"));
    place.good("b", &["save", "Its test"]);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    place.code("b", "two");

    place.write("b", "tests/pump.rs", &test("two", 2));
    let named = || {
        let text = place.good("b", &["check", "--since", "HEAD"]);
        text.contains("tests/pump.rs#one\n")
    };
    assert!(named());
    place.write("b", OLD, &of("two"));
    place.good("b", &["save", "--wait", "Its test"]);
    assert!(named(), "the text that waits is the same");
    place.good("b", &["save", "--drop", CODE]);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    fs::remove_file(place.at("b").join(OLD)).unwrap();
    place.write("b", &OLD.replace("pump.md", "pumping.md"), &of("two"));
    place.good("b", &["save", "Its test"]);
    assert!(named(), "the text that is shared is the same");
}
