//! Links in both directions, what their labels mean, and what `repin` may change.
use proptest::prelude::*;
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    process::{Command, Output},
};
use undercar::links::{Index, Lines, Origin, Pinned, Source, Target, Trust, extract};

const THEN: &str = "1111111111111111111111111111111111111111";

/// Two versions of a few files. `backwards` lists them in the opposite order.
struct Memory {
    then: BTreeMap<String, String>,
    now: BTreeMap<String, String>,
    backwards: bool,
}

impl Source for Memory {
    fn name(&self) -> &str {
        "org/repo"
    }
    fn texts(&self) -> Box<dyn Iterator<Item = (&str, &str)> + '_> {
        let all = self.now.iter().map(|(p, t)| (p.as_str(), t.as_str()));
        match self.backwards {
            true => Box::new(all.rev()),
            false => Box::new(all),
        }
    }
    fn text(&self, path: &str) -> Option<&str> {
        self.now.get(path).map(String::as_str)
    }
    fn exists(&self, path: &str) -> bool {
        self.now.contains_key(path)
    }
    fn pinned(&self, commit: &str, path: &str) -> Pinned {
        assert_eq!(commit, THEN);
        let text = self.then.get(path);
        text.map_or(Pinned::NoFile, |t| Pinned::Text(t.as_str().into()))
    }
}

const NAMES: [&str; 3] = ["a.rs", "b.rs", "c d.rs"];

type Cite = (usize, usize, usize);

/// Few distinct lines, so that repeats and lookalikes are common.
fn file() -> impl Strategy<Value = Vec<&'static str>> {
    prop::collection::vec(
        prop::sample::select(vec!["first line", "second line", "third line", "}", ""]),
        1..9,
    )
}

fn text(lines: &[&str]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// Two versions of the files, the second made from the first by moving, adding and deleting.
fn versions() -> impl Strategy<Value = (Vec<Vec<&'static str>>, Vec<Option<Vec<&'static str>>>)> {
    let then = prop::collection::vec(file(), 3);
    then.prop_flat_map(|then| {
        let edited = then.clone().into_iter().map(|old| {
            let added = (file(), file()).prop_map({
                let old = old.clone();
                move |(above, below)| Some([above, old.clone(), below].concat())
            });
            prop_oneof![
                2 => Just(Some(old)),
                3 => added,
                2 => file().prop_map(Some),
                1 => Just(None),
            ]
        });
        (Just(then), edited.collect::<Vec<_>>())
    })
}

fn cites() -> impl Strategy<Value = Vec<Cite>> {
    prop::collection::vec((0..3usize, 1..9usize, 0..4usize), 1..6)
}

/// Keeps a citation inside the old file.
fn fit(then: &[Vec<&str>], (file, start, more): Cite) -> (usize, Lines) {
    let long = then[file].len();
    let start = (start - 1) % long + 1;
    (file, (start, (start + more).min(long)))
}

/// The definition of each label, written as plainly as possible.
fn expected(
    then: &[Vec<&str>],
    now: &[Option<Vec<&str>>],
    file: usize,
    (a, b): Lines,
) -> (Trust, Option<(usize, Lines)>) {
    let want = &then[file][a - 1..b];
    let find = |i: usize| -> Vec<(usize, Lines)> {
        let Some(have) = &now[i] else { return vec![] };
        let starts = 0..have.len();
        let hits = starts.filter(|s| have[*s..].starts_with(want));
        hits.map(|s| (i, (s + 1, s + want.len()))).collect()
    };
    let here = find(file);
    if here.contains(&(file, (a, b))) {
        return (Trust::Exact, Some((file, (a, b))));
    }
    // Brackets and empty lines are too common to be recognized in another file.
    let clear = want.iter().any(|line| line.contains("line"));
    let others = (0..3).filter(|i| *i != file && clear);
    let elsewhere: Vec<_> = others.flat_map(find).collect();
    match (&here[..], &elsewhere[..], &now[file]) {
        ([only], _, _) | ([], [only], _) => (Trust::Moved, Some(*only)),
        (_, _, Some(_)) => (Trust::Changed, None),
        _ => (Trust::Gone, None),
    }
}

fn url(commit: &str, file: usize, (a, b): Lines) -> String {
    let path = NAMES[file].replace(' ', "%20");
    let end = if a == b {
        String::new()
    } else {
        format!("-L{b}")
    };
    format!("https://github.com/org/repo/blob/{commit}/{path}#L{a}{end}")
}

/// A link that repeats the place in its words, as notes often do.
fn sentence(commit: &str, file: usize, lines: Lines) -> String {
    let (a, b) = lines;
    let end = if a == b {
        String::new()
    } else {
        format!("-{b}")
    };
    let url = url(commit, file, lines);
    format!("[{}:{a}{end}]({url}), as before", NAMES[file])
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, failure_persistence: None, ..Default::default() })]

    #[test]
    fn labels_say_where_the_same_text_is((then, now) in versions(), cites in cites()) {
        let cites: Vec<_> = cites.into_iter().map(|c| fit(&then, c)).collect();
        let note: String = cites.iter().map(|(f, l)| format!("[s]({})\n", url(THEN, *f, *l))).collect();
        let files = |v: Vec<(usize, String)>| -> BTreeMap<String, String> {
            v.into_iter().map(|(i, t)| (NAMES[i].to_owned(), t)).collect()
        };
        let mut source = Memory {
            then: files(then.iter().map(|t| text(t)).enumerate().collect()),
            now: files(now.iter().enumerate().filter_map(|(i, t)| Some((i, text(t.as_ref()?)))).collect()),
            backwards: false,
        };
        source.now.insert("note.md".into(), note);
        let index = Index::build(&source);
        prop_assert_eq!(index.links.len(), cites.len());
        for (link, (file, lines)) in index.links.iter().zip(&cites) {
            let (trust, place) = expected(&then, &now, *file, *lines);
            prop_assert_eq!(link.trust, trust);
            let found = link.lines.map(|l| (link.to.as_str(), l));
            prop_assert_eq!(found, place.map(|(f, l)| (NAMES[f], l)));
            // Seen from the other end it is the same link.
            prop_assert!(index.to(&link.to).any(|l| l == link));
            prop_assert!(index.from("note.md").any(|l| l == link));
        }
        source.backwards = true;
        prop_assert_eq!(Index::build(&source).links, index.links);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let who = ["-c", "user.name=F", "-c", "user.email=f@example.invalid"];
    let out = Command::new("git")
        .current_dir(dir)
        .args(who)
        .args(args)
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{error}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn commit(dir: &Path) -> String {
    git(dir, &["add", "-A"]);
    let args = ["commit", "--no-gpg-sign", "--allow-empty", "-qm", "x"];
    git(dir, &args);
    git(dir, &["rev-parse", "HEAD"])
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_undercar"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = run(dir, args);
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?}: {error}");
    String::from_utf8(out.stdout).unwrap()
}

/// A repository without any Undercar file, called `org/repo` by its remote.
fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    let remote = ["remote", "add", "origin", "git@github.com:org/repo.git"];
    git(dir.path(), &remote);
    dir
}

const HEADER: &str = "id: 01a28b06-1b78-7707-8f3c-74f5967f2faa\ncode: AB-00-00-00-040-001\ntitle: T\nby: agent\nstatus: current\n";

proptest! {
    // Each case starts Git and Undercar about ten times.
    #![proptest_config(ProptestConfig { cases: 24, failure_persistence: None, ..Default::default() })]

    #[test]
    fn repin_changes_moved_citations_and_nothing_else(
        (then, now) in versions(), header in cites(), body in cites()
    ) {
        let repo = repo();
        let dir = repo.path();
        for (name, lines) in NAMES.iter().zip(&then) {
            fs::write(dir.join(name), text(lines)).unwrap();
        }
        let old = commit(dir);
        for (name, lines) in NAMES.iter().zip(&now) {
            match lines {
                Some(lines) => fs::write(dir.join(name), text(lines)).unwrap(),
                None => fs::remove_file(dir.join(name)).unwrap(),
            }
        }
        let header: Vec<_> = header.into_iter().map(|c| fit(&then, c)).collect();
        let body: Vec<_> = body.into_iter().map(|c| fit(&then, c)).collect();
        let mut note = format!("---\n{HEADER}code_refs:\n");
        for (i, (file, (a, b))) in header.iter().enumerate() {
            note += &format!(
                "  - id: S{i}\n    repository: org/repo\n    revision: \"{old}\"\n    path: {}\n    lines: [{a}, {b}]\n",
                NAMES[*file]
            );
        }
        note += "sources:\n";
        for (i, (file, lines)) in body.iter().enumerate() {
            note += &format!("  - id: W{i}\n    url: \"{}\"\n    revision: \"{old}\"\n", url(&old, *file, *lines));
        }
        note += "---\n\n";
        for (file, lines) in &body {
            note += &(sentence(&old, *file, *lines) + "

");
        }
        fs::write(dir.join("note.md"), &note).unwrap();
        let new = commit(dir);

        let report = ok(dir, &["repin"]);
        prop_assert!(!report.contains("left"), "{}", report);
        let after = fs::read_to_string(dir.join("note.md")).unwrap();
        prop_assert_eq!(git(dir, &["status", "--porcelain"]).lines().count(), usize::from(after != note));
        let (found, readable) = extract("note.md", &after);
        prop_assert!(readable);
        let mut found = found.into_iter();
        let mut wanted = Vec::new();
        for (origin, cites) in [(Origin::Header, &header), (Origin::Header, &body), (Origin::Text, &body)] {
            for (file, lines) in cites {
                let (commit, file, lines) = match expected(&then, &now, *file, *lines) {
                    (Trust::Moved, Some((file, lines))) => (&new, file, lines),
                    _ => (&old, *file, *lines),
                };
                let Some(Target::Pin(pin)) = found.next().map(|r| r.target) else { panic!() };
                prop_assert_eq!((&pin.commit, &*pin.path, pin.lines), (commit, NAMES[file], Some(lines)));
                if origin == Origin::Text {
                    wanted.push(sentence(commit, file, lines));
                }
            }
        }
        // The words of a link follow it, and every `revision` agrees with its `url`.
        let words: Vec<_> = after.lines().filter(|l| l.starts_with('[')).collect();
        prop_assert_eq!(words, wanted);
        let mut lines = after.lines().peekable();
        while let Some(line) = lines.next() {
            if line.starts_with("    url:") {
                let commit = lines.peek().unwrap().trim_start_matches("    revision: ").trim_matches('"');
                prop_assert!(line.contains(commit));
            }
        }
        let again = ok(dir, &["repin"]);
        prop_assert!(again.contains("\n0 citations updated"), "{}", again);
        prop_assert!(!ok(dir, &["check"]).contains("MOVED"));
    }
}

/// The review counted these by hand and by a separate script before this code existed.
#[test]
fn the_measured_commit_gives_the_measured_labels() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = run(dir, &["check", "--at", "40075e7"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("\nCHANGED (13)."), "{text}");
    assert!(text.contains("\nMOVED (32)."), "{text}");
    assert!(
        !text.contains("GONE") && !text.contains("leads nowhere"),
        "{text}"
    );
}

// UN-00-04-00-220-010
#[test]
fn an_agent_sees_the_checkout_as_it_is() {
    let repo = repo();
    let dir = repo.path();
    fs::write(dir.join(".gitignore"), "ignored.md\n").unwrap();
    fs::write(dir.join("a.rs"), "fn one() {}\n\nfn two() {}\n").unwrap();
    fs::write(dir.join("old.md"), "[code](a.rs)\n").unwrap();
    let base = commit(dir);
    let two = format!("https://github.com/org/repo/blob/{base}/a.rs#L3");
    fs::write(dir.join("new.md"), format!("[two]({two}) [all](a.rs)\n")).unwrap();
    for hidden in ["ignored.md", ".env", "id_rsa"] {
        fs::write(dir.join(hidden), "[secret](a.rs)\n").unwrap();
    }
    fs::write(dir.join("a.rs"), "// new\nfn one() {}\n\nfn two() {}\n").unwrap();
    fs::remove_file(dir.join("old.md")).unwrap();

    let found = ok(dir, &["links", "a.rs#two"]);
    assert!(
        found.contains("3 uncommitted files, 3 of 3 files read"),
        "{found}"
    );
    assert!(
        found.contains("not read: 2 new and named like a secret"),
        "{found}"
    );
    assert!(found.contains("links for a.rs:4 (function two)"), "{found}");
    assert!(
        found.contains("IN (1)\n  new.md\n      line 1, cites, moved, cites a.rs:3 at"),
        "{found}"
    );
    assert!(
        found.contains(
            "omitted: calls, see undercar links a.rs#two --dot; 1 link for the rest of the file"
        ),
        "{found}"
    );
    let all = ok(dir, &["links", "a.rs"]);
    assert!(
        all.ends_with("omitted: calls, see undercar links a.rs --dot\n")
            && !all.contains("ignored"),
        "{all}"
    );
    // A commit is read without any of this.
    let then = ok(dir, &["links", "a.rs", "--at", "HEAD"]);
    assert!(
        then.contains("as committed, 3 of 3") && then.contains("  old.md\n"),
        "{then}"
    );

    // The new place is not committed, so no citation can point to it yet.
    let report = ok(dir, &["repin", "new.md"]);
    assert!(report.contains("is not committed yet"), "{report}");
    commit(dir);
    // A page without a header changes only if it is named.
    assert!(ok(dir, &["repin"]).contains("left     1 citation in 1 file"));
    assert!(ok(dir, &["repin", "new.md"]).contains("\n1 citation updated"));
    let text = fs::read_to_string(dir.join("new.md")).unwrap();
    assert!(
        text.contains("/a.rs#L4)") && text.ends_with("[all](a.rs)\n"),
        "{text}"
    );
}

#[test]
fn check_stops_a_merge_only_for_new_damage() {
    let repo = repo();
    let dir = repo.path();
    fs::write(dir.join("a.rs"), "fn one() {}\n").unwrap();
    let base = commit(dir);
    let one = format!("[one](https://github.com/org/repo/blob/{base}/a.rs#L1)\n");
    fs::write(
        dir.join("a.md"),
        format!("{one}[gone](nothing.md) <f@example.invalid>\n"),
    )
    .unwrap();
    let base = commit(dir);
    let broken = run(dir, &["check"]);
    let text = String::from_utf8_lossy(&broken.stdout).into_owned();
    assert_eq!(broken.status.code(), Some(1));
    assert!(
        text.contains("a.md: link to nothing.md leads nowhere"),
        "{text}"
    );
    let same = ok(dir, &["check", "--since", &base]);
    assert!(
        same.contains("omitted: 1 problem that existed before"),
        "{same}"
    );

    // Changed text needs a reader, so it is reported and does not stop anything.
    fs::write(dir.join("a.rs"), "fn one() -> u8 { 1 }\n").unwrap();
    let changed = ok(dir, &["check", "--since", &base]);
    assert!(
        changed.contains("CHANGED (1)") && changed.contains("line 1, cites a.rs:1"),
        "{changed}"
    );
    fs::write(dir.join("b.md"), "[new](missing.md)\n").unwrap();
    let new = run(dir, &["check", "--since", &base]);
    assert!(!new.status.success());
    let text = String::from_utf8_lossy(&new.stdout).into_owned();
    assert!(text.contains("MUST BE FIXED (1)"), "{text}");
}

// UN-00-04-00-220-002
#[test]
fn long_answers_say_what_they_leave_out() {
    let repo = repo();
    let dir = repo.path();
    fs::write(dir.join("a.rs"), "fn one() {}\nfn one() {}\n").unwrap();
    fs::write(dir.join("plain.txt"), "x\n").unwrap();
    for i in 0..53 {
        fs::write(dir.join(format!("{i:02}.md")), "[a](a.rs)\n\n[a](a.rs)\n").unwrap();
    }
    commit(dir);
    let text = ok(dir, &["links", "a.rs"]);
    assert!(
        text.contains("IN (106)") && text.contains("lines 1 3, cites"),
        "{text}"
    );
    assert!(
        text.contains("omitted: 3 more files with links to this"),
        "{text}"
    );
    for (target, why) in [
        ("b/a.rs", "Did you mean a.rs?"),
        ("a.rs:9", "has no line 9"),
        ("a.rs#none", "defines no"),
        ("a.rs#one", "more than once"),
        ("00.md#x", "has no section"),
        ("plain.txt#x", "cannot find functions"),
        ("AB-01-01-01-040-001", "no note has the code"),
    ] {
        let out = run(dir, &["links", target]);
        let error = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(
            !out.status.success() && out.stdout.is_empty() && error.contains(why),
            "{error}"
        );
    }
    assert!(
        !run(dir, &["links", "a.rs", "--at", "nope"])
            .status
            .success()
    );
}

#[test]
fn results_and_old_notes_keep_their_citations() {
    let repo = repo();
    let dir = repo.path();
    fs::write(dir.join("a.rs"), "fn one() {}\n").unwrap();
    let base = commit(dir);
    let link = format!("---\n\n[one](https://github.com/org/repo/blob/{base}/a.rs#L1)\n");
    let result = HEADER.replace("040", "320");
    let old = HEADER.replace("current", "archived");
    for (name, header) in [
        ("note.md", HEADER),
        ("result.md", &result),
        ("old.md", &old),
    ] {
        fs::write(dir.join(name), format!("---\n{header}{link}")).unwrap();
    }
    fs::write(dir.join("a.rs"), "\nfn one() {}\n").unwrap();
    let new = commit(dir);
    let check = ok(dir, &["check"]);
    assert!(check.contains("MOVED (1)"), "{check}");
    assert!(
        check.contains("omitted: 2 outdated citations in tests, results"),
        "{check}"
    );
    assert!(ok(dir, &["repin"]).contains("left     2 citations in 2 files"));
    let has =
        |name: &str, commit: &str| fs::read_to_string(dir.join(name)).unwrap().contains(commit);
    assert!(has("note.md", &new) && has("result.md", &base) && has("old.md", &base));
    assert!(ok(dir, &["repin", "result.md"]).contains("\n1 citation updated"));
    assert!(has("result.md", &new) && has("old.md", &base));
}

// UN-00-04-00-220-002
#[test]
fn archived_notes_are_left_out_of_links_and_counted() {
    let repo = repo();
    let dir = repo.path();
    fs::create_dir(dir.join("tests")).unwrap();
    fs::write(dir.join("a.rs"), "fn one() {}\n").unwrap();
    fs::write(dir.join("tests/old.rs"), "\n").unwrap();
    let old = HEADER.replace("current", "archived");
    let twice = "---\n\n[one](a.rs)\n\n[again](a.rs#L1) [test](tests/old.rs)\n";
    fs::write(
        dir.join("new.md"),
        format!("---\n{HEADER}---\n\n[one](a.rs)\n"),
    )
    .unwrap();
    fs::write(dir.join("old.md"), format!("---\n{old}{twice}")).unwrap();
    let had = commit(dir);
    let hint = "omitted: 1 archived note, see undercar links a.rs --tag outdated; calls,";
    for args in [&["links", "a.rs"][..], &["links", "a.rs", "--tag", "cites"]] {
        let out = ok(dir, args);
        assert!(out.contains("IN (1)\n") && out.contains(hint), "{out}");
        assert!(out.contains("new.md") && !out.contains("old.md"), "{out}");
    }
    // A test stays, also when only an archived note names it.
    assert!(ok(dir, &["links", "a.rs"]).contains("TESTS (1)\n  tests/old.rs"));
    let out = ok(dir, &["links", "a.rs", "--tag", "outdated"]);
    assert!(
        out.contains("old.md") && !out.contains("archived note"),
        "{out}"
    );
    // The hint reads the same commit, also after the note is gone.
    fs::remove_file(dir.join("old.md")).unwrap();
    let out = ok(dir, &["links", "a.rs", "--at", had.trim()]);
    let hint = format!(
        "undercar links a.rs --tag outdated --at {}",
        &had.trim()[..12]
    );
    assert!(out.contains(&hint), "{out}");
}
