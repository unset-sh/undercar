//! `new`, `move` and `codes` in throwaway repositories.
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const CONFIG: &str = r#"name = "org/repo"
product = "AB"

[systems]
01 = "search"
02 = "old"

[components]
01-01-01 = { name = "Search", holds = "finding things" }
02-01-01 = { name = "Old", holds = "retired things", status = "retired" }
"#;

fn git(dir: &Path, args: &[&str]) -> String {
    let who = ["-c", "user.name=F", "-c", "user.email=f@example.invalid"];
    let out = Command::new("git")
        .current_dir(dir)
        .args(who)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn commit(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "--no-gpg-sign", "-qm", "x"]);
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_undercar"))
        .env("GIT_AUTHOR_NAME", "t")
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = run(dir, args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// The path that `new` printed after the code.
fn new(dir: &Path, args: &[&str]) -> String {
    let out = ok(dir, &[&["new"], args].concat());
    out.trim().split_once(' ').unwrap().1.to_owned()
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    fs::write(dir.path().join(".undercar.toml"), CONFIG).unwrap();
    fs::write(dir.path().join("lib.rs"), "one\ntwo\nthree\n").unwrap();
    ok(dir.path(), &["codes"]);
    commit(dir.path());
    dir
}

#[test]
fn a_new_note_without_files_is_told_that_no_agent_will_see_it() {
    let dir = repo();
    let says = |kind: &str, more: &[&str]| {
        let args = [&["new", "01-01-01", kind, "Why?"], more].concat();
        let out = run(dir.path(), &args);
        assert!(out.status.success());
        String::from_utf8(out.stderr).unwrap()
    };
    assert!(says("concept", &[]).starts_with("It names no file yet."));
    assert_eq!(says("concept", &["--file", "lib.rs"]), "");
    assert_eq!(says("research", &[]), "");
}

#[test]
fn new_fills_the_template_of_its_type() {
    let repo = repo();
    let dir = repo.path();
    let first = new(
        dir,
        &["01-01-01", "design", "How does \"it\" work: part 1?"],
    );
    assert_eq!(
        first,
        "undercar/01-search/AB-01-01-01-040-001-work-part-1.md"
    );
    let text = fs::read_to_string(dir.join(first)).unwrap();
    assert!(text.contains("\nstatus: proposed\nby: "), "{text}");
    assert!(
        text.contains("---\n\n# How does \"it\" work: part 1?\n\n<!-- What will"),
        "{text}"
    );
    assert!(!text.contains("undercar new"), "{text}");

    let place = ["--file", "lib.rs", "--based-on", "AB-01-01-01-040-001"];
    let by = ["--by", "Kim", "--by", "agent"];
    let note = ["01-01-01", "520", "Second"];
    let second = new(dir, &[&note[..], &place, &by].concat());
    let text = fs::read_to_string(dir.join(second)).unwrap();
    let named = new(dir, &[&note[..], &["--name", "Hook stays-quiet"]].concat());
    assert!(named.ends_with("-002-hook-stays-quiet.md"), "{named}");
    let long = [&["new"], &note[..], &["--name", "a b c d e"]].concat();
    assert!(!run(dir, &long).status.success());
    for line in [
        "status: current",
        "by: [\"Kim\",\"agent\"]",
        "files: [\"lib.rs\"]",
        "based_on: [AB-01-01-01-040-001]",
    ] {
        assert!(text.contains(&format!("\n{line}\n")), "{line}: {text}");
    }

    // People change a template by editing its file. What it lacks is added.
    let own = "---\nid:\nstatus: current\ntags: []\n---\n\n#\n\nWhat holds?\n";
    let file = dir.join("undercar/templates/220-invariant.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, own).unwrap();
    let rule = new(dir, &["01-01-01", "invariant", "Always?", "--file", "*.rs"]);
    let text = fs::read_to_string(dir.join(rule)).unwrap();
    assert!(
        text.ends_with("files: [\"*.rs\"]\n---\n\n# Always?\n\nWhat holds?\n"),
        "{text}"
    );
    fs::write(&file, "Nothing").unwrap();
    let out = run(dir, &["new", "01-01-01", "invariant", "Never?"]);
    assert!(!out.status.success());
}

#[test]
fn new_refuses_what_it_cannot_stand_behind() {
    let repo = repo();
    let dir = repo.path();
    for args in [
        &["09-09-09", "design", "T"][..],
        &["02-01-01", "design", "T"],
        &["01-01-01", "poem", "T"],
        &["01-01-01", "design", "?"],
        &[
            "01-01-01",
            "design",
            "T",
            "--based-on",
            "AB-01-01-01-040-009",
        ],
        &["01-01-01", "design", "T", "--file", "gone.rs"],
        &["01-01-01", "design", "T", "--file", "gone/*.rs"],
        &["01-01-01", "design", "T", "--file", "lib.rs#gone"],
    ] {
        let out = run(dir, &[&["new"], args].concat());
        assert!(!out.status.success() && out.stdout.is_empty(), "{args:?}");
    }
    assert!(!dir.join("undercar").exists());
}

#[test]
fn numbers_are_never_reused() {
    let repo = repo();
    let dir = repo.path();
    let note = ["01-01-01", "design", "Topic"];
    let first = new(dir, &note);
    commit(dir);
    fs::remove_file(dir.join(first)).unwrap();
    commit(dir);
    // An uncommitted note in another worktree counts as well.
    let parent = tempfile::tempdir().unwrap();
    let other = parent.path().join("wt");
    git(
        dir,
        &["worktree", "add", "-q", "--detach", other.to_str().unwrap()],
    );
    let there = new(&other, &note);
    let here = new(dir, &note);
    assert!(there.contains("040-002"), "{there}");
    assert!(here.contains("040-003"), "{here}");
}

#[test]
fn move_updates_mentions_and_keeps_history() {
    let repo = repo();
    let dir = repo.path();
    let path = new(dir, &["01-01-01", "design", "Topic"]);
    let old = "AB-01-01-01-040-001";
    let data = format!("undercar/01-search/{old}-results.csv");
    let pinned =
        format!("https://github.com/org/repo/blob/0123456789abcdef/docs/notes/{old}-topic.md");
    fs::write(dir.join(&data), format!("note\n{old}\n")).unwrap();
    let guide = format!("[a]({path}) {old} [old]({pinned}) {old}1 [d]({data})\n");
    fs::write(dir.join("guide.md"), &guide).unwrap();
    commit(dir);

    let report = ok(dir, &["move", old, "00-00-00", "runbook"]);
    let code = "AB-00-00-00-110-001";
    assert!(report.starts_with(&format!("{old} is now {code}\n")));
    assert!(report.contains("in recorded data"), "{report}");
    let moved = |s: &str| s.replace(old, code).replace("01-search", "00-common");
    let expected = format!(
        "[a]({}) {code} [old]({pinned}) {old}1 [d]({})\n",
        moved(&path),
        moved(&data)
    );
    assert_eq!(fs::read_to_string(dir.join("guide.md")).unwrap(), expected);
    let note = fs::read_to_string(dir.join(moved(&path))).unwrap();
    assert!(
        note.contains(&format!("code: {code}\nwas: [{old}]\n")),
        "{note}"
    );
    let csv = fs::read_to_string(dir.join(moved(&data))).unwrap();
    assert_eq!(csv, format!("note\n{old}\n"));
    assert!(!dir.join(path).exists() && !dir.join(data).exists());
    assert!(!run(dir, &["move", old, "00-00-00"]).status.success());

    // Moving on keeps both earlier codes and never hands the first one out again.
    ok(dir, &["move", code, "01-01-01", "design"]);
    let next = "AB-01-01-01-040-002";
    let note = fs::read_to_string(dir.join(format!("undercar/01-search/{next}-topic.md"))).unwrap();
    assert!(note.contains(&format!("was: [{old}, {code}]\n")), "{note}");
}

#[test]
fn commands_change_no_git_state() {
    let repo = repo();
    let dir = repo.path();
    let before = git(dir, &["rev-parse", "HEAD"]) + &git(dir, &["ls-files", "-s"]);
    new(dir, &["01-01-01", "design", "Topic"]);
    ok(dir, &["move", "AB-01-01-01-040-001", "00-00-00"]);
    let after = git(dir, &["rev-parse", "HEAD"]) + &git(dir, &["ls-files", "-s"]);
    assert_eq!(before, after);
}

#[test]
fn move_to_another_system_keeps_every_link_working() {
    let repo = repo();
    let dir = repo.path();
    ok(dir, &["codes", "--write"]);
    let note = new(dir, &["01-01-01", "design", "Topic"]);
    let near = new(dir, &["01-01-01", "design", "Neighbor"]);
    let (old, code) = ("AB-01-01-01-040-001", "AB-00-02-00-040-001");
    let data = note.replace("topic.md", "data.csv");
    fs::write(dir.join(&data), "1\n").unwrap();
    fs::write(dir.join("a b.md"), "x\n").unwrap();
    let file = |path: &str| path.rsplit('/').next().unwrap().to_owned();
    let add = |path: &str, text: String| {
        let all = fs::read_to_string(dir.join(path)).unwrap() + &text;
        fs::write(dir.join(path), all).unwrap();
    };
    add(
        &note,
        format!(
            "[n]({}#x) [d]({}) [r](../../a%20b.md) [c]\n\n[c]: ../CODES.md\n",
            file(&near),
            file(&data)
        ),
    );
    add(
        &near,
        format!("[t]({}) [self]({})\n", file(&note), file(&near)),
    );
    fs::write(
        dir.join("run.sh"),
        format!("read {note} x/{note} {note}.bak\n"),
    )
    .unwrap();
    commit(dir);

    ok(dir, &["move", old, "00-02-00"]);
    let moved = format!("undercar/00-common/{code}-topic.md");
    let text = fs::read_to_string(dir.join(&moved)).unwrap();
    let want = format!(
        "[n](../01-search/{}#x) [d]({code}-data.csv) [r](../../a%20b.md) [c]\n\n[c]: ../CODES.md\n",
        file(&near)
    );
    assert!(text.ends_with(&want), "{text}");
    let text = fs::read_to_string(dir.join(&near)).unwrap();
    let want = format!(
        "[t](../00-common/{code}-topic.md) [self]({})\n",
        file(&near)
    );
    assert!(text.ends_with(&want), "{text}");
    let script = fs::read_to_string(dir.join("run.sh")).unwrap();
    assert!(script.starts_with(&format!("read {moved} ")), "{script}");
    assert!(
        dir.join(format!("undercar/00-common/{code}-data.csv"))
            .exists()
    );
}
