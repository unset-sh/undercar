//! What `undercar links` says about code that no note says: its history, and what tests did.
use std::{fs, process::Command};

struct Repo(tempfile::TempDir);

const HEAD: &str = "FACTS from Git and tool reports\n";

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
            .env("GIT_AUTHOR_NAME", "t")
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
fn a_note_is_about_the_functions_and_tests_that_it_names() {
    let repo = Repo::new();
    repo.write("src/a.rs", "fn a() {\n    1\n}\n\nfn b() {\n    2\n}\n");
    repo.write("tests/z.rs", "#[test]\nfn two() {}\n");
    repo.commit(1, "Start");
    let made = repo.run(&[
        "new",
        "00-00-00",
        "decision",
        "Why two?",
        "--file",
        "src/a.rs#b",
    ]);
    let path = made.trim().split_once(' ').unwrap().1;
    let note = fs::read_to_string(repo.0.path().join(path)).unwrap();
    repo.write(
        path,
        &note.replace("checked_by: []", "checked_by: [\"tests/z.rs#two\"]"),
    );
    let links = repo.run(&["links", "src/a.rs#b"]);
    assert!(links.contains("governs, names src/a.rs:5-7"), "{links}");
    assert!(links.contains("tests/z.rs: named by"), "{links}");
    assert!(repo.run(&["links", "src/a.rs#a"]).contains("IN (0)"));
    let links = repo.run(&["links", "tests/z.rs"]);
    assert!(links.contains("checked-by, names tests/z.rs:"), "{links}");
}

/// What the reports say, without the history.
fn tests(repo: &Repo, target: &str) -> String {
    let facts = repo.facts(target);
    let lines = facts.lines().skip_while(|l| {
        l.contains("changed once") || l.starts_with("    20") || l.contains("the whole file")
    });
    let lines: Vec<_> = lines.collect();
    lines.join("\n").replace(", less than a minute ago", "")
}

const PYTHON: &str = "def add(a, b):\n    return a + b\n\ndef never():\n    return 1\n";

fn python() -> Repo {
    let repo = Repo::new();
    repo.write("pkg/calc.py", PYTHON);
    repo.write(
        "pkg/test_calc.py",
        "def test_add():\n    assert add(1, 1) == 3\n",
    );
    repo.write(".gitignore", "*.xml\n*.json\n*.lcov\nbuild\n");
    repo.commit(1, "Add calc");
    repo
}

#[test]
fn coverage_says_which_functions_no_test_runs() {
    let repo = python();
    let lcov = "TN:\nSF:pkg/calc.py\nFNL:0,1,2\nDA:1,1\nDA:2,1\nDA:4,1\nDA:5,0\nend_of_record\n";
    repo.write("coverage.lcov", lcov);
    assert_eq!(
        tests(&repo, "pkg/calc.py"),
        "  tests ran 3 of 4 lines, says coverage.lcov\n    never ran: never"
    );
    // A report says nothing about an older version.
    let old = repo.run(&["links", "pkg/calc.py", "--at", "HEAD"]);
    assert!(!old.contains("tests ran"), "{old}");
    // Loading the file runs the line with `def`, which is no call.
    assert_eq!(
        tests(&repo, "pkg/calc.py#never"),
        "  no test ran this, says coverage.lcov"
    );
    // A line of the format that this version does not know is no error, a broken one is.
    repo.write("coverage.lcov", "SF:pkg/calc.py\nDA:password\n");
    let text = tests(&repo, "pkg/calc.py");
    assert_eq!(
        text,
        "  coverage.lcov was not read: a line of it is not valid LCOV"
    );
}

#[test]
fn coverage_names_the_tests_behind_a_function_if_the_report_does() {
    let repo = python();
    repo.write(
        "coverage.json",
        r#"{"files": {"pkg/calc.py": {"executed_lines": [1, 2, 4], "missing_lines": [5],
            "contexts": {"1": [""], "2": ["pkg/test_calc.py::test_add|run", "t::b|run", "t::b|teardown"]}}}}"#,
    );
    assert_eq!(
        tests(&repo, "pkg/calc.py#add"),
        "  tests ran 1 of 1 line, says coverage.json"
    );
    // `t::b` is no file here, so only the other can be named.
    let text = repo.run(&["links", "pkg/calc.py#add"]);
    assert!(
        text.contains("  pkg/test_calc.py: test_add ran it [test-run]"),
        "{text}"
    );
}

#[test]
fn failures_lead_to_the_lines_they_name() {
    let repo = python();
    // Nested suites, as PHPUnit writes them, and no time zone, as Jest does.
    repo.write(
        "junit.xml",
        r#"<testsuite name="all" timestamp="2026-12-23T02:39:33"><testsuite name="inner">
        <testcase classname="pkg.test_calc" name="test_add"><failure message="a &lt; b&#10;more">
pkg/test_calc.py:2: in test_add
other/calc.py:2: not this one
pkg/calc.py:2: Error</failure></testcase>
        <testcase classname="pkg.test_calc" name="test_once"><flakyFailure message="late"/></testcase>
        <testcase classname="pkg.test_calc" name="test_ok"/>
        </testsuite></testsuite>"#,
    );
    assert_eq!(
        tests(&repo, "pkg/calc.py#add"),
        "  of 3 tests, 1 failed here, says junit.xml\n    test_add, line 2: a < b"
    );
    assert_eq!(tests(&repo, "pkg/calc.py#never"), "");
    assert_eq!(
        tests(&repo, "pkg/test_calc.py"),
        "  of 3 tests, 1 failed here and 1 passed only when run again, says junit.xml\n    test_add, line 2: a < b\n    test_once: late"
    );
    repo.write("junit.xml", "<testsuite><testcase name='x'>");
    let text = tests(&repo, "pkg/calc.py");
    assert_eq!(text, "  junit.xml was not read: it is not valid XML");
}

#[test]
fn a_report_older_than_the_code_or_outside_the_repository_is_not_used() {
    let repo = python();
    let config = "name = \"org/app\"\nproduct = \"XX\"\nnotes = \"notes\"\nreports = ";
    repo.write(
        ".undercar.toml",
        &format!("{config}[\"build/unit.lcov\"]\n"),
    );
    let text = tests(&repo, "pkg/calc.py");
    assert_eq!(
        text,
        "  build/unit.lcov was not read: it does not exist here yet"
    );

    repo.write("build/unit.lcov", "SF:pkg/calc.py\nDA:2,1\nend_of_record\n");
    let text = tests(&repo, "pkg/calc.py");
    assert_eq!(text, "  tests ran 1 of 1 line, says build/unit.lcov");
    let report = fs::File::options()
        .write(true)
        .open(repo.0.path().join("build/unit.lcov"))
        .unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    report.set_modified(old).unwrap();
    let text = tests(&repo, "pkg/calc.py");
    assert!(text.contains("older than the last edit"), "{text}");
    assert!(!text.contains("tests ran"), "{text}");

    #[cfg(unix)]
    {
        let outside = tempfile::NamedTempFile::new().unwrap();
        fs::remove_file(repo.0.path().join("build/unit.lcov")).unwrap();
        let link = repo.0.path().join("build/unit.lcov");
        std::os::unix::fs::symlink(outside.path(), link).unwrap();
        let text = tests(&repo, "pkg/calc.py");
        assert_eq!(
            text,
            "  build/unit.lcov was not read: it is outside this repository"
        );
    }
    repo.write(".undercar.toml", &format!("{config}[\"../other.xml\"]\n"));
    let out = Command::new(env!("CARGO_BIN_EXE_undercar"))
        .args(["links", "pkg/calc.py"])
        .current_dir(repo.0.path())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stderr) + String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("reports needs paths"), "{text}");
}

#[test]
fn findings_of_other_tools_name_their_rule() {
    let repo = python();
    let at = |uri: &str, line: usize| {
        format!(
            r#"[{{"physicalLocation": {{"artifactLocation": {{"uri": "{uri}"}}, "region": {{"startLine": {line}}}}}}}]"#
        )
    };
    let here = at("pkg/c%61lc.py", 2);
    let full = format!(
        "file://{}",
        repo.0
            .path()
            .canonicalize()
            .unwrap()
            .join("pkg/calc.py")
            .display()
    );
    repo.write(
        "results.sarif",
        &format!(
            r#"{{"version": "2.1.0", "runs": [{{"tool": {{"driver": {{"name": "Lint"}}}}, "results": [
            {{"ruleId": "R1", "message": {{"text": "Weak\nmore"}}, "locations": {here}}},
            {{"ruleId": "R2", "level": "error", "message": {{"text": "Bad"}}, "locations": {}}},
            {{"ruleId": "R3", "message": {{"text": "x"}}, "locations": {here}, "suppressions": [{{"kind": "inSource"}}]}},
            {{"ruleId": "R4", "kind": "pass", "message": {{"text": "x"}}, "locations": {here}}},
            {{"ruleId": "R5", "message": {{"text": "x"}}, "locations": {}}}
            ]}}, {{"tool": {{"driver": {{"name": "Quiet"}}}}}}]}}"#,
            at(&full, 5),
            at("pkg/test_calc.py", 1),
        ),
    );
    assert_eq!(
        tests(&repo, "pkg/calc.py"),
        "  Lint found 2 problems here, says results.sarif\n    error R2, line 5: Bad\n    warning R1, line 2: Weak"
    );
    assert_eq!(
        tests(&repo, "pkg/calc.py#add"),
        "  Lint found 1 problem here, says results.sarif\n    warning R1, line 2: Weak"
    );
}
