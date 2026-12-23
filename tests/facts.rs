//! What `undercar links` says about code that no note says: its history.
use std::{fs, process::Command};

struct Repo(tempfile::TempDir);

const HEAD: &str = "FACTS from Git\n";

impl Repo {
    fn new() -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(&["init", "--quiet", "--initial-branch=main"], 0);
        repo.write(
            ".undercar.toml",
            "name = \"org/app\"\nproduct = \"XX\"\nnotes = \"notes\"\n",
        );
        repo
    }

    fn write(&self, at: &str, text: &str) {
        let path = self.0.path().join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Runs Git as if it were some days ago.
    fn git(&self, args: &[&str], days: u64) {
        let now = std::time::SystemTime::now();
        let now = now.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let date = format!("{} +0000", now - days * 86_400);
        let out = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date)
            .current_dir(self.0.path())
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
    }

    fn commit(&self, days: u64, subject: &str) {
        self.git(&["add", "."], days);
        self.git(&["commit", "--quiet", "-m", subject], days);
    }

    fn run(&self, args: &[&str]) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_undercar"))
            .args(args)
            .env("UNDERCAR_HOME", self.0.path().join(".git/home"))
            .current_dir(self.0.path())
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    /// The facts about a target. Empty if there are none.
    fn facts(&self, target: &str) -> String {
        let text = self.run(&["links", target]);
        let part = text.split_once(HEAD).map_or("", |(_, facts)| facts);
        part.split("omitted:").next().unwrap().to_owned()
    }
}

#[test]
fn changes_are_counted_for_a_file_and_for_one_function() {
    let repo = Repo::new();
    let code = |a: u8, b: u8| format!("fn a() {{\n    {a}\n}}\n\nfn b() {{\n    {b}\n}}\n");
    repo.write("src/a.rs", &code(1, 1));
    repo.commit(500, "Long ago");
    repo.write("src/a.rs", &code(1, 2));
    repo.commit(20, "Fix b");
    repo.write("other.txt", "x");
    repo.commit(10, "Something else");
    // Moves both functions and changes only the second.
    repo.write("src/a.rs", &format!("// new\n{}", code(1, 3)));
    repo.commit(5, "Explain, and fix b again");

    let file = repo.facts("src/a.rs");
    assert!(
        file.contains("  changed twice in the last 12 months\n"),
        "{file}"
    );
    assert!(
        file.contains("Fix b\n") && !file.contains("Long ago"),
        "{file}"
    );
    assert!(!file.contains("under this path since"), "{file}");
    let first = file.lines().nth(1).unwrap();
    assert!(
        first.ends_with("Explain, and fix b again"),
        "newest first: {file}"
    );
    let lines = repo.facts("src/a.rs:2-3");
    assert!(
        lines.starts_with("  the whole file changed twice"),
        "{lines}"
    );
    let a = repo.facts("src/a.rs#a");
    assert_eq!(a, "  not changed in the last 12 months\n");
    assert!(repo.facts("src/a.rs#b").contains("changed twice"));

    let other = repo.facts("other.txt");
    assert!(
        other.contains("changed once in the last 12 months, under this path since "),
        "{other}"
    );
    // A file that no commit holds has no history. An edited one keeps it.
    repo.write("new.txt", "x");
    assert_eq!(repo.facts("new.txt"), "");
    repo.write("other.txt", "y");
    assert_eq!(repo.facts("other.txt"), other);
}

#[test]
fn a_merge_counts_only_if_it_changed_the_file_itself() {
    let repo = Repo::new();
    repo.write("a.txt", "1\n");
    repo.commit(9, "Start");
    repo.git(&["checkout", "--quiet", "-b", "side"], 0);
    repo.write("a.txt", "2\n");
    repo.commit(8, "Side");
    repo.git(&["checkout", "--quiet", "main"], 0);
    repo.write("b.txt", "1\n");
    repo.commit(7, "Main");
    repo.git(&["merge", "--quiet", "--no-ff", "-m", "Merge", "side"], 6);
    let facts = repo.facts("a.txt");
    assert!(facts.contains("changed twice"), "{facts}");
    assert!(!facts.contains("Merge"), "{facts}");
}

#[test]
fn a_shallow_clone_says_that_commits_are_missing() {
    let repo = Repo::new();
    repo.write("a.txt", "1\n");
    repo.commit(9, "Start");
    repo.write("a.txt", "2\n");
    repo.commit(8, "Next");
    let from = format!("file://{}", repo.0.path().display());
    let copy = Repo(tempfile::tempdir().unwrap());
    copy.git(&["clone", "--quiet", "--depth=1", &from, "."], 0);
    let facts = copy.facts("a.txt");
    assert!(facts.contains("This clone lacks older commits"), "{facts}");
    assert!(!facts.contains("under this path since"), "{facts}");
}

#[test]
fn a_note_can_cite_a_function_by_name() {
    let repo = Repo::new();
    repo.write("src/a.rs", "fn a() {\n    1\n}\n\nfn b() {\n    2\n}\n");
    repo.commit(1, "Start");
    let made = repo.run(&[
        "new",
        "00-00-00",
        "design",
        "Why two?",
        "--cite",
        "src/a.rs#b",
    ]);
    let path = made.trim().split_once(' ').unwrap().1;
    let note = fs::read_to_string(repo.0.path().join(path)).unwrap();
    assert!(note.contains("lines: [5, 7]"), "{note}");
    assert!(
        repo.run(&["links", "src/a.rs#b"])
            .contains("exact, cites src/a.rs:5-7")
    );
}
