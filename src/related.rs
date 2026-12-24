//! The tests that belong to a file or function, the closest first: tests that a note names with it,
//! tests that ran it, tests that changed with it, and tests that import and use it.
use crate::{
    codes::Code,
    graph::{Parsed, family, imports, is_from, read},
    header::Header,
    history,
    links::{Index, Link, Origin, Source},
    others,
    report::{Role, count, role},
    reports::{self, Place, some},
    snapshot::Snapshot,
    symbols::{Symbol, is_test, names},
    tools,
};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

const SHOWN: usize = 3;

/// Why a test file belongs to a place. Each reason is a link of its own.
#[derive(Default)]
pub struct Reasons {
    /// Names of the tests that ran it, and whether the code is still the same.
    pub ran: BTreeSet<String>,
    pub outdated: bool,
    /// Notes that name both.
    pub notes: BTreeSet<String>,
    /// How often it uses something from there. `None` if it does not import it.
    pub uses: Option<usize>,
    /// How often both changed in one commit.
    pub changed: usize,
    named: bool,
    /// A note about this place says that it guards it.
    guards: bool,
}

/// The test files of a place, the closest first. `into` are the links that lead there.
pub fn tests(
    files: &Snapshot,
    index: &Index,
    place: &Place,
    into: &[&Link],
) -> Vec<(String, Reasons)> {
    let mut all: BTreeMap<String, Reasons> = BTreeMap::new();
    let text = files.text(place.path).unwrap_or_default();
    if is_test(place.path) || names(place.path, "").is_none() {
        return Vec::new();
    }
    if files.worktree {
        for (test, path, line, current) in reports::tests(files) {
            // Loading a file runs the line with `def`, which is no call.
            let first = place.name.and(place.lines).map(|(a, _)| a);
            if path == place.path && place.holds(line) && Some(line) != first {
                let (file, name) = test.split_once('#').unwrap_or((&test, ""));
                let reasons = all.entry(file.to_owned()).or_default();
                reasons.ran.insert(name.to_owned());
                reasons.outdated |= !current;
            }
        }
    }
    // A history that cannot be read is reported with the facts.
    for (path, times) in history::tests(files, place.path, place.name).unwrap_or_default() {
        all.entry(path).or_default().changed = times;
    }
    for link in into {
        let note = files.text(&link.from).and_then(|t| Header::parse(t).ok());
        let Some((note, _)) = note else { continue };
        for other in index.from(&link.from).filter(|l| is_test(&l.to)) {
            let reasons = all.entry(other.to.clone()).or_default();
            reasons.notes.insert(note.code.clone());
            reasons.guards |= link.origin == Origin::Files && other.origin == Origin::Checks;
        }
    }
    let found = names(place.path, text).and_then(Result::ok);
    let found = found.map(|(found, _)| found).unwrap_or_default();
    let own: BTreeSet<_> = match place.name {
        Some(name) => BTreeSet::from([name]),
        None => {
            let public = |s: &&Symbol| s.kind != "module" && place.holds(s.lines.0);
            found
                .iter()
                .filter(public)
                .map(|s| s.name.as_str())
                .collect()
        }
    };
    let tests = files
        .texts()
        .filter(|(p, _)| is_test(p) && names(p, "").is_some());
    let tests = tests.filter(|(p, _)| family(p) == family(place.path));
    let tests = tests.filter(|(p, text)| is_from(&imports(text), p, place.path, &own));
    for Parsed { path, uses, .. } in read(tests.collect()) {
        let uses = uses
            .iter()
            .filter(|u| own.contains(u.name.as_str()))
            .count();
        // A test that only imports the file says nothing about one function in it.
        if uses > 0 || place.lines.is_none() {
            all.entry(path.to_owned()).or_default().uses = Some(uses);
        }
    }
    let stem = place
        .path
        .rsplit('/')
        .next()
        .and_then(|f| f.split('.').next());
    for (path, reasons) in &mut all {
        let name = path.rsplit('/').next().unwrap_or(path);
        reasons.named = stem.is_some_and(|s| s.len() > 2 && name.contains(s));
    }
    let mut rest: Vec<_> = all.into_iter().collect();
    rest.sort_by_key(|(_, r)| Reverse((r.uses.map(|n| n.min(1)), r.uses, r.changed)));
    let mut out = Vec::new();
    let mut take = |most: usize, rank: &dyn Fn(&Reasons) -> usize| {
        rest.sort_by_key(|(_, r)| Reverse(rank(r)));
        let good = rest.iter().take_while(|(_, r)| rank(r) > 0).count();
        out.extend(rest.drain(..good.min(most)));
    };
    // Two from history and one by its name found the right test most often.
    take(SHOWN, &|r| usize::from(r.guards));
    take(SHOWN, &|r| r.notes.len());
    take(SHOWN, &|r| if r.outdated { 0 } else { r.ran.len() });
    take(2, &|r| r.changed);
    take(1, &|r| usize::from(r.named));
    out.extend(rest);
    out
}

/// Whether a program gets this path as one argument, and never as an option. An agent may run the
/// command that it reads, and a file can have any name.
fn argument(path: &str) -> bool {
    others::plain(path) && !path.contains(' ') && !path.starts_with('-')
}

/// The name under which Cargo runs a file with tests. A file such as `tests/common/mod.rs` only
/// helps others.
fn target(path: &str) -> Option<&str> {
    let name = path.strip_prefix("tests/")?.strip_suffix(".rs")?;
    let name = name.strip_suffix("/main").unwrap_or(name);
    (!name.contains('/')).then_some(name)
}

/// The commands with which this repository checks its code, first those in its settings.
fn checks(files: &Snapshot) -> Vec<String> {
    let own = files.config.as_ref().and_then(|c| c.tools.get("checks"));
    let own = own.into_iter().flatten().cloned();
    own.chain(tools::checks(files)).collect()
}

/// The command that runs these tests, if one of `checks` shows how this repository runs tests. It
/// leaves out those that its program can't run. `units` adds the tests inside a file of Rust.
fn command(
    files: &Snapshot,
    checks: &[String],
    place: &Place,
    tests: &[&str],
    units: bool,
) -> Option<String> {
    let tests: Vec<_> = tests.iter().copied().filter(|t| argument(t)).collect();
    // A command in another folder needs other paths.
    checks.iter().find_map(|c| {
        if c.starts_with("(cd") {
            None
        } else if c.contains("pytest") && family(place.path) == "python" {
            let tests = tests.iter().filter(|t| family(t) == "python").copied();
            let tests: Vec<_> = tests.collect();
            (!tests.is_empty()).then(|| format!("{c} {}", tests.join(" ")))
        } else if c.contains(" FILES") && family(place.path) == "javascript" {
            argument(place.path).then(|| c.replace("FILES", place.path))
        } else if c == "cargo test" && family(place.path) == "rust" {
            let mut out = String::new();
            if units {
                // Cargo fails if it shall test a library that is not there.
                let lib = files.files.contains_key("src/lib.rs");
                out += if lib { " --lib --bins" } else { " --bins" };
            }
            for name in tests.iter().filter_map(|t| target(t)) {
                out += &format!(" --test {name}");
            }
            (!out.is_empty()).then(|| format!("cargo test{out}"))
        } else {
            None
        }
    })
}

/// The closest tests of a file and the command that runs only them. A test file is its own test.
pub(crate) fn to_run(files: &Snapshot, index: &Index, path: &str) -> (Vec<String>, Option<String>) {
    let place = Place {
        path,
        lines: None,
        name: None,
    };
    let checks = checks(files);
    if is_test(path) {
        // Cargo runs a file of tests in `src/` with the code around it.
        let units = path.starts_with("src/") && family(path) == "rust";
        let known = names(path, "").is_some();
        let command = command(files, &checks, &place, &[path], units).filter(|_| known);
        return (
            Vec::from_iter(command.is_some().then(|| path.to_owned())),
            command,
        );
    }
    let into: Vec<_> = index.to(path).collect();
    let all = tests(files, index, &place, &into).into_iter();
    let mut all: Vec<_> = all.map(|(test, _)| test).collect();
    // A helper of tests, or a test in another language, takes no place from one that can run.
    let runs = |t: &String| command(files, &checks, &place, &[t], false).is_some();
    let good: Vec<_> = all
        .iter()
        .filter(|t| runs(t))
        .take(SHOWN)
        .cloned()
        .collect();
    if !good.is_empty() {
        all = good;
    }
    all.truncate(SHOWN);
    let words: Vec<_> = all.iter().map(String::as_str).collect();
    let text = files.text(path).unwrap_or_default();
    let own = path.starts_with("src/") && text.contains("#[cfg(test)]");
    let command = command(files, &checks, &place, &words, own);
    (all, command)
}

/// The first current runbook with a command that runs tests of this language. Nobody has to name
/// all files of code in its header.
pub(crate) fn runbook<'a>(
    files: &'a Snapshot,
    path: &str,
    good: impl Fn(&str, &str, &Header) -> bool,
) -> Option<(&'a str, &'a str, Header)> {
    let _code = names(path, "")?;
    let programs: &[&str] = match family(path) {
        "rust" => &["cargo test", "cargo nextest"],
        "python" => &["pytest", "runtests.py", "manage.py test"],
        _ => &[
            "vitest",
            "jest",
            "npm test",
            "pnpm test",
            "yarn test",
            "bun test",
        ],
    };
    let runs = |text: &str| {
        let mut code = false;
        text.lines().any(|line| {
            let fence = line.trim_start().starts_with("```");
            code ^= fence;
            code && !fence && programs.iter().any(|p| line.contains(p))
        })
    };
    files.texts().find_map(|(note, text)| {
        let kind = Code::of_file(note).is_some_and(|c| c.kind == "110");
        if !kind || role(files, note) != Role::Note || !runs(text) {
            return None;
        }
        let (header, _) = Header::parse(text).ok()?;
        let on = header.status == "current" && good(note, text, &header);
        on.then_some((note, text, header))
    })
}

/// The part of an answer that names the tests of a place. Empty if none is known.
pub fn section(files: &Snapshot, index: &Index, place: &Place, into: &[&Link]) -> String {
    let all = tests(files, index, place, into);
    if all.is_empty() {
        return String::new();
    }
    let shown: Vec<_> = all.iter().take(SHOWN).collect();
    let mut out = match all.len() > shown.len() {
        true => format!("TESTS (the closest {} of {})\n", shown.len(), all.len()),
        false => format!("TESTS ({})\n", all.len()),
    };
    for (path, r) in &shown {
        let mut why = Vec::new();
        if !r.ran.is_empty() {
            let old = if r.outdated {
                ", before the last edit"
            } else {
                ""
            };
            why.push(format!(
                "{} ran it{old} [test-run]",
                some(r.ran.iter().map(String::as_str))
            ));
        }
        if !r.notes.is_empty() {
            why.push(format!(
                "named by {} [note]",
                some(r.notes.iter().map(String::as_str))
            ));
        }
        if r.changed > 0 {
            why.push(format!(
                "changed with it {} [git]",
                count(r.changed, "time")
            ));
        }
        match r.uses {
            Some(0) => why.push("imports it [code]".to_owned()),
            Some(n) => why.push(format!(
                "imports it and uses its names {} [code]",
                count(n, "time")
            )),
            None => {}
        }
        out += &format!("  {path}: {}\n", why.join("; "));
    }
    let paths: Vec<_> = shown.iter().map(|(p, _)| p.as_str()).collect();
    if let Some(command) = command(files, &checks(files), place, &paths, false) {
        out += &format!("  to run them: {command}\n");
    }
    out
}
