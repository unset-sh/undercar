//! What `undercar check --before` says about the reports of other tools: new, gone, or not to be
//! compared. A check that failed, did not run or was silenced must never count as a repair.
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

struct Repo {
    here: TempDir,
    /// The reports from before the change, as CI would hand them over.
    before: TempDir,
}

const CODE: &str =
    "fn first() {\n    let unused_value = 1;\n}\n\nfn second() {\n    other_call().unwrap();\n}\n";

impl Repo {
    fn new() -> Self {
        let repo = Self {
            here: tempfile::tempdir().unwrap(),
            before: tempfile::tempdir().unwrap(),
        };
        git(repo.here.path(), &["init", "--quiet", "-b", "main"]);
        let settings = "name = \"org/app\"\nproduct = \"XX\"\nnotes = \"notes\"\n";
        repo.write(".undercar.toml", settings);
        repo.write(".gitignore", "*.xml\n*.sarif\n");
        repo.write("a.rs", CODE);
        git(repo.here.path(), &["add", "."]);
        git(repo.here.path(), &["commit", "--quiet", "-m", "one"]);
        repo
    }

    fn write(&self, at: &str, text: &str) {
        fs::write(self.here.path().join(at), text).unwrap();
    }

    fn reports(&self, name: &str, before: &str, now: &str) {
        fs::write(self.before.path().join(name), before).unwrap();
        self.write(name, now);
    }

    fn run(&self, args: &[&str], before: &Path) -> (String, bool) {
        let out = Command::new(env!("CARGO_BIN_EXE_undercar"))
            .args(args)
            .arg("--before")
            .arg(before)
            .env("UNDERCAR_HOME", self.here.path().join(".git/home"))
            .current_dir(self.here.path())
            .output()
            .unwrap();
        let text = [out.stdout, out.stderr].concat();
        (String::from_utf8(text).unwrap(), out.status.success())
    }

    /// The part of the answer about reports, and whether the check was content.
    fn check(&self) -> (String, bool) {
        let (text, good) = self.run(&["check", "--since", "main"], self.before.path());
        let (_, part) = text.split_once("REPORTS").expect(&text);
        let part = part.split("\n\n").next().unwrap();
        let (_, part) = part.split_once('\n').unwrap();
        (part.trim_end().to_owned(), good)
    }
}

fn git(at: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(at)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
}

fn junit(cases: &[(&str, &str)]) -> String {
    let case = |(name, inside): &(&str, &str)| {
        format!("<testcase classname=\"k\" name=\"{name}\">{inside}</testcase>")
    };
    let all: String = cases.iter().map(case).collect();
    format!("<testsuites><testsuite name=\"s\">{all}</testsuite></testsuites>")
}

const FAILED: &str = "<failure message=\"bad\"/>";
const SKIPPED: &str = "<skipped/>";
const FLAKY: &str = "<flakyFailure message=\"bad\"/>";

/// A run of a tool with problems as (rule, line, more fields).
fn run(tool: &str, found: &[(&str, usize, &str)]) -> String {
    let one = |(rule, line, more): &(&str, usize, &str)| {
        format!(
            r#"{{"ruleId":"{rule}","message":{{"text":"about {rule}"}},"locations":[{{"physicalLocation":{{"artifactLocation":{{"uri":"a.rs"}},"region":{{"startLine":{line}}}}}}}]{more}}}"#
        )
    };
    let found: Vec<_> = found.iter().map(one).collect();
    format!(
        r#"{{"tool":{{"driver":{{"name":"{tool}"}}}},"results":[{}]}}"#,
        found.join(",")
    )
}

fn sarif(runs: &[String]) -> String {
    format!(r#"{{"version":"2.1.0","runs":[{}]}}"#, runs.join(","))
}

#[test]
fn only_a_test_that_ran_and_passed_counts_as_repaired() {
    let repo = Repo::new();
    let before = [
        ("broke", ""),
        ("repaired", FAILED),
        ("still", FAILED),
        ("skipped", FAILED),
        ("left_out", FAILED),
        ("shaky", FAILED),
        ("woken", SKIPPED),
        ("vanished", ""),
    ];
    let now = [
        ("broke", FAILED),
        ("repaired", ""),
        ("still", FAILED),
        ("skipped", SKIPPED),
        ("shaky", FLAKY),
        ("woken", FAILED),
        ("fresh", FAILED),
    ];
    repo.reports("junit.xml", &junit(&before), &junit(&now));
    let (text, good) = repo.check();
    assert_eq!(
        text,
        "  new (2)
    test k broke fails, and passed before: bad
    test k fresh fails, and is not in the report from before: bad
  gone (1)
    test k repaired failed before, and passes
  nobody can compare (5)
    test k woken fails, and was skipped before: bad
    test k left_out failed before, and did not run now
    test k shaky failed before, and passes only when run again
    test k skipped failed before, and is skipped now
    1 test of junit.xml passed before and did not run now: k vanished
  1 problem as before"
    );
    assert!(!good);
    // A crash can leave a report that only counts.
    let crash = "<testsuite tests=\"0\" errors=\"1\"></testsuite>";
    repo.reports("junit.xml", &junit(&[("still", FAILED)]), crash);
    let (text, good) = repo.check();
    assert!(
        text.contains("says that something failed and names no test"),
        "{text}"
    );
    assert!(
        text.contains("k still failed before, and did not run now"),
        "{text}"
    );
    assert!(!text.contains("gone") && good, "{text}");
}

#[test]
fn a_problem_keeps_its_identity_when_its_line_moves() {
    let repo = Repo::new();
    let was = [("unused", 2, ""), ("unwrap", 6, "")];
    repo.write("a.rs", &format!("// One more line.\n{CODE}"));
    let same = [("unused", 3, ""), ("unwrap", 7, "")];
    repo.reports(
        "results.sarif",
        &sarif(&[run("Lint", &was)]),
        &sarif(&[run("Lint", &same)]),
    );
    let (text, good) = repo.check();
    assert_eq!(
        text,
        "  nothing is new and nothing is gone\n  2 problems as before"
    );
    assert!(good);

    // One was repaired, and another came.
    repo.write("a.rs", &CODE.replace("    let unused_value = 1;\n", ""));
    let now = [("unwrap", 5, ""), ("style", 1, "")];
    repo.reports(
        "results.sarif",
        &sarif(&[run("Lint", &was)]),
        &sarif(&[run("Lint", &now)]),
    );
    let (text, good) = repo.check();
    assert_eq!(
        text,
        "  new (1)
    Lint style in a.rs:1: about style
  gone (1)
    Lint unused in a.rs:2: about unused
  1 problem as before"
    );
    assert!(!good);

    // A second one in an equal line is new.
    repo.write(
        "a.rs",
        &format!("{CODE}{}", CODE.replace("fn ", "fn other_")),
    );
    let now = [("unused", 2, ""), ("unused", 9, ""), ("unwrap", 6, "")];
    repo.reports(
        "results.sarif",
        &sarif(&[run("Lint", &was)]),
        &sarif(&[run("Lint", &now)]),
    );
    let (text, _) = repo.check();
    assert!(
        text.starts_with("  new (1)\n    Lint unused in a.rs:9"),
        "{text}"
    );
}

#[test]
fn code_that_went_to_another_file_took_its_problems_along() {
    let repo = Repo::new();
    git(repo.here.path(), &["mv", "a.rs", "b.rs"]);
    let was = sarif(&[run("Lint", &[("unwrap", 6, "")])]);
    repo.reports("results.sarif", &was, &was.replace("a.rs", "b.rs"));
    let (text, good) = repo.check();
    assert_eq!(
        text,
        "  nothing is new and nothing is gone\n  1 problem as before"
    );
    assert!(good);
}

#[test]
fn a_tool_that_was_silenced_or_did_not_run_repairs_nothing() {
    let repo = Repo::new();
    let was = sarif(&[
        run("Lint", &[("unwrap", 6, "")]),
        run("Other", &[("x", 1, "")]),
    ]);
    let quiet = r#","suppressions":[{"kind":"inSource"}]"#;
    let broken = run("Lint", &[]).replace(
        "\"results\"",
        "\"invocations\":[{\"executionSuccessful\":false}],\"results\"",
    );
    let without = r#"{"tool":{"driver":{"name":"Lint"}},"results":null}"#.to_owned();
    let edited = CODE.replace("other_call().unwrap()", "other_call().expect(\"it\")");
    let hushed = CODE.replace("unwrap();", "unwrap(); // eslint-disable-line");
    let both = |lint: String| sarif(&[lint, run("Other", &[("x", 1, "")])]);
    for (code, now, why) in [
        (CODE, both(run("Lint", &[])), "its line is still there"),
        (
            CODE,
            both(run("Lint", &[("unwrap", 6, quiet)])),
            "silenced now: Lint unwrap",
        ),
        (
            &hushed,
            both(run("Lint", &[])),
            "a new comment that silences a tool",
        ),
        (&edited, both(broken), "Lint now: did not finish"),
        (&edited, both(without), "Lint now: did not finish"),
        (
            &edited,
            sarif(&[run("Other", &[("x", 1, "")])]),
            "Lint did not run now. It named 1 problem before",
        ),
        (
            &edited,
            both(run("Lint", &[("unwrap", 6, "")])),
            "new, or an earlier one in an edited line: Lint",
        ),
        (
            &edited,
            "{\"runs\": [".to_owned(),
            "now, it is not valid SARIF",
        ),
    ] {
        repo.write("a.rs", code);
        repo.reports("results.sarif", &was, &now);
        let (text, good) = repo.check();
        assert!(text.contains(why), "{why}: {text}");
        assert!(!text.contains("  gone") && good, "{why}: {text}");
    }
    fs::remove_file(repo.here.path().join("results.sarif")).unwrap();
    let (text, _) = repo.check();
    assert!(
        text.contains("results.sarif was not written now. It named 2 problems before"),
        "{text}"
    );
}

#[test]
fn reports_about_other_code_are_not_compared() {
    let repo = Repo::new();
    let one = |inside| junit(&[("one", inside)]);
    repo.reports("junit.xml", &one(FAILED), &one(""));
    let report = repo.here.path().join("junit.xml");
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    fs::File::open(&report)
        .unwrap()
        .set_modified(long_ago)
        .unwrap();
    let (text, _) = repo.check();
    assert!(
        text.contains("junit.xml from now is older than the last edit of"),
        "{text}"
    );
    assert!(!text.contains("gone"), "{text}");

    // A second checkout has to be the version that the change began with.
    let copies = tempfile::tempdir().unwrap();
    let copy = copies.path().join("copy");
    let place = copy.to_str().unwrap();
    git(
        repo.here.path(),
        &["worktree", "add", "--quiet", "--detach", place],
    );
    fs::write(copy.join("junit.xml"), one(FAILED)).unwrap();
    repo.write("junit.xml", &one(""));
    let since = ["check", "--since", "main"];
    let (text, _) = repo.run(&since, &copy);
    assert!(
        text.contains("test k one failed before, and passes"),
        "{text}"
    );
    fs::write(copy.join("a.rs"), "").unwrap();
    let (text, good) = repo.run(&since, &copy);
    assert!(text.contains("a.rs was edited in") && !good, "{text}");
    git(&copy, &["checkout", "--quiet", "a.rs"]);
    git(&copy, &["commit", "--quiet", "--allow-empty", "-m", "two"]);
    let (text, good) = repo.run(&since, &copy);
    assert!(text.contains("and this change began at") && !good, "{text}");

    for (folder, why) in [
        (repo.here.path(), "names this checkout"),
        (copies.path(), "has no report of tests or problems"),
        (&copies.path().join("none"), "there is no folder"),
    ] {
        let (text, good) = repo.run(&since, folder);
        assert!(text.contains(why) && !good, "{why}: {text}");
    }
}

/// Sets the time of a file or folder to this many seconds ago.
fn age(path: &Path, seconds: u64) {
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(seconds);
    fs::File::open(path).unwrap().set_modified(then).unwrap();
}

#[test]
fn a_report_older_than_a_deletion_is_not_compared() {
    let one = |inside| junit(&[("one", inside)]);
    // Files are 90 seconds old and the report 60. What a step deletes, went just now.
    let start = |lib: &[&str]| {
        let repo = Repo::new();
        let at = repo.here.path();
        fs::create_dir_all(at.join("lib/deep")).unwrap();
        for path in lib {
            repo.write(path, "x = 1\n");
        }
        git(at, &["add", "."]);
        git(at, &["commit", "--quiet", "--amend", "-m", "one"]);
        repo.reports("junit.xml", &one(FAILED), &one(""));
        let own = [".undercar.toml", ".gitignore", "a.rs", "lib/deep", "lib"];
        for path in lib.iter().chain(&own) {
            age(&at.join(path), 90);
        }
        age(&at.join("junit.xml"), 60);
        repo
    };
    let gone = "gone (1)\n    test k one failed before, and passes";
    type Step = fn(&Path);
    let steps: [(&str, Step); 6] = [
        ("lib/b.py", |at| {
            fs::remove_file(at.join("lib/b.py")).unwrap()
        }),
        ("lib/b.py", |at| {
            git(at, &["checkout", "--quiet", "-b", "work"]);
            git(at, &["rm", "--quiet", "lib/b.py"]);
            git(at, &["commit", "--quiet", "-m", "two"]);
        }),
        ("lib/b.py", |at| git(at, &["mv", "lib/b.py", "lib/c.py"])),
        // The folder goes with its only file.
        ("lib/deep/ä.py", |at| {
            fs::remove_dir_all(at.join("lib/deep")).unwrap();
        }),
        // It came and went on this branch, so the version before never had it.
        ("lib/new.py", |at| {
            git(at, &["checkout", "--quiet", "-b", "work"]);
            fs::write(at.join("lib/new.py"), "").unwrap();
            git(at, &["add", "."]);
            git(at, &["commit", "--quiet", "-m", "two"]);
            git(at, &["rm", "--quiet", "lib/new.py"]);
            git(at, &["commit", "--quiet", "-m", "three"]);
        }),
        // No commit of this branch names it any more.
        ("lib/new.py", |at| {
            fs::write(at.join("lib/new.py"), "").unwrap();
            git(at, &["checkout", "--quiet", "-b", "work"]);
            git(at, &["add", "."]);
            git(at, &["commit", "--quiet", "-m", "two"]);
            git(at, &["rm", "--quiet", "lib/new.py"]);
            git(
                at,
                &["commit", "--quiet", "--amend", "--allow-empty", "-m", "two"],
            );
        }),
    ];
    for (path, step) in steps {
        let repo = start(&["lib/b.py", "lib/a.py", "lib/deep/ä.py"]);
        let (text, _) = repo.check();
        assert!(text.contains(gone), "{text}");
        step(repo.here.path());
        let (text, _) = repo.check();
        let why = format!("junit.xml from now may be older than the deletion of {path}");
        assert!(text.contains(&why) && !text.contains("gone ("), "{text}");
        assert!(text.contains("maybe gone: test k one failed"), "{text}");
        // An old report is only a guess, so a new failure still counts.
        repo.reports("junit.xml", &one(""), &one(FAILED));
        age(&repo.here.path().join("junit.xml"), 60);
        let (text, good) = repo.check();
        assert!(text.contains(&why) && !good, "{text}");
        assert!(
            text.contains("test k one fails, and passed before"),
            "{text}"
        );
    }

    // Text that only explains is no code, and a file that went before the report is no reason.
    let repo = start(&["lib/b.py", "lib/a.py", "lib/read.md"]);
    let at = repo.here.path();
    fs::remove_file(at.join("lib/read.md")).unwrap();
    let (text, _) = repo.check();
    assert!(text.contains(gone), "{text}");
    fs::remove_file(at.join("lib/b.py")).unwrap();
    age(&at.join("lib"), 70);
    let (text, _) = repo.check();
    assert!(text.contains(gone), "{text}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_deleted_file_with_an_odd_name_does_not_stop_the_check() {
    use std::os::unix::ffi::OsStrExt;
    let repo = Repo::new();
    let odd = repo
        .here
        .path()
        .join(std::ffi::OsStr::from_bytes(b"a\xff.py"));
    fs::write(&odd, "").unwrap();
    git(repo.here.path(), &["add", "."]);
    git(repo.here.path(), &["commit", "--quiet", "-m", "two"]);
    let one = |inside| junit(&[("one", inside)]);
    repo.reports("junit.xml", &one(FAILED), &one(""));
    fs::remove_file(odd).unwrap();
    for path in ["junit.xml", "a.rs", ".gitignore", ".undercar.toml"] {
        age(&repo.here.path().join(path), 60);
    }
    let (text, _) = repo.check();
    assert!(
        text.contains("may be older than the deletion of a\u{fffd}.py"),
        "{text}"
    );
}

#[test]
fn a_deletion_committed_before_the_report_is_no_reason_to_doubt_it() {
    let repo = Repo::new();
    let at = repo.here.path();
    git(at, &["checkout", "--quiet", "-b", "work"]);
    git(at, &["rm", "--quiet", "a.rs"]);
    git(at, &["commit", "--quiet", "-m", "two"]);
    let one = |inside| junit(&[("one", inside)]);
    repo.reports("junit.xml", &one(FAILED), &one(""));
    // Another tool writes its file into the same folder later.
    let ahead = std::time::SystemTime::now() + std::time::Duration::from_secs(30);
    let set = |path: &Path, time| fs::File::open(path).unwrap().set_modified(time).unwrap();
    set(&at.join("junit.xml"), ahead);
    set(at, ahead + std::time::Duration::from_secs(30));
    let (text, _) = repo.check();
    assert!(text.contains("failed before, and passes"), "{text}");
}

#[test]
fn the_page_for_a_pull_request_has_all_three() {
    let repo = Repo::new();
    repo.reports(
        "junit.xml",
        &junit(&[("a", ""), ("b", FAILED), ("c", FAILED)]),
        &junit(&[("a", FAILED), ("b", ""), ("c", SKIPPED)]),
    );
    let (text, _) = repo.run(
        &["check", "--summary", "--since", "main"],
        repo.before.path(),
    );
    for line in [
        "- **New problems that tools report** (1): `test k a fails, and passed before: bad`",
        "- **Problems that tools no longer report** (1): `test k b failed before, and passes`",
        "- **Tool reports that nobody can compare** (1): `test k c failed before, and is skipped now`",
    ] {
        assert!(text.contains(line), "{text}");
    }
}

/// One change to `a.rs` that also has to be in the tool's answer, and why nobody can compare it.
fn unsure(files: &[(&str, &str)], before: &str, now: &str, why: &str) {
    let repo = Repo::new();
    for (path, text) in files {
        repo.write(path, text);
    }
    repo.reports("results.sarif", before, now);
    let (text, _) = repo.check();
    assert!(text.contains(why), "{why}: {text}");
    assert!(!text.contains("  gone"), "{why}: {text}");
}

#[test]
fn a_problem_that_is_only_out_of_sight_is_not_gone() {
    let edited = &*CODE.replace("other_call().unwrap()", "other_call().expect(\"it\")");
    let was = sarif(&[run("Lint", &[("unwrap", 6, "")])]);
    let none = sarif(&[run("Lint", &[])]);
    let quiet = r#","suppressions":[{"kind":"external"}]"#;
    let now = sarif(&[run("Lint", &[("unwrap", 6, quiet)])]);
    unsure(&[("a.rs", edited)], &was, &now, "silenced now");
    let now = sarif(&[run("Lint", &[("invalid-syntax", 7, "")])]);
    unsure(
        &[("a.rs", edited)],
        &was,
        &now,
        "the tool could not read its file",
    );
    let trouble = r#""invocations":[{"executionSuccessful":true,"toolExecutionNotifications":[{"level":"warning","message":{"text":"cannot parse a.rs"}}]}],"results""#;
    let now = none.replace("\"results\"", trouble);
    unsure(
        &[("a.rs", edited)],
        &was,
        &now,
        "Lint now: had trouble: cannot parse a.rs",
    );
    let settings = [("a.rs", edited), (".lintrc", "off: unwrap")];
    unsure(&settings, &was, &none, ".lintrc changed");
    let twice = sarif(&[run("Lint", &[("unwrap", 6, "")]), run("Lint", &[])]);
    unsure(
        &[("a.rs", edited)],
        &twice,
        &none,
        "Lint now: ran 1 time, and 2 the other time",
    );
    let odd = |text: &str| text.replace("a.rs", "elsewhere/a.rs");
    unsure(
        &[("a.rs", edited)],
        &odd(&was),
        &none,
        "Undercar does not know its file",
    );
    let odd = |text: &str| text.replace("a.rs", "C:\\\\work\\\\a.rs");
    unsure(
        &[("a.rs", edited)],
        &odd(&was),
        &none,
        "in files that Undercar does not know",
    );
    // The function went to a file that the tool leaves out.
    let (first, second) = CODE.split_once("fn second").unwrap();
    let files = [("a.rs", first), ("b.rs", &*format!("fn second{second}"))];
    unsure(&files, &was, &none, "its line is in another file now");
    unsure(&[("a.rs", edited)], "", &was, "or one is empty");
}

#[test]
fn a_problem_in_another_file_is_new_if_the_first_one_kept_its_line() {
    let repo = Repo::new();
    repo.write("b.rs", CODE);
    let was = sarif(&[run("Lint", &[("unwrap", 6, "")])]);
    repo.reports("results.sarif", &was, &was.replace("a.rs", "b.rs"));
    let (text, good) = repo.check();
    assert!(
        text.starts_with("  new (1)\n    Lint unwrap in b.rs:6"),
        "{text}"
    );
    assert!(!good);
}

#[test]
fn tests_with_one_name_are_told_apart_by_their_suite() {
    let repo = Repo::new();
    let suites = |a: &str, b: &str| {
        let suite = |name: &str, inside: &str| {
            format!(
                "<testsuite name=\"{name}\"><testcase classname=\"test\" name=\"works\">{inside}</testcase></testsuite>"
            )
        };
        format!(
            "<testsuites>{}{}</testsuites>",
            suite("add", a),
            suite("sub", b)
        )
    };
    repo.reports("junit.xml", &suites(FAILED, ""), &suites("", FAILED));
    let (text, _) = repo.check();
    assert_eq!(
        text,
        "  new (1)
    test sub test works fails, and passed before: bad
  gone (1)
    test add test works failed before, and passes"
    );
    // GoogleTest names a test that did not run without another element.
    let left_out = junit(&[("a", "")]).replace("<testcase", "<testcase status=\"notrun\"");
    repo.reports("junit.xml", &junit(&[("a", FAILED)]), &left_out);
    let (text, _) = repo.check();
    assert!(
        text.contains("k a failed before, and is skipped now"),
        "{text}"
    );
    // The run was cut off between two tests.
    let whole = junit(&[("a", ""), ("b", FAILED)]);
    let cut = whole
        .split_once("<testcase classname=\"k\" name=\"b\"")
        .unwrap()
        .0;
    repo.reports("junit.xml", &junit(&[("a", FAILED)]), cut);
    let (text, _) = repo.check();
    assert!(
        text.contains("it is not valid XML") && !text.contains("gone"),
        "{text}"
    );
    fs::remove_file(repo.before.path().join("junit.xml")).unwrap();
    repo.reports("results.sarif", &sarif(&[]), &sarif(&[]));
    let (text, _) = repo.check();
    assert!(
        text.contains("junit.xml was not read: it is not valid XML"),
        "{text}"
    );
}

#[test]
fn plain_repairs_count_whatever_else_changed() {
    let repo = Repo::new();
    let quiet = r#","suppressions":[{"kind":"inSource"}]"#;
    // Another one of the same rule was silenced long ago, and the line only got something in front.
    repo.write(
        "a.rs",
        &CODE.replace("other_call()", "let _ = other_call()"),
    );
    repo.write("linting.md", "About our lint tools.");
    let was = [
        ("no-restricted-syntax", 1, ""),
        ("used", 6, ""),
        ("used", 2, quiet),
    ];
    let now = [
        ("no-restricted-syntax", 1, ""),
        ("used", 2, quiet),
        ("other", 5, ""),
    ];
    repo.reports(
        "results.sarif",
        &sarif(&[run("Lint", &was)]),
        &sarif(&[run("Lint", &now)]),
    );
    let (text, good) = repo.check();
    assert_eq!(
        text,
        "  new (1)
    Lint other in a.rs:5: about other
  gone (1)
    Lint used in a.rs:6: about used
  1 problem as before"
    );
    assert!(!good);
}

#[test]
fn a_small_file_that_is_gone_is_not_the_new_one_with_the_same_line() {
    let repo = Repo::new();
    repo.write("b.rs", &format!("{}{}", CODE, "// More.\n".repeat(20)));
    fs::remove_file(repo.here.path().join("a.rs")).unwrap();
    let was = sarif(&[run("Lint", &[("header", 1, "")])]);
    repo.reports(
        "results.sarif",
        &was,
        &was.replace("a.rs", "b.rs")
            .replace("\"startLine\":1", "\"startLine\":9"),
    );
    let (text, good) = repo.check();
    assert!(
        text.contains("new (1)\n    Lint header in b.rs:9") && !good,
        "{text}"
    );
}
