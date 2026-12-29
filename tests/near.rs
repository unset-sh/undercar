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
    // It imports the file too, but nothing in it that changed.
    assert!(!text.contains("src/tap.py: uses"), "{text}");
    let rest = "  use a file that changed, and as far as Undercar sees nothing in it that did: ";
    assert!(
        text.contains(&format!("{rest}src/tap.py [code]\n")),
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
    assert!(text.contains("src/tap.py [code]"), "{text}");
    // Without a change of code there is nothing to say.
    repo.git(&["switch", "--quiet", "main"]);
    repo.write("README.md", "Hello\n");
    assert_eq!(repo.connected(&["check", "--since", "main"]), "");
}

#[test]
fn a_name_with_two_homes_is_no_fact() {
    let repo = Repo::new(&[
        ("src/lib.rs", "mod app;\nmod disk;\nmod log;\nmod net;\n"),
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
    assert!(!text.contains("src/app.rs: uses"), "{text}");
    assert!(
        text.contains("src/log.rs: perhaps uses read of src/disk.rs [guess]"),
        "{text}"
    );
    assert!(
        text.contains("  perhaps used by at least 1 file, where"),
        "{text}"
    );
    assert!(!text.contains("  used by at least"), "{text}");
    let text = repo.connected(&["links", "src/disk.rs#sync"]);
    assert!(
        text.contains("src/app.rs: uses sync of src/disk.rs [code]"),
        "{text}"
    );
    assert!(text.contains("used by at least 1 file\n"), "{text}");
}

#[test]
fn a_package_that_is_called_like_a_file_is_not_that_file() {
    let repo = Repo::new(&[
        ("src/url.ts", "export function parse() {}\n"),
        (
            "src/web.ts",
            "import { parse } from 'url';\nexport const at = parse('/');\n",
        ),
        ("app/logging.py", "def getLogger():\n    pass\n"),
        (
            "app/jobs.py",
            "\"\"\"Text\nfrom app.logging import getLogger\n\"\"\"\nfrom logging import getLogger\nlog = getLogger()\n",
        ),
        ("src/lib.rs", "mod path;\nmod user;\n"),
        ("src/path.rs", "pub struct Path;\n"),
        ("src/user.rs", "use std::path::Path;\nfn go(_: &Path) {}\n"),
    ]);
    for file in ["src/url.ts", "app/logging.py"] {
        let text = repo.connected(&["links", file]);
        assert!(!text.contains("[code]"), "{text}");
        assert!(!text.contains("used by"), "{text}");
    }
    let text = repo.connected(&["links", "src/path.rs"]);
    assert!(!text.contains("src/user.rs: uses"), "{text}");
}

#[test]
fn imports_lead_to_the_file_that_has_the_name() {
    let repo = Repo::new(&[
        ("package.json", "{\"workspaces\": [\"web\", \"shop\"]}"),
        (
            "web/package.json",
            "{\"name\": \"@water/web\", \"dependencies\": {}}",
        ),
        ("web/src/index.ts", "export * from './pump';\n"),
        (
            "web/src/pump.ts",
            "export function flow() {}\nexport const LEVEL = 3;\n",
        ),
        (
            "shop/a.ts",
            "import { flow as run } from '@water/web';\nrun();\n",
        ),
        (
            "shop/b.ts",
            "export const go = async () => { const { LEVEL } = await import('../web/src/pump'); return LEVEL; };\n",
        ),
        (
            "shop/c.js",
            "const pump = require('../web/src/pump.js');\npump.flow();\n",
        ),
        ("core/Cargo.toml", "[package]\nname = \"water-core\"\n"),
        ("core/src/lib.rs", "mod tank;\npub use tank::fill;\n"),
        ("core/src/tank.rs", "pub fn fill() {}\n"),
        (
            "tool/src/main.rs",
            "fn main() {\n    water_core::fill();\n}\n",
        ),
        ("jobs/__init__.py", "from .clean import sweep\n"),
        ("jobs/clean.py", "def sweep():\n    pass\n"),
        ("jobs/run.py", "from . import clean\nclean.sweep()\n"),
        ("start.py", "import jobs as all\nall.sweep()\n"),
    ]);
    for (file, wants) in [
        (
            "web/src/pump.ts",
            &[
                "shop/a.ts: uses flow of",
                "shop/b.ts: uses LEVEL of",
                "shop/c.js: uses flow of",
            ][..],
        ),
        ("core/src/tank.rs", &["tool/src/main.rs: uses fill of"]),
        (
            "jobs/clean.py",
            &["jobs/run.py: uses sweep of", "start.py: uses sweep of"],
        ),
    ] {
        let text = repo.connected(&["links", file]);
        for want in wants {
            assert!(text.contains(want), "{want:?} in {text}");
        }
    }
}

#[test]
fn what_is_gone_names_those_that_still_use_it() {
    let repo = Repo::new(&[
        (
            "src/pump.ts",
            "export function flow() {}\nexport function stop() {}\n",
        ),
        ("src/tap.ts", "import { flow } from './pump';\nflow();\n"),
        (
            "src/price.ts",
            "export const price = 1;\nexport function pay() {}\n",
        ),
        (
            "src/shop.ts",
            "import { price } from './price';\nconsole.log(price);\n",
        ),
        ("src/old.ts", "export function old() {}\n"),
        ("src/last.ts", "import { old } from './old';\nold();\n"),
    ]);
    repo.git(&["switch", "--quiet", "-c", "work"]);
    repo.write(
        "src/pump.ts",
        "export function flux() {}\nexport function stop() {}\n",
    );
    repo.write(
        "src/price.ts",
        "export const price = 2;\nexport function pay() {}\n",
    );
    fs::remove_file(repo.0.path().join("src/old.ts")).unwrap();
    let text = repo.connected(&["check", "--since", "main"]);
    for want in [
        "src/tap.ts: uses flow of src/pump.ts [code]",
        "src/shop.ts: uses price of src/price.ts [code]",
        "src/last.ts: uses old of src/old.ts [code]",
        "used by at least 3 files",
    ] {
        assert!(text.contains(want), "{want:?} in {text}");
    }
}

#[test]
fn a_record_names_files_from_its_own_folder() {
    let repo = Repo::new(&[
        (
            "a/README.md",
            "See [one](./one.go) and [two](../b/two.go).\n",
        ),
        ("a/one.go", "package a\n"),
        ("b/two.go", "package b\n"),
        ("one.go", "package main\n"),
    ]);
    let text = repo.connected(&["links", "a/one.go"]);
    assert!(
        text.contains("  b/two.go: named together in a/README.md [record]"),
        "{text}"
    );
    assert!(!text.contains("  one.go: named"), "{text}");
}

#[test]
fn a_shortened_history_does_not_connect_every_file() {
    let repo = Repo::new(&[("a.go", "package a\n"), ("b.go", "package b\n")]);
    repo.commit(&[("c.go", "package c\n")]);
    let short = Repo(tempfile::tempdir().unwrap());
    let from = format!("file://{}", repo.0.path().display());
    short.git(&["clone", "--quiet", "--depth=1", &from, "."]);
    let text = short.connected(&["links", "a.go"]);
    assert!(!text.contains("[git]"), "{text}");
}

#[test]
fn a_name_is_followed_through_files_that_pass_it_on() {
    let repo = Repo::new(&[
        (
            "a.ts",
            "export function flow() {}\nexport function stop() {}\nexport default function Pump() {}\n",
        ),
        ("index.ts", "export * from './a';\n"),
        ("p.ts", "export { flow } from './a';\n"),
        ("q.ts", "import { stop } from './a';\nexport { stop };\n"),
        ("r.ts", "export * from './p';\nexport * from './q';\n"),
        ("u1.ts", "import { flow } from './index';\nflow();\n"),
        ("u2.ts", "import { flow } from './r';\nflow();\n"),
        ("u3.ts", "import { stop } from './r';\nstop();\n"),
        ("u4.ts", "import Pump from './a';\nPump();\n"),
        ("u5.ts", "import x = require('./a');\nx.flow();\n"),
        // The name comes from another file, or from a parameter.
        ("other.ts", "export function flow() {}\n"),
        (
            "mixed.ts",
            "export * from './a';\nexport { flow } from './other';\n",
        ),
        ("not1.ts", "import { flow } from './mixed';\nflow();\n"),
        (
            "last.ts",
            "export * from './p';\nexport function flow() {}\n",
        ),
        ("not3.ts", "import { flow } from './last';\nflow();\n"),
        (
            "not4.ts",
            "import * as pump from './a';\nfor (const pump of all) pump.flow();\n",
        ),
        (
            "not5.ts",
            "import * as pump from './a';\nexport function g({ pump }: Room) { pump.flow(); }\n",
        ),
        (
            "not2.ts",
            "import * as pump from './a';\nexport function g(pump: Bus) { pump.flow(); }\n",
        ),
    ]);
    repo.git(&["switch", "--quiet", "-c", "work"]);
    repo.write("a.ts", "export function flux() {}\n");
    let changed = repo.connected(&["check", "--since", "main"]);
    for want in [
        "u1.ts: uses flow of a.ts [code]",
        "u4.ts: uses a.ts [code]",
        "used by at least 7 files",
    ] {
        assert!(changed.contains(want), "{want:?} in {changed}");
    }
    for name in ["flow", "stop"] {
        repo.git(&["checkout", "--quiet", "--", "a.ts"]);
        let text = repo.connected(&["links", &format!("a.ts#{name}")]);
        let users = ["used by at least 4 files", "used by at least 2 files"];
        let want = users[usize::from(name == "stop")];
        assert!(text.contains(want), "{want:?} in {text}");
        for not in 1..=5 {
            let not = format!("not{not}.ts: uses flow");
            assert!(!text.contains(&not), "{not:?} in {text}");
        }
    }
}

#[test]
fn a_copy_of_a_public_package_is_not_that_package() {
    let repo = Repo::new(&[
        (
            "package.json",
            r#"{"dependencies": {"react": "^18.0.0"}, "workspaces": ["packages/*", "fixtures/*"]}"#,
        ),
        (
            "fixtures/react/package.json",
            r#"{"name": "react", "version": "19.0.0"}"#,
        ),
        ("packages/pump/package.json", r#"{"name": "@water/pump"}"#),
        ("packages/pump/index.js", "export function flow() {}\n"),
        (
            "src/own.js",
            "import { flow } from '@water/pump';\nflow();\n",
        ),
        ("fixtures/react/index.js", "export function useState() {}\n"),
        (
            "src/app.js",
            "import { useState } from 'react';\nuseState();\n",
        ),
        ("src/__init__.py", ""),
        ("src/logging.py", "def getLogger():\n    pass\n"),
        ("src/app.py", "import logging\nlogging.getLogger()\n"),
    ]);
    for file in ["fixtures/react/index.js", "src/logging.py"] {
        let text = repo.connected(&["links", file]);
        assert!(!text.contains("[code]"), "{text}");
    }
    let text = repo.connected(&["links", "packages/pump/index.js"]);
    assert!(text.contains("src/own.js: uses flow of"), "{text}");
}

#[test]
fn rust_paths_count_in_macros_and_before_the_file_is_named() {
    let repo = Repo::new(&[
        (
            "src/lib.rs",
            "use pump::flow;\nmod pump;\nmod tap;\npub fn go() {\n    flow();\n}\n",
        ),
        (
            "src/pump.rs",
            "pub struct Pump;\nimpl Pump {\n    pub fn new() -> Self {\n        Self\n    }\n}\npub fn flow() {}\n",
        ),
        (
            "src/tap.rs",
            "use crate::pump::Pump;\nfn t() {\n    assert_eq!(crate::pump::flow(), ());\n    Pump::new();\n}\n",
        ),
    ]);
    let text = repo.connected(&["links", "src/pump.rs#flow"]);
    assert!(text.contains("src/lib.rs: uses flow of"), "{text}");
    assert!(text.contains("src/tap.rs: uses flow of"), "{text}");
    let text = repo.connected(&["links", "src/pump.rs#new"]);
    assert!(text.contains("src/tap.rs: uses Pump::new of"), "{text}");
    // Another type there has a function of the same name.
    let more = "pub struct Tap;\nimpl Tap {\n    pub fn new() -> Self {\n        Tap\n    }\n}\n";
    let old = std::fs::read_to_string(repo.0.path().join("src/pump.rs")).unwrap();
    repo.write("src/pump.rs", &(old + more));
    let text = repo.connected(&["check", "--since", "main"]);
    assert!(!text.contains("uses new"), "{text}");
    assert!(!text.contains("::new"), "{text}");
    // One odd file must not stop the answer for all others.
    let deep = format!(
        "use {}x{};\nfn a() {{}}\n",
        "a::{".repeat(3000),
        "}".repeat(3000)
    );
    repo.write("src/deep.rs", &deep);
    let text = repo.connected(&["links", "src/pump.rs#flow"]);
    assert!(text.contains("src/lib.rs: uses flow of"), "{text}");
}

#[test]
fn a_function_with_the_name_of_its_file_hides_no_other() {
    let repo = Repo::new(&[
        ("Cargo.toml", "[package]\nname = \"water\"\n"),
        ("src/lib.rs", "pub mod pump;\npub mod valve;\n"),
        (
            "src/pump.rs",
            "pub fn pump() {}\npub fn stop() {}\npub fn wait() {}\n",
        ),
        (
            "src/main.rs",
            "use water::pump;\nfn main() {\n    pump::pump();\n    pump::stop();\n}\n",
        ),
        (
            "src/valve.rs",
            "use crate::pump::{self, pump};\npub fn open() {\n    pump();\n    pump::stop();\n}\n",
        ),
    ]);
    let stop = repo.connected(&["links", "src/pump.rs#stop"]);
    assert!(stop.contains("src/main.rs: uses stop of"), "{stop}");
    assert!(stop.contains("src/valve.rs: uses stop of"), "{stop}");
    assert!(stop.contains("used by at least 2 files"), "{stop}");
    let wait = repo.connected(&["links", "src/pump.rs#wait"]);
    assert!(!wait.contains("src/main.rs: uses"), "{wait}");
    assert!(!wait.contains("used by at least"), "{wait}");
}

#[test]
fn a_file_that_uses_other_names_is_not_left_out_in_silence() {
    // More users of one name than the list has room for, and one of a name that is passed on.
    let user = |n: usize| {
        let text = format!("use crate::pump::flow;\npub fn go{n}() {{\n    flow();\n}}\n");
        (format!("src/user{n}.rs"), text)
    };
    let users: Vec<_> = (0..9).map(user).collect();
    let mut files = vec![
        (
            "src/lib.rs",
            "pub mod pump;\npub mod inner;\npub mod zebra;\n",
        ),
        (
            "src/pump.rs",
            "pub use crate::inner::Valve;\npub fn flow() {}\n",
        ),
        ("src/inner.rs", "pub struct Valve;\n"),
        (
            "src/zebra.rs",
            "use crate::pump::{Valve, flow};\npub fn open(_: Valve) {\n    flow();\n}\n",
        ),
    ];
    files.extend(users.iter().map(|(p, t)| (p.as_str(), t.as_str())));
    let repo = Repo::new(&files);
    repo.write("src/pump.rs", "pub fn flow() {}\n");
    let text = repo.connected(&["check", "--since", "HEAD"]);
    assert!(
        text.contains("nothing in it that did: src/zebra.rs, src/user0.rs"),
        "{text}"
    );
}

#[test]
fn a_name_with_two_imports_is_no_fact() {
    let repo = Repo::new(&[
        (
            "src/lib.rs",
            "pub mod pump;\npub mod shape;\npub mod user;\n",
        ),
        ("src/pump.rs", "pub fn pump() {}\npub fn stop() {}\n"),
        ("src/shape.rs", "pub mod pump {\n    pub fn stop() {}\n}\n"),
        (
            "src/user.rs",
            "pub fn a() {\n    use crate::pump;\n    pump::pump();\n}\npub fn b() {\n    use crate::shape::pump;\n    pump::stop();\n}\n",
        ),
    ]);
    let text = repo.connected(&["links", "src/pump.rs#stop"]);
    assert!(!text.contains("src/user.rs: uses stop"), "{text}");
    assert!(!text.contains("used by at least"), "{text}");
    // A function of that name has no parts, so only the file can be meant.
    repo.write("src/shape.rs", "pub fn pump() {}\n");
    let text = repo.connected(&["links", "src/pump.rs#stop"]);
    assert!(text.contains("src/user.rs: uses stop"), "{text}");
}

#[test]
fn a_path_that_only_the_settings_explain_stays_a_guess() {
    let repo = Repo::new(&[
        (
            "web/src/Button.ts",
            "export function size() { return 1; }\nexport function color() { return 2; }\n",
        ),
        (
            "admin/src/page.ts",
            "import { size } from '@/Button';\nexport const a = size();\n",
        ),
    ]);
    repo.write(
        "web/src/Button.ts",
        "export function size() { return 1; }\nexport function color() { return 3; }\n",
    );
    let text = repo.connected(&["check", "--since", "HEAD"]);
    assert!(!text.contains("use a file that changed"), "{text}");
}
