//! The tests that belong to a file or function, the closest first: tests that a note names with it,
//! tests that ran it, tests that changed with it, and tests that import and use it.
use crate::{
    graph::{Parsed, family, imports, is_from, read},
    header::Header,
    history,
    links::{Index, Link, Source},
    report::count,
    reports::{self, Place, some},
    snapshot::Snapshot,
    symbols::{Symbol, names},
    tools,
    trace::is_test,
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
    let (counts, _) = history::tests(files, place.path, place.name).unwrap_or_default();
    for (path, times) in counts {
        all.entry(path).or_default().changed = times;
    }
    for link in into {
        let note = files.text(&link.from).and_then(|t| Header::parse(t).ok());
        let Some((note, _)) = note else { continue };
        for other in index.from(&link.from).filter(|l| is_test(&l.to)) {
            let reasons = all.entry(other.to.clone()).or_default();
            reasons.notes.insert(note.ata.clone());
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
    take(SHOWN, &|r| r.notes.len());
    take(SHOWN, &|r| if r.outdated { 0 } else { r.ran.len() });
    take(2, &|r| r.changed);
    take(1, &|r| usize::from(r.named));
    out.extend(rest);
    out
}

/// How often a test has to have changed with a file, and in how large a part of the file's changes
/// (one in this many), before Undercar names it without being asked. On 229 fixes of Django and
/// Nushell such a test was right in 76 of 100 cases. The next one was right in 10.
const TIMES: usize = 2;
const PART: usize = 5;

/// The test file that most often changed with this file, how often, and in how many changes.
/// `None` if that is too seldom to rely on it.
pub fn closest(files: &Snapshot, path: &str) -> Option<(String, usize, usize)> {
    if is_test(path) || names(path, "").is_none() {
        return None;
    }
    let (counts, all) = history::tests(files, path, None).ok()?;
    let most = |(name, times): &(String, usize)| (*times, Reverse(name.clone()));
    let (test, times) = counts.into_iter().max_by_key(most)?;
    (times >= TIMES && times * PART >= all).then_some((test, times, all))
}

/// The command that runs these tests, if the repository shows how it runs tests.
pub fn command(files: &Snapshot, place: &Place, tests: &[&str]) -> Option<String> {
    let own = files.config.as_ref().and_then(|c| c.tools.get("checks"));
    let guessed = tools::checks(files);
    let mut all = own.into_iter().flatten().chain(&guessed);
    // A command in another folder needs other paths.
    all.find_map(|c| {
        if c.starts_with("(cd") {
            None
        } else if c.contains("pytest") && family(place.path) == "python" {
            Some(format!("{c} {}", tests.join(" ")))
        } else if c.contains(" FILES") && family(place.path) == "javascript" {
            Some(c.replace("FILES", place.path))
        } else if c == "cargo test" && family(place.path) == "rust" {
            let name = |t: &&str| {
                t.strip_prefix("tests/")?
                    .strip_suffix(".rs")
                    .map(str::to_owned)
            };
            let names: Option<Vec<_>> = tests.iter().map(name).collect();
            let names = names?.into_iter().map(|n| format!(" --test {n}"));
            Some(format!("cargo test{}", names.collect::<String>()))
        } else {
            None
        }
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
    if let Some(command) = command(files, place, &paths) {
        out += &format!("  to run them: {command}\n");
    }
    out
}
