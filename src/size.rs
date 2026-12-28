//! How much code a change adds and really removes. Lines that only went to another place are
//! counted apart, because a file that moved looks like a large removal.
use crate::{
    finish::{changed, packages, plain},
    links::Source,
    near::{counts, is_code},
    report::count,
    snapshot::Snapshot,
    symbols::symbols,
};
use std::{
    collections::{BTreeMap, HashMap},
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

    /// Lines that were added, removed and only moved.
    fn count(&self) -> (usize, usize, usize) {
        let both = self.left.iter().filter(|(l, _)| tells(l));
        let moved = both.map(|(l, n)| self.came.get(l).copied().unwrap_or(0).min(*n));
        let moved: usize = moved.sum();
        let all = |of: &HashMap<_, usize>| of.values().sum::<usize>();
        (all(&self.came) - moved, all(&self.left) - moved, moved)
    }
}

/// The names that one version has more often than the other, in the order of the alphabet.
fn more(one: &BTreeMap<String, usize>, other: &BTreeMap<String, usize>) -> Vec<String> {
    let less = |(name, n): &(&String, &usize)| other.get(*name).copied().unwrap_or(0) < **n;
    one.iter().filter(less).map(|(n, _)| n.clone()).collect()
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
    let mut names = [BTreeMap::new(), BTreeMap::new()];
    let mut asked = [BTreeMap::new(), BTreeMap::new()];
    let (mut files, mut closed) = ((0, 0), 0);
    let all = changed(now, before);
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
        for (text, asked) in texts.iter().zip(&mut asked) {
            for package in packages(path, text) {
                *asked.entry(package).or_default() += 1;
            }
        }
        if !is_code(path) {
            continue;
        }
        if !counts(path) {
            tests.add(texts[0], texts[1]);
            continue;
        }
        product.add(texts[0], texts[1]);
        files.0 += usize::from(!before.exists(path));
        files.1 += usize::from(!now.exists(path));
        for (text, names) in texts.iter().zip(&mut names) {
            let found = symbols(path, text).and_then(Result::ok).unwrap_or_default();
            for symbol in found.into_iter().filter(|s| s.kind != "module") {
                *names.entry(symbol.name).or_default() += 1;
            }
        }
    }
    let mut out = Vec::new();
    for (what, lines) in [("code", &product), ("tests", &tests)] {
        let (added, removed, moved) = lines.count();
        if added + removed + moved == 0 {
            continue;
        }
        let mut text = format!(
            "{} of {what} added, {removed} removed",
            count(added, "line")
        );
        if moved > 0 {
            let _ = write!(text, ", {moved} only moved");
        }
        out.push(text);
    }
    let [old, new] = &names;
    let (gone, fresh) = (more(old, new), more(new, old));
    if files.0 + files.1 > 0 {
        out.push(format!(
            "{} of code new, {} gone",
            count(files.0, "file"),
            files.1
        ));
    }
    if !fresh.is_empty() {
        out.push(format!("{} new", count(fresh.len(), "name")));
    }
    if !gone.is_empty() {
        out.push(format!(
            "{} gone: {}",
            count(gone.len(), "name"),
            some(&gone)
        ));
    }
    let gone = more(&asked[0], &asked[1]);
    if !gone.is_empty() {
        out.push(format!("no longer asked for: {}", some(&gone)));
    }
    if closed > 0 {
        out.push(format!("{} of code not read", count(closed, "file")));
    }
    out
}
