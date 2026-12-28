//! Which files `links` and `check` connect with a change, and what they say about each.
use std::{fs, process::Command};

struct Repo(tempfile::TempDir);

impl Repo {
    fn new(files: &[(&str, &str)]) -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(&["init", "--quiet", "-b", "main"]);
        repo.commit(files);
        repo
    }

    fn git(&self, args: &[&str]) {
        let mut git = Command::new("git");
        git.current_dir(self.0.path());
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.com"]);
        git.args(["-c", "commit.gpgsign=false"]);
        assert!(git.args(args).status().unwrap().success(), "{args:?}");
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn commit(&self, files: &[(&str, &str)]) {
        for (path, text) in files {
            self.write(path, text);
        }
        self.git(&["add", "-A"]);
        self.git(&["commit", "--quiet", "-m", "x"]);
    }

    /// The section about connected files.
    fn connected(&self, args: &[&str]) -> String {
        let mut undercar = Command::new(env!("CARGO_BIN_EXE_undercar"));
        let out = undercar.current_dir(self.0.path()).args(args).output();
        let out = String::from_utf8(out.unwrap().stdout).unwrap();
        let Some(start) = out.find("CONNECTED") else {
            return String::new();
        };
        let lines = out[start..].lines().enumerate();
        let own = lines.take_while(|(at, l)| *at == 0 || l.starts_with("  "));
        own.map(|(_, l)| format!("{l}\n")).collect()
    }
}

#[test]
fn each_connection_says_where_it_comes_from() {
    let repo = Repo::new(&[
        (
            "src/pump.ts",
            "export function flow() { return 1; }\nexport function stop() {}\n",
        ),
        (
            "src/valve.ts",
            "import * as water from './pump.js';\nexport function open() { return water.flow(); }\n",
        ),
        (
            "src/house.ts",
            "import { open } from './valve';\nexport const house = () => open();\n",
        ),
        ("src/colour.py", "def paint():\n    return 'blue'\n"),
        ("src/bill.ts", "export const price = 3;\n"),
        (
            "src/tests/pump.test.ts",
            "import { flow } from '../pump';\nflow();\n",
        ),
        (
            "docs/decisions/0001-water.md",
            "Water is billed, see `src/pump.ts` and `src/bill.ts`.\n",
        ),
        ("src/meter.ts", "export const meter = 1;\n"),
    ]);
    for n in 2..4 {
        repo.commit(&[
            ("src/meter.ts", &format!("export const meter = {n};\n")),
            (
                "src/pump.ts",
                &format!("export function flow() {{ return {n}; }}\nexport function stop() {{}}\n"),
            ),
        ]);
    }
    let text = repo.connected(&["links", "src/pump.ts"]);
    for want in [
        "  src/valve.ts: uses flow of src/pump.ts [code]",
        "  src/meter.ts: changed together 3 times in 3 commits [git]\n",
        "  src/bill.ts: named together in docs/decisions/0001-water.md [record]\n",
        "  used by at least 1 file, and through them by 1 more\n",
    ] {
        assert!(text.contains(want), "{want:?} in {text}");
    }
    // The history speaks for every language.
    repo.commit(&[
        ("src/leak.go", "package leak\n"),
        ("src/pipe.go", "package pipe\n"),
    ]);
    let text = repo.connected(&["links", "src/pipe.go"]);
    assert!(
        text.contains("  src/leak.go: changed together 1 time in 1 commit"),
        "{text}"
    );
    let text = repo.connected(&["links", "src/pump.ts"]);
    // Tests have a list of their own, and similar text alone is called a guess.
    assert!(!text.contains("pump.test.ts"), "{text}");
    let guessed = text.lines().filter(|l| l.contains("only reads much like"));
    assert!(guessed.clone().all(|l| l.ends_with("[guess]")), "{text}");
    assert_eq!(guessed.count(), 2, "{text}");
}

#[test]
fn a_change_hears_about_files_that_it_left_alone() {
    let repo = Repo::new(&[
        (
            "src/pump.py",
            "def flow():\n    return 1\n\ndef stop():\n    return 0\n",
        ),
        (
            "src/valve.py",
            "from src.pump import flow\n\ndef open():\n    return flow()\n",
        ),
        (
            "src/tap.py",
            "from src.pump import stop\n\ndef close():\n    return stop()\n",
        ),
    ]);
    repo.git(&["switch", "--quiet", "-c", "work"]);
    repo.write(
        "src/pump.py",
        "def flow(speed):\n    return speed\n\ndef stop():\n    return 0\n",
    );
    let text = repo.connected(&["check", "--since", "main"]);
    assert!(
        text.contains("  src/valve.py: uses flow of src/pump.py [code]"),
        "{text}"
    );
    assert!(
        text.contains("  src/tap.py: uses other names of src/pump.py [code]"),
        "{text}"
    );
    assert!(text.contains("  used by at least 1 file\n"), "{text}");

    // What the change covers is not named again, and neither is what others did meanwhile.
    repo.write(
        "src/valve.py",
        "from src.pump import flow\n\ndef open():\n    return flow(2)\n",
    );
    let text = repo.connected(&["check", "--since", "main"]);
    assert!(!text.contains("valve.py:"), "{text}");
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "--quiet", "-m", "x"]);
    repo.git(&["switch", "--quiet", "main"]);
    repo.commit(&[(
        "src/tap.py",
        "from src.pump import stop\n\ndef close():\n    return stop() + 1\n",
    )]);
    repo.git(&["switch", "--quiet", "work"]);
    let text = repo.connected(&["check", "--since", "main"]);
    assert!(text.contains("  src/tap.py: uses other names"), "{text}");
    // Without a change of code there is nothing to say.
    repo.git(&["switch", "--quiet", "main"]);
    repo.write("README.md", "Hello\n");
    assert_eq!(repo.connected(&["check", "--since", "main"]), "");
}

#[test]
fn a_name_with_two_homes_is_no_fact() {
    let repo = Repo::new(&[
        ("src/disk.rs", "pub fn read() {}\npub fn sync() {}\n"),
        ("src/net.rs", "pub fn read() {}\n"),
        (
            "src/app.rs",
            "use crate::disk::{self, sync};\nuse crate::net::read;\npub fn go() {\n    read();\n    sync();\n}\n",
        ),
        (
            "src/log.rs",
            "use crate::disk;\npub fn note(file: File) {\n    file.read();\n}\n",
        ),
    ]);
    let text = repo.connected(&["links", "src/disk.rs#read"]);
    assert!(
        text.contains("src/app.rs: perhaps uses read of src/disk.rs [guess]"),
        "{text}"
    );
    assert!(!text.contains("used by at least"), "{text}");
    let text = repo.connected(&["links", "src/disk.rs#sync"]);
    assert!(
        text.contains("src/app.rs: uses sync of src/disk.rs [code]"),
        "{text}"
    );
    assert!(text.contains("used by at least 1 file\n"), "{text}");
}
