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
        (&edited, both(broken), "Lint did not finish now"),
        (&edited, both(without), "Lint did not finish now"),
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
