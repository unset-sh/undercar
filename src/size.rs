//! How much code a change adds and really removes. Lines that only went to another place are
//! counted apart, because a file that moved looks like a large removal.
use crate::{
    finish::{changed, lists_well, packages, plain},
    links::Source,
    near::{counts, is_code},
    report::count,
    snapshot::Snapshot,
    symbols::symbols,
};
use std::{
    collections::{BTreeSet, HashMap},
    fmt::Write,
    hash::Hash,
};

/// Names that one line lists.
const NAMES: usize = 5;

/// How often each of them is there.
fn tally<T: Hash + Eq>(all: impl Iterator<Item = T>) -> HashMap<T, usize> {
    let mut out = HashMap::new();
    for one in all {
        *out.entry(one).or_default() += 1;
    }
    out
}

/// The lines of a file that say something, without the space around them.
fn lines(text: &str) -> HashMap<&str, usize> {
    tally(text.lines().map(str::trim).filter(|l| !l.is_empty()))
}

/// Whether two equal lines say that one of them moved. A lone bracket or `return x` is everywhere.
fn tells(line: &str) -> bool {
    line.chars().filter(|c| c.is_alphanumeric()).count() >= 12
}

/// Lines that left some files, and those that came into some.
#[derive(Default)]
struct Lines<'a> {
    left: HashMap<&'a str, usize>,
    came: HashMap<&'a str, usize>,
    moved: usize,
}

impl<'a> Lines<'a> {
    fn add(&mut self, old: &'a str, new: &'a str) {
        let (old, new) = (lines(old), lines(new));
        for (from, other, to) in [(&old, &new, &mut self.left), (&new, &old, &mut self.came)] {
            for (line, n) in from {
                let more = n.saturating_sub(other.get(line).copied().unwrap_or(0));
                if more > 0 {
                    *to.entry(line).or_default() += more;
                }
            }
        }
    }
}

/// Takes the lines out that left one place and came into another, and says how many.
fn matched<'a>(left: &mut HashMap<&'a str, usize>, came: &mut HashMap<&'a str, usize>) -> usize {
    let mut moved = 0;
    for (line, n) in left.iter_mut().filter(|(l, _)| tells(l)) {
        if let Some(there) = came.get_mut(line) {
            let both = (*n).min(*there);
            *n -= both;
            *there -= both;
            moved += both;
        }
    }
    moved
}

fn some(all: &[String]) -> String {
    let shown: Vec<_> = all
        .iter()
        .take(NAMES)
        .map(|n| format!("`{}`", plain(n)))
        .collect();
    match all.len().saturating_sub(NAMES) {
        0 => shown.join(", "),
        n => format!("{} and {n} more", shown.join(", ")),
    }
}

/// One sentence for each thing that a change made larger or smaller. Empty if it touches no code.
pub(crate) fn size(now: &Snapshot, before: &Snapshot) -> Vec<String> {
    let (mut product, mut tests) = (Lines::default(), Lines::default());
    let mut names = [BTreeSet::new(), BTreeSet::new()];
    let (mut files, mut closed, mut between) = ((0, 0), 0, 0);
    let mut lists = Vec::new();
    let all = changed(now, before);
    // A file that only got another path moved as a whole, also its shortest lines.
    let mut fresh: HashMap<&str, Vec<&str>> = HashMap::new();
    for path in all.iter().filter(|p| is_code(p) && !before.exists(p)) {
        if let Some(text) = now.text(path) {
            fresh.entry(text).or_default().push(path);
        }
    }
    let mut whole = BTreeSet::new();
    for path in all.iter().filter(|p| is_code(p) && !now.exists(p)) {
        let Some(text) = before.text(path) else {
            continue;
        };
        if let Some(new) = fresh.get_mut(text).and_then(Vec::pop) {
            let n = lines(text).values().sum::<usize>();
            match (counts(path), counts(new)) {
                (true, true) => product.moved += n,
                (false, false) => tests.moved += n,
                _ => between += n,
            }
            whole.extend([path.as_str(), new]);
        }
    }
    for path in &all {
        // A file that is too large or has a secret has no text here, which is no removal.
        if [before, now]
            .iter()
            .any(|v| v.exists(path) && v.text(path).is_none())
        {
            closed += usize::from(is_code(path));
            continue;
        }
        let texts = [before, now].map(|v| v.text(path).unwrap_or_default());
        if !packages(path, texts[0]).is_empty() {
            lists.push((path.as_str(), texts[0]));
        }
        if !is_code(path) {
            continue;
        }
        if !whole.contains(path.as_str()) {
            match counts(path) {
                true => product.add(texts[0], texts[1]),
                false => tests.add(texts[0], texts[1]),
            }
        }
        for (at, text) in texts.iter().enumerate() {
            let found = symbols(path, text).and_then(Result::ok).unwrap_or_default();
            let found = found.into_iter().filter(|s| s.kind != "module");
            names[at].extend(found.map(|s| (s.name, counts(path))));
        }
        if counts(path) {
            files.0 += usize::from(!before.exists(path));
            files.1 += usize::from(!now.exists(path));
        }
    }
    product.moved += matched(&mut product.left, &mut product.came);
    tests.moved += matched(&mut tests.left, &mut tests.came);
    let of = |at: usize, own: bool| -> BTreeSet<&String> {
        let some = names[at].iter().filter(|(_, is)| *is == own);
        some.map(|(name, _)| name).collect()
    };
    let (old, new) = (of(0, true), of(1, true));
    let (old_tests, new_tests) = (of(0, false), of(1, false));
    // The same line can be in a test by chance, so a name has to have gone the same way.
    let goes = |from: [&BTreeSet<_>; 2], to: [&BTreeSet<_>; 2]| {
        let left = from[0].difference(from[1]);
        left.into_iter()
            .any(|n| to[1].contains(n) && !to[0].contains(n))
    };
    if goes([&old, &new], [&old_tests, &new_tests]) {
        between += matched(&mut product.left, &mut tests.came);
    }
    if goes([&old_tests, &new_tests], [&old, &new]) {
        between += matched(&mut tests.left, &mut product.came);
    }
    let mut out = Vec::new();
    for (what, lines) in [("code", &product), ("tests", &tests)] {
        let all = |of: &HashMap<_, usize>| of.values().sum::<usize>();
        let (added, removed) = (all(&lines.came), all(&lines.left));
        if added + removed + lines.moved == 0 {
            continue;
        }
        let mut text = format!(
            "{} of {what} added, {removed} removed",
            count(added, "line")
        );
        if lines.moved > 0 {
            let _ = write!(text, ", {} only moved", lines.moved);
        }
        out.push(text);
    }
    if between > 0 {
        out.push(format!(
            "{} moved between code and tests",
            count(between, "line")
        ));
    }
    let gone = old
        .iter()
        .filter(|n| !new.contains(*n) && !new_tests.contains(*n));
    let gone: Vec<_> = gone.map(|n| (*n).clone()).collect();
    let known = |n: &&&String| old.contains(**n) || old_tests.contains(**n);
    let fresh = new.iter().filter(|n| !known(n)).count();
    if files.0 + files.1 > 0 {
        out.push(format!(
            "{} of code new, {} gone",
            count(files.0, "file"),
            files.1
        ));
    }
    if fresh > 0 {
        out.push(format!("{} new in these files", count(fresh, "name")));
    }
    if !gone.is_empty() {
        out.push(format!(
            "{} gone from these files: {}",
            count(gone.len(), "name"),
            some(&gone)
        ));
    }
    let gone = dropped(now, &lists);
    if !gone.is_empty() {
        out.push(format!("no longer asked for: {}", some(&gone)));
    }
    if closed > 0 {
        out.push(format!("{} of code not read", count(closed, "file")));
    }
    out
}

/// Packages in older lists that no list asks for now. A list that cannot be read may ask for each
/// that it names.
fn dropped(now: &Snapshot, lists: &[(&str, &str)]) -> Vec<String> {
    let mut gone: BTreeSet<_> = lists.iter().flat_map(|(p, t)| packages(p, t)).collect();
    for (path, text) in now.texts() {
        if gone.is_empty() {
            break;
        }
        if !lists_well(path, text) {
            gone.retain(|name| !text.contains(name.as_str()));
        }
        for package in packages(path, text) {
            gone.remove(&package);
        }
    }
    gone.into_iter().collect()
}
