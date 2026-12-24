//! `undercar links` as a graph, as a way between two places, and with the tests of a file.
use std::{fs, process::Command};

struct Repo(tempfile::TempDir);

const NOTE: &str = "---\nid: 01a29fac-8bc0-713d-98dd-6c3d45a59a5c\ncode: XX-00-04-00-220-001\ntitle: \"How is a total rounded?\"\nstatus: current\nby: agent\n---\n\nRounding is in [a file](../../app/money.py) and tested in [another](../../tests/odd.py).\n";

impl Repo {
    fn new() -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(&["init", "--quiet"]);
        repo.write(".undercar.toml", "name = \"o/a\"\nproduct = \"XX\"\nnotes = \"notes\"\n\n[tools]\nchecks = [\"pytest -q\"]\n");
        repo.write(
            "app/money.py",
            "def total(x):\n    return cut(x)\n\ndef cut(x):\n    return x.save()\n",
        );
        repo.write("app/shop.py", "from app.money import total\nfrom app import tax\n\ndef buy():\n    return total(tax.add(1))\n");
        repo.write(
            "app/tax.py",
            "def add(x):\n    return x\n\ndef save():\n    pass\n",
        );
        repo.write("app/alone.py", "def nothing():\n    pass\n");
        repo.write(
            "tests/test_money.py",
            "from app.money import (\n    total,\n)\n\ndef test_total():\n    assert total(1)\n",
        );
        repo.write(
            "tests/test_shop.py",
            "from app.shop import buy\n\ndef test_buy():\n    buy()\n",
        );
        repo.write("tests/odd.py", "def helper(): pass\n");
        repo.write("notes/00-common/XX-00-04-00-220-001-rounded.md", NOTE);
        repo.commit("Add it");
        repo
    }

    fn write(&self, at: &str, text: &str) {
        let path = self.0.path().join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn git(&self, args: &[&str]) {
        let user = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let mut git = Command::new("git");
        let git = git.args(user).args(args).current_dir(self.0.path());
        assert!(git.status().unwrap().success());
    }

    fn commit(&self, subject: &str) {
        self.git(&["add", "."]);
        self.git(&["commit", "--quiet", "-m", subject]);
    }

    fn links(&self, args: &[&str]) -> (bool, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
        command.current_dir(self.0.path()).arg("links").args(args);
        command.env("UNDERCAR_HOME", self.0.path().join(".git/home"));
        let out = command.output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap() + &String::from_utf8_lossy(&out.stderr);
        (out.status.success(), text)
    }

    fn good(&self, args: &[&str]) -> String {
        let (good, text) = self.links(args);
        assert!(good, "{args:?}: {text}");
        text
    }
}

#[test]
fn a_graph_shows_what_is_around_a_place_and_what_it_cannot_tell() {
    let repo = Repo::new();
    let text = repo.good(&["app/money.py#total", "--dot"]);
    for want in [
        "\"app/money.py#total\" [root=true]",
        "\"app/shop.py#buy\" -> \"app/money.py#total\" [label=\"calls\"]",
        "\"app/money.py#total\" -> \"app/money.py#cut\" [label=\"calls\"]",
        "\"tests/test_money.py#test_total\" -> \"app/money.py#total\" [label=\"tests\"]",
    ] {
        assert!(text.contains(want), "{want}: {text}");
    }
    assert!(!text.contains("tax"), "{text}");
    // Only one `save` exists, but the object may be anything.
    let text = repo.good(&["app/money.py#cut", "--dot"]);
    assert!(
        !text.contains("#save") && text.contains("its calls to save"),
        "{text}"
    );
    let text = repo.good(&["app/tax.py#save", "--dot"]);
    assert!(
        text.contains("calls to some save in app/money.py"),
        "{text}"
    );

    // A file stands for all of its functions, and a note has its title.
    let text = repo.good(&["app/money.py", "--dot"]);
    assert!(
        text.contains("[label=\"XX-00-04-00-220-001 [current] How is a total rounded?\"]"),
        "{text}"
    );
    assert!(
        text.contains("-> \"app/money.py\" [label=\"cites\" source=\"note\" state=unchecked]"),
        "{text}"
    );
    assert!(!text.contains("#total"), "{text}");
    let far = repo.good(&["app/money.py", "--dot", "--depth", "2"]);
    assert!(
        far.contains("app/tax.py") && !text.contains("app/tax.py"),
        "{far}"
    );
    let whole = repo.good(&["--dot"]);
    assert!(
        whole.contains("\"app/shop.py\" -> \"app/money.py\""),
        "{whole}"
    );
}

#[test]
fn tags_choose_links() {
    let repo = Repo::new();
    let text = repo.good(&[
        "app/money.py",
        "--dot",
        "--tag",
        "calls,cites",
        "--tag",
        "current",
    ]);
    assert!(
        text.contains("\"calls\"") && !text.contains("\"cites\"") && !text.contains("\"tests\""),
        "{text}"
    );
    let text = repo.good(&["app/money.py", "--tag", "outdated"]);
    assert!(
        text.contains("IN (0)") && text.contains("1 link without these tags"),
        "{text}"
    );
    let (good, text) = repo.links(&["app/money.py", "--tag", "nice"]);
    assert!(
        !good && text.contains("no tag") && text.contains("unchecked"),
        "{text}"
    );
}

#[test]
fn a_way_says_whether_it_follows_the_links() {
    let repo = Repo::new();
    let text = repo.good(&["app/shop.py", "--to", "app/money.py#cut"]);
    let want = "app/shop.py#buy\n  -> calls (code, current), app/shop.py:5\napp/money.py#total\n  -> calls (code, current), app/money.py:2\napp/money.py#cut\n";
    assert!(
        text.contains(want) && text.contains("Every link leads"),
        "{text}"
    );
    let text = repo.good(&["app/money.py#cut", "--to", "app/shop.py"]);
    assert!(text.contains("read backwards"), "{text}");
    let text = repo.good(&["app/shop.py", "--to", "app/alone.py"]);
    assert!(
        text.contains("No way is known. That does not prove"),
        "{text}"
    );
}

#[test]
fn a_rule_that_names_many_tests_does_not_say_which_is_close() {
    let repo = Repo::new();
    repo.write("app/tax.py", "def add(x):\n    return x + 1\n");
    repo.write("tests/test_shop.py", "def test_buy():\n    pass\n");
    repo.commit("Add tax");
    let rule = |count: usize| {
        let all: Vec<_> = (0..count).map(|i| format!("tests/test_{i}.py")).collect();
        for path in &all {
            repo.write(path, "def test_it():\n    pass\n");
        }
        let code = "XX-00-04-00-220-009";
        repo.write(
            &format!("undercar/00-common/{code}-many.md"),
            &format!("---\nid: 01a29fac-8bc0-713d-98dd-6c3d45a59a59\ncode: {code}\ntitle: What must hold?\nby: agent\nstatus: current\nfiles: [app/tax.py]\nchecked_by: [{}]\n---\n\n# What must hold?\n\nEverything.\n", all.join(", ")),
        );
        let text = repo.good(&["app/tax.py"]);
        let (_, tests) = text.split_once("TESTS").unwrap_or_else(|| panic!("{text}"));
        tests.lines().nth(1).unwrap().to_owned()
    };
    // Three are few enough to be shown together.
    assert!(rule(3).contains("tests/test_0.py: named by XX"));
    assert!(rule(4).contains("tests/test_shop.py: changed with it"));
    // One that uses the file is closer too, also if it was written later.
    repo.commit("Keep the tests");
    repo.write("app/due.py", "def due(x):\n    return x\n");
    repo.commit("Add due");
    let test = "from app.due import due\n\ndef test_due():\n    assert due(1)\n";
    repo.write("tests/test_zero.py", test);
    let all = "tests/test_0.py, tests/test_1.py, tests/test_2.py, tests/test_3.py";
    let code = "XX-00-04-00-220-008";
    repo.write(
        &format!("undercar/00-common/{code}-due.md"),
        &format!("---\nid: 01a29fac-8bc0-713d-98dd-6c3d45a59a58\ncode: {code}\ntitle: What is due?\nby: agent\nstatus: current\nfiles: [app/due.py]\nchecked_by: [{all}]\n---\n\n# What is due?\n\nAll.\n"),
    );
    let text = repo.good(&["app/due.py"]);
    let (_, tests) = text.split_once("TESTS").unwrap();
    assert!(
        tests.lines().nth(1).unwrap().contains("test_zero.py"),
        "{text}"
    );
}

#[test]
fn the_closest_tests_come_with_their_reason_and_a_command() {
    let repo = Repo::new();
    let part = |text: String| {
        let (_, part) = text.split_once("TESTS").unwrap_or_default();
        part.split("FACTS").next().unwrap().to_owned()
    };
    let text = repo.good(&["app/money.py"]);
    assert_eq!(
        text.split_once("TESTS")
            .map(|(_, t)| t.split("FACTS").next().unwrap()),
        Some(
            " (2)\n  tests/odd.py: named by XX-00-04-00-220-001 [note]\n  tests/test_money.py: imports it and uses its names 1 time [code]\n  to run them: pytest -q tests/odd.py tests/test_money.py\n"
        )
    );
    // Only folders of tests make room for these, and no value of an option.
    for (own, short) in [
        ("pytest -q tests", "pytest -q"),
        (
            "uv run --project app pytest -v ./tests/ tests/odd.py",
            "uv run --project app pytest -v",
        ),
        ("pytest --cov app -c x tests", "pytest --cov app -c x"),
        (
            "tests/pytest -n 2 --rootdir=app app",
            "tests/pytest -n 2 --rootdir=app",
        ),
    ] {
        let settings = format!(
            "name = \"o/a\"\nproduct = \"XX\"\nnotes = \"notes\"\n\n[tools]\nchecks = [\"{own}\"]\n"
        );
        repo.write(".undercar.toml", &settings);
        let text = repo.good(&["app/money.py"]);
        let want = format!("to run them: {short} tests/odd.py tests/test_money.py\n");
        assert!(text.contains(&want), "{own}: {text}");
    }
    // A later change of both is a reason too.
    repo.write("app/tax.py", "def add(x):\n    return x + 1\n");
    repo.write(
        "tests/test_shop.py",
        "from app.shop import buy\n\ndef test_buy():\n    assert buy()\n",
    );
    repo.commit("Add tax");
    let text = part(repo.good(&["app/tax.py"]));
    assert!(
        text.contains("tests/test_shop.py: changed with it 1 time [git]"),
        "{text}"
    );
    assert_eq!(part(repo.good(&["tests/test_shop.py"])), "");
    // A recorded run is the best proof after a note.
    repo.write("coverage.json", r#"{"files": {"app/tax.py": {"executed_lines": [1, 2], "missing_lines": [], "contexts": {"1": [""], "2": ["tests/test_money.py::test_total|run"]}}}}"#);
    let text = part(repo.good(&["app/tax.py#add"]));
    assert!(
        text.starts_with(" (2)\n  tests/test_money.py: test_total ran it [test-run]"),
        "{text}"
    );
    let text = repo.good(&["app/tax.py", "--dot"]);
    assert!(
        text.contains("[label=\"tests\" source=\"test-run\"]"),
        "{text}"
    );
}
