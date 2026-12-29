//! Each rule that stops a merge must notice when it is broken.
//! This file holds one test because it changes the process's directory.
use std::{fs, process::Command};
use undercar::{checkout::Checkout, links::Index, report, snapshot::Snapshot};

const ID: &str = "01a28b06-1b78-7707-8f3c-74f5967f2faa";

#[test]
fn every_broken_rule_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    let init = Command::new("git").args(["init", "-q"]).status().unwrap();
    assert!(init.success());
    let first =
        "-c user.name=F -c user.email=f@example.invalid commit --no-gpg-sign -q --allow-empty -m x";
    let first = Command::new("git").args(first.split(' ')).status().unwrap();
    assert!(first.success());
    fs::write(".undercar.toml", "name = \"org/repo\"\nproduct = \"AB\"\n").unwrap();
    fs::create_dir_all("undercar/00-common").unwrap();
    let note = |id: &str, code: &str, extra: &str| {
        format!(
            "---\nid: {id}\ncode: {code}\ntitle: T\nby: agent\nstatus: current\n{extra}---\n\n# T\n"
        )
    };
    let good = "AB-00-00-00-040-001";
    let path = format!("undercar/00-common/{good}-a.md");
    fs::write(&path, note(ID, good, "")).unwrap();
    fs::write(
        "space here.md",
        "[a](undercar/CODES.md#x) [b](space%20here.md)\n",
    )
    .unwrap();
    let problems = || {
        let files = Snapshot::worktree().unwrap();
        report::problems(&files, &Index::build(&files))
    };
    assert_eq!(problems().len(), 2, "the missing list and the link to it");
    Checkout::open().unwrap().write_codes().unwrap();
    assert_eq!(problems(), Vec::<String>::new());

    fs::create_dir("undercar/archive").unwrap();
    let id2 = ID.replace("faa", "fab");
    let new = "AB-00-00-00-040-002";
    let other = format!("undercar/00-common/{new}-b.md");
    for (file, text, message) in [
        (&other, note(ID, new, ""), "same id as"),
        (&other, note(&id2, good, ""), "same code as"),
        (&other, note(&id2, "AB-00-00-00-040-003", ""), "file name"),
        (
            &other,
            note(&id2, new, "").replace("current", "done"),
            "status must",
        ),
        (
            &other,
            note(&id2, new, "based_on: [AB-00-00-00-040-009]\n"),
            "does not exist",
        ),
        (
            &other,
            note(&id2, new, "files: [gone.rs]\n"),
            "files has gone.rs, which is no file",
        ),
        (
            &other,
            note(&id2, new, "checked_by: [\"undercar/CODES.md#gone\"]\n"),
            "no single function",
        ),
        (
            &other,
            note(&id2, new, "").replace("by: agent\n", ""),
            "by is empty",
        ),
        (&other, "no header".into(), "front matter"),
        (
            &other,
            note(&id2, new, "") + "[x](gone.md)\n",
            "leads nowhere",
        ),
        (
            &"undercar/00-common/XX-00-00-00-040-001.md".into(),
            note(&id2, "XX-00-00-00-040-001", ""),
            "start with AB",
        ),
        (
            &format!("undercar/{new}-b.md"),
            note(&id2, new, ""),
            "belongs in undercar/00-common",
        ),
        (
            &format!("undercar/archive/{new}-b.md"),
            note(&id2, new, ""),
            "belongs in undercar/00-common",
        ),
        (&"undercar/CODES.md".into(), "old".into(), "out of date"),
    ] {
        let before = fs::read(file).ok();
        fs::write(file, text).unwrap();
        let found = problems();
        assert!(
            found.iter().any(|p| p.contains(message)),
            "{message}: {found:?}"
        );
        match before {
            Some(bytes) => fs::write(file, bytes).unwrap(),
            None => fs::remove_file(file).unwrap(),
        }
    }
    assert_eq!(problems(), Vec::<String>::new());

    // A note that nobody can read must not pass for one that is fine.
    fs::write(&other, b"---\ncode: caf\xe9\n---\n").unwrap();
    assert!(problems()[0].ends_with("is not UTF-8, so no agent sees it"));
    fs::remove_file(&other).unwrap();

    // A misspelled setting does nothing, so it has to be said.
    let settings = fs::read_to_string(".undercar.toml").unwrap();
    let wrong = "aprove = []\n[synk]\nlogs = \"off\"\n[systems]\n01 = \"x\"\n[components]\n01-01-01 = { name = \"a\", holds = \"b\", stauts = \"retired\" }\n[tools]\ncheks = [\"make\"]\n";
    fs::write(".undercar.toml", settings + wrong).unwrap();
    let found = problems();
    for name in [
        "aprove",
        "synk",
        "components.01-01-01.stauts",
        "tools.cheks",
    ] {
        let start = format!(".undercar.toml: {name} is no setting");
        assert!(found.iter().any(|p| p.starts_with(&start)), "{found:?}");
    }
}
