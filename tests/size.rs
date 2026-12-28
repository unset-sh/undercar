//! What `check` says about code that a change adds, removes or only moves.
use std::{fs, path::Path, process::Command};

fn git(at: &Path, args: &[&str]) {
    let mut git = Command::new("git");
    git.current_dir(at);
    git.args(["-c", "user.name=t", "-c", "user.email=t@example.com"]);
    git.args(["-c", "commit.gpgsign=false"]);
    assert!(git.args(args).status().unwrap().success(), "{args:?}");
}

fn write(at: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let path = at.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

/// The lines about the size, in the check and on the page for a pull request.
fn sizes(before: &[(&str, &str)], gone: &[&str], after: &[(&str, &str)]) -> [String; 2] {
    let repo = tempfile::tempdir().unwrap();
    let at = repo.path();
    git(at, &["init", "--quiet", "-b", "main"]);
    write(at, before);
    git(at, &["add", "-A"]);
    git(at, &["commit", "--quiet", "-m", "x"]);
    for path in gone {
        fs::remove_file(at.join(path)).unwrap();
    }
    write(at, after);
    [("", "SIZE of your change: "), ("--summary", "- **Size:** ")].map(|(page, start)| {
        let mut undercar = Command::new(env!("CARGO_BIN_EXE_undercar"));
        undercar.current_dir(at).args(["check", "--since", "HEAD"]);
        let out = undercar.args(Some(page).filter(|p| !p.is_empty())).output();
        let out = String::from_utf8(out.unwrap().stdout).unwrap();
        let line = out.lines().find_map(|l| l.strip_prefix(start));
        line.unwrap_or_default().trim_end_matches('.').to_owned()
    })
}

const PUMP: &str = "export function flow() {\n  return measureTheWater(1);\n}\n\nexport function stop() {\n  return closeTheValve(2);\n}\n";

#[test]
fn a_file_that_only_moved_is_no_removal() {
    let [check, page] = sizes(
        &[("src/pump.ts", PUMP)],
        &["src/pump.ts"],
        &[("src/water/pump.ts", PUMP)],
    );
    let text = "0 lines of code added, 0 removed, 6 only moved; 1 file of code new, 1 gone";
    assert_eq!([check.as_str(), page.as_str()], [text, text]);
    // Part of a file: the closing bracket is in every file, so nobody can tell whether it moved.
    let (flow, stop) = PUMP.split_once("\n\n").unwrap();
    let [check, _] = sizes(
        &[("src/pump.ts", PUMP)],
        &[],
        &[("src/pump.ts", flow), ("src/stop.ts", stop)],
    );
    assert_eq!(
        check,
        "1 line of code added, 1 removed, 2 only moved; 1 file of code new, 0 gone"
    );
    let [check, _] = sizes(
        &[("src/pump.ts", PUMP)],
        &["src/pump.ts"],
        &[("tests/pump.ts", PUMP)],
    );
    assert_eq!(
        check,
        "6 lines moved between code and tests; 0 files of code new, 1 gone"
    );
}

#[test]
fn removed_code_is_counted_with_its_names_and_packages() {
    let asks = |all: &str| format!("{{\"dependencies\":{{{all}}}}}");
    let [check, page] = sizes(
        &[
            ("src/pump.ts", PUMP),
            ("tests/pump.test.ts", "test('stops', () => stop());\n"),
            ("package.json", &asks("\"pg\":\"8\",\"zod\":\"4\"")),
        ],
        &["tests/pump.test.ts"],
        &[
            ("src/pump.ts", PUMP.split("\n\n").next().unwrap()),
            ("package.json", &asks("\"zod\":\"4\"")),
        ],
    );
    let text = "0 lines of code added, 3 removed; 0 lines of tests added, 1 removed; \
                1 name gone from these files: `stop`; no longer asked for: `pg`";
    assert_eq!([check.as_str(), page.as_str()], [text, text]);
}

#[test]
fn a_change_of_text_has_no_size() {
    let sizes = sizes(&[("README.md", "Old.\n")], &[], &[("README.md", "New.\n")]);
    assert_eq!(sizes, ["", ""]);
}

#[test]
fn what_is_still_there_is_not_gone() {
    let twice = |first: &str| format!("{first}class B {{\n  run() {{}}\n}}\n");
    let [check, _] = sizes(
        &[
            ("src/a.ts", &twice("class A {\n  run() {}\n}\n")),
            ("package.json", "{\"dependencies\":{\"pg\":\"8\"}}"),
            ("a/package.json", "{\"dependencies\":{\"pg\":\"8\"}}"),
        ],
        &["a/package.json"],
        &[("src/a.ts", &twice(""))],
    );
    assert!(
        check.ends_with("1 name gone from these files: `A`"),
        "{check}"
    );
    // The same line in a new test is no move, and a broken list elsewhere hides nothing.
    let line = "const client = connect(settings);\n";
    let [check, _] = sizes(
        &[
            ("src/a.ts", &format!("{line}export function a() {{}}\n")),
            ("package.json", "{\"dependencies\":{\"pg\":\"8\"}}"),
            ("fixture/package.json", "{ x"),
        ],
        &[],
        &[
            ("src/a.ts", "export function a() {}\n"),
            ("tests/a.test.ts", line),
            ("package.json", "{\"dependencies\":{}}"),
        ],
    );
    assert!(
        check.contains("0 lines of code added, 1 removed"),
        "{check}"
    );
    assert!(check.ends_with("no longer asked for: `pg`"), "{check}");
    // A list that nobody can read says nothing about what it lost.
    let [check, _] = sizes(
        &[("package.json", "{\"dependencies\":{\"pg\":\"8\"}}")],
        &[],
        &[("package.json", "{\"dependencies\":{\"pg\":\"8\",}}")],
    );
    assert_eq!(check, "");
}
