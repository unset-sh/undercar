//! `undercar trace` on small tests that fail, pass, crash, hang, or do not run.
//! They need cargo-llvm-cov and Python with coverage. CI has both. Elsewhere a test without
//! its recorder says so and passes.
use std::{fs, path::Path, process::Command};

fn repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    for (at, text) in files {
        let path = folder.path().join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        command.args(["-c", "user.name=t", "-c", "user.email=t@example.com"]);
        assert!(
            command
                .args(args)
                .current_dir(folder.path())
                .status()
                .unwrap()
                .success()
        );
    };
    git(&["init", "--quiet"]);
    git(&["add", "."]);
    git(&["commit", "--quiet", "-m", "x"]);
    folder
}

/// What `undercar trace` prints. An error is text too.
fn trace(root: &Path, options: &[&str], command: &[&str]) -> String {
    let mut trace = Command::new(env!("CARGO_BIN_EXE_undercar"));
    trace.arg("trace").args(options).arg("--").args(command);
    let out = trace.current_dir(root).output().unwrap();
    let bytes = if out.status.success() {
        out.stdout
    } else {
        out.stderr
    };
    String::from_utf8(bytes).unwrap()
}

fn has(program: &str, args: &[&str]) -> bool {
    let found = Command::new(program).args(args).output();
    let found = found.is_ok_and(|o| o.status.success());
    assert!(
        found || std::env::var_os("CI").is_none(),
        "CI needs {program}"
    );
    if !found {
        eprintln!("not tested: {program} {args:?} does not work here");
    }
    found
}

/// The paths and first lines of the functions that an answer lists.
fn listed(text: &str) -> Vec<&str> {
    let lines = text.lines().filter_map(|l| l.strip_prefix("  "));
    lines.map(|l| l.split_once("  ").unwrap().1).collect()
}

#[test]
fn rust_tests_leave_a_record_even_after_a_crash_or_a_hang() {
    if !has("cargo", &["llvm-cov", "--version"]) {
        return;
    }
    const LIB: &str = "\
pub fn total(prices: &[u32]) -> u32 { discount(prices.iter().sum()) }
fn discount(total: u32) -> u32 { total / 2 }
pub fn deep(n: u64) -> u64 { if n == 1 { 0 } else { deep(n + 2) + std::hint::black_box(1) } }
pub fn forever() { loop { std::hint::black_box(spin()); } }
fn spin() -> u8 { 1 }
pub fn total_that_nobody_calls() {}
";
    const TESTS: &str = "\
#[test] fn total_of_prices() { assert_eq!(shop::total(&[2, 2]), 4); }
#[test] fn overflows() { shop::deep(2); }
#[test] fn hangs() { shop::forever(); }
#[test] fn passes() {}
";
    let manifest = "[package]\nname = \"shop\"\nedition = \"2024\"\n";
    let repo = repo(&[
        ("Cargo.toml", manifest),
        (".gitignore", "target\nCargo.lock\n"),
        ("src/lib.rs", LIB),
        ("tests/shop.rs", TESTS),
    ]);
    let root = repo.path();
    let run = |options: &[&str], name: &str| trace(root, options, &["cargo", "test", name]);

    let text = run(&[], "total_of_prices");
    assert!(text.starts_with("The test failed after "), "{text}");
    assert!(text.contains("|  right: 4"), "{text}");
    let found = listed(&text);
    assert_eq!(found.len(), 2, "{text}");
    assert!(found[0].starts_with("pub fn total("), "{text}");
    assert!(found[1].starts_with("fn discount("), "{text}");
    assert_eq!(
        listed(&run(&["--limit", "1"], "total_of_prices")).len(),
        1,
        "{text}"
    );

    let text = run(&[], "overflows");
    assert!(text.starts_with("The test crashed (signal "), "{text}");
    assert_eq!(listed(&text).len(), 1, "{text}");
    assert!(text.contains("src/lib.rs:3-3  pub fn deep"), "{text}");

    let text = run(&["--timeout", "2"], "hangs");
    assert!(
        text.starts_with("The test did not end within 2 s"),
        "{text}"
    );
    assert_eq!(listed(&text).len(), 2, "{text}");

    let text = run(&[], "passes");
    assert!(text.starts_with("The test passed in "), "{text}");
    assert!(listed(&text).is_empty(), "{text}");
    let text = run(&[], "no_such_test");
    assert!(text.starts_with("No test ran."), "{text}");
    assert!(listed(&text).is_empty(), "{text}");

    fs::write(root.join("tests/shop.rs"), "#[test] fn a() { missing(); }").unwrap();
    let text = run(&[], "a");
    assert!(text.starts_with("The tests do not build"), "{text}");
    assert!(text.contains("cannot find function"), "{text}");
    assert!(listed(&text).is_empty(), "{text}");

    // The usual build is left as it was.
    let target = fs::read_dir(root.join("target")).unwrap();
    let names: Vec<_> = target.map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, ["undercar"]);
}

#[test]
fn python_tests_list_what_ran_within_them_first() {
    let new = "import coverage, sys; sys.exit(coverage.version_info < (7, 13))";
    if !has("python3", &["-c", new]) {
        return;
    }
    const SHOP: &str = "\
import os

def total(prices):
    return discount(sum(prices))

def discount(total):
    return total // 2

def connect_total_prices():
    return 1

def forever():
    while True:
        pass

def crash():
    os.abort()

def total_that_nobody_calls():
    pass
";
    const TESTS: &str = "\
import unittest, shop

class ShopTest(unittest.TestCase):
    def setUp(self):
        shop.connect_total_prices()
    def test_total_of_prices(self):
        self.assertEqual(shop.total([2, 2]), 4)
    def test_hangs(self):
        shop.forever()
    def test_crash(self):
        shop.crash()
    def test_passes(self):
        pass
";
    let repo = repo(&[("shop.py", SHOP), ("test_shop.py", TESTS)]);
    let root = repo.path();
    let run = |options: &[&str], name: &str| {
        let test = format!("test_shop.ShopTest.{name}");
        trace(root, options, &["python3", "-m", "unittest", &test])
    };

    let text = run(&[], "test_total_of_prices");
    assert!(text.starts_with("The test failed after "), "{text}");
    assert!(text.contains("AssertionError: 2 != 4"), "{text}");
    let want = [
        "def total(prices):",
        "def discount(total):",
        "def connect_total_prices():",
    ];
    assert_eq!(listed(&text), want, "{text}");
    assert!(text.contains("and 1 more only around it"), "{text}");

    let text = run(&["--timeout", "2"], "test_hangs");
    assert!(
        text.starts_with("The test did not end within 2 s"),
        "{text}"
    );
    assert_eq!(listed(&text)[0], "def forever():", "{text}");

    // A Python process that a signal ends saves nothing. The answer must not claim more.
    let text = run(&[], "test_crash");
    assert!(text.starts_with("The test crashed (signal 6)"), "{text}");
    assert!(
        text.contains("Nothing of this repository was recorded"),
        "{text}"
    );
    assert!(text.contains("shop.py\", line 17 in crash"), "{text}");
    assert_eq!(listed(&text)[0], "def crash():", "{text}");

    let text = run(&[], "test_passes");
    assert!(text.starts_with("The test passed in "), "{text}");
    assert!(listed(&text).is_empty(), "{text}");
    // Nothing stays behind.
    let names = fs::read_dir(root).unwrap();
    let names = names.map(|e| e.unwrap().file_name().into_string().unwrap());
    let mut left: Vec<_> = names.filter(|n| n != "__pycache__").collect();
    left.sort();
    assert_eq!(left, [".git", "shop.py", "test_shop.py"]);
}

#[test]
fn other_commands_are_refused_with_a_reason() {
    let repo = repo(&[("a.txt", "a")]);
    for (command, reason) in [
        (["make", "test"], "trace knows cargo test"),
        (["cargo", "run"], "trace runs cargo test"),
    ] {
        let text = trace(repo.path(), &[], &command);
        assert!(text.contains(reason), "{text}");
    }
}
