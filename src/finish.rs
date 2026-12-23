//! Looks at a finished change: whether the tests of the rules that it touches pass, and which
//! rules and tests it edited, skipped or removed.
use crate::{
    Result,
    header::Header,
    hook::RULES,
    links::{Index, Origin, Source},
    named::{Said, Test, run, skips, tests},
    report::{LEAD, Role, count, lead, role},
    snapshot::{File, Snapshot},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    time::Duration,
};

/// Lines in one part of the summary. A list that is longer is no longer read.
const SHOWN: usize = 8;

/// A rule that the change touches, with every test that names it.
pub struct Rule {
    pub path: String,
    code: String,
    /// Its first sentences.
    pub text: String,
    pub tests: Vec<(Test, Said)>,
    /// Names of tests that named it before and do not now.
    gone: Vec<String>,
    /// Stands for the texts that its tests can depend on.
    pub print: String,
}

/// Whether the tests of all touched rules are in order.
#[derive(Clone, Copy, PartialEq)]
pub enum Verdict {
    Good,
    /// None is known to be wrong, but at least one could not run.
    Open,
    Bad,
}

impl Rule {
    /// The tests that a finished change should have in order, and what is wrong with each.
    pub fn wrong(&self) -> Vec<(String, String)> {
        // Another test may have taken the place of one that is gone. The summary lists that.
        let gone = self.gone.iter().filter(|_| self.tests.is_empty());
        let gone = gone.map(|name| (name.clone(), "no longer names this rule, or is gone".into()));
        let said = self.tests.iter().filter_map(|(test, said)| {
            let what = match said {
                Said::Failed(why) => format!("failed: {why}"),
                Said::Skipped => "is skipped".into(),
                Said::DidNotRun(why) => format!("did not run: {why}"),
                Said::Passed | Said::Unknown(_) => return None,
            };
            Some((id(test), what))
        });
        gone.chain(said).collect()
    }
}

pub struct Finish {
    since: String,
    pub changed: Vec<String>,
    pub rules: Vec<Rule>,
    /// What a person should see first, one line each.
    first: Vec<String>,
    edited: BTreeSet<String>,
    new: Vec<String>,
}

/// How a test is written: `tests/pump.rs#starts_slowly`.
pub fn id(test: &Test) -> String {
    format!("{}#{}", test.path, test.name)
}

/// Text from the repository as one line that cannot end its own quotation.
pub(crate) fn plain(text: &str) -> String {
    let text = text.replace(|c: char| c.is_control() || c == '`', " ");
    let end = text.floor_char_boundary(LEAD);
    text[..end].trim().to_owned()
}

/// The words of a test without its comments, so that neither a new comment nor formatting counts.
fn code(text: &str) -> Vec<&str> {
    let comment = |l: &&str| l.starts_with("//") || l.starts_with('#') && !l.starts_with("#[");
    let lines = text.lines().map(str::trim).filter(|l| !comment(l));
    lines.flat_map(str::split_whitespace).collect()
}

/// The rules in force, by their path.
fn rules(files: &Snapshot) -> BTreeMap<&str, (Header, &str)> {
    let all = files.texts().filter(|(path, _)| {
        let kind = crate::codes::Code::of_file(path).map(|c| c.kind);
        kind.is_some_and(|k| RULES.contains(&k)) && role(files, path) == Role::Note
    });
    let all = all.filter_map(|(path, text)| Some((path, (Header::parse(text).ok()?.0, text))));
    all.filter(|(_, (h, _))| h.status == "current").collect()
}

/// The tests that name one of these codes.
fn naming(files: &Snapshot, codes: &[&String]) -> Vec<Test> {
    let names = |text: &str| codes.iter().any(|c| text.contains(c.as_str()));
    let sources = files
        .texts()
        .filter(|(p, t)| !p.ends_with(".md") && names(t));
    let all = sources.flat_map(|(path, text)| tests(path, text));
    all.filter(|t| names(&t.text)).collect()
}

/// The tests of a rule: those that name it, and those that it names under `checked_by`.
fn guards(files: &Snapshot, rule: &Header, codes: &[&String]) -> Vec<Test> {
    let mut all = naming(files, codes);
    for entry in &rule.checked_by {
        let Some((path, name)) = entry.rsplit_once('#') else {
            continue;
        };
        let found = tests(path, files.text(path).unwrap_or_default());
        let known: BTreeSet<_> = all.iter().map(id).collect();
        let found = found.into_iter().filter(|t| t.name == name);
        all.extend(found.filter(|t| !known.contains(&id(t))));
    }
    all
}

/// The files that differ between two versions.
pub(crate) fn changed(now: &Snapshot, before: &Snapshot) -> BTreeSet<String> {
    let paths: BTreeSet<_> = now.files.keys().chain(before.files.keys()).collect();
    let differs = |path: &&String| {
        now.exists(path) != before.exists(path) || now.text(path) != before.text(path)
    };
    paths.into_iter().filter(differs).cloned().collect()
}

/// Whether a file only explains something. Other text files can be part of a program, such as
/// `requirements.txt`.
pub(crate) fn explains(path: &str) -> bool {
    let kind = Path::new(path).extension().and_then(|e| e.to_str());
    kind.is_some_and(|k| ["md", "rst", "adoc"].contains(&k))
}

/// Stands for everything that a test can read here, except documents, unless some code names one.
fn code_print(now: &Snapshot) -> DefaultHasher {
    let mut print = DefaultHasher::new();
    let (documents, code): (Vec<_>, Vec<_>) = now.files.iter().partition(|(p, _)| explains(p));
    let mut read = false;
    let mut add = |path: &String, file: &File| {
        path.hash(&mut print);
        match &file.text {
            Ok(text) => text.hash(&mut print),
            // Too large or no text, but a test can still depend on it.
            Err(_) => {
                let known = now.root().join(path).metadata().ok();
                known.map(|m| (m.len(), m.modified().ok())).hash(&mut print);
            }
        }
    };
    for (path, file) in code {
        let text = file.text.as_deref().unwrap_or_default();
        read |= [".md", ".rst", ".adoc"].iter().any(|e| text.contains(e));
        add(path, file);
    }
    for (path, file) in documents.into_iter().filter(|_| read) {
        add(path, file);
    }
    print
}

/// Compares the checkout with an earlier version, and runs the tests of the touched rules. A rule
/// is left out if `passed` knows its path and print, because its tests passed on the same texts.
pub fn look(
    now: &Snapshot,
    before: &Snapshot,
    limit: Duration,
    passed: impl Fn(&str, &str) -> bool,
) -> Finish {
    let all_changed = changed(now, before);
    let changed: BTreeSet<_> = all_changed.iter().map(String::as_str).collect();
    let mut first = Vec::new();

    let (rules_before, rules_now) = (rules(before), rules(now));
    let ids: BTreeMap<_, _> = rules_now.values().map(|(h, t)| (h.id, (h, *t))).collect();
    for (old, text) in rules_before.values() {
        // The body alone, because a new link in the header changes no rule.
        let said = |t: &str| t.splitn(3, "---").nth(2).map(str::to_owned);
        let what = match ids.get(&old.id) {
            None => "no longer in force",
            Some((_, new)) if said(new) != said(text) => "edited",
            Some(_) => continue,
        };
        first.push(format!(
            "The rule {} is {what}: {}",
            old.code,
            plain(&old.title)
        ));
    }

    // An agent can turn anything into a rule, so a person should see each new one.
    let known: BTreeSet<_> = rules_before.values().map(|(h, _)| h.id).collect();
    for (new, _) in rules_now.values().filter(|(h, _)| !known.contains(&h.id)) {
        first.push(format!(
            "A new rule, {}. Did a person ask for it? {}",
            new.code,
            plain(&new.title)
        ));
    }

    // Tests by file and name, to compare them one by one.
    let mut old = BTreeMap::new();
    let mut new = BTreeMap::new();
    for path in &changed {
        for (files, all) in [(before, &mut old), (now, &mut new)] {
            for test in tests(path, files.text(path).unwrap_or_default()) {
                all.insert(id(&test), test);
            }
        }
    }
    let moved = new.iter().filter(|(id, _)| !old.contains_key(*id));
    let moved: BTreeSet<_> = moved.map(|(_, t)| t.name.as_str()).collect();
    let mut edited = BTreeSet::new();
    let (mut gone, mut skipped, mut other) = (Vec::new(), Vec::new(), Vec::new());
    for (name, test) in &old {
        let quoted = plain(name);
        match new.get(name) {
            None if moved.contains(test.name.as_str()) => {}
            None => gone.push(format!("A test is gone: `{quoted}`")),
            Some(now) if skips(&now.text) > skips(&test.text) => {
                skipped.push(format!("A test is now skipped: `{quoted}`"));
            }
            Some(now) if code(&now.text) != code(&test.text) => {
                other.push(format!("An earlier test was edited: `{quoted}`"));
                edited.insert(name.clone());
            }
            Some(_) => {}
        }
    }
    first.extend(skipped.into_iter().chain(gone).chain(other));
    let kept: BTreeSet<_> = now
        .texts()
        .filter(|(p, _)| changed.contains(p))
        .map(|(_, t)| t)
        .collect();
    let deleted = changed
        .iter()
        .filter(|p| before.exists(p) && !now.exists(p));
    // A file that only moved is still there.
    let deleted = deleted.filter(|p| before.text(p).is_none_or(|t| !kept.contains(t)));
    first.extend(deleted.map(|p| format!("A file is deleted: `{}`", plain(p))));

    let index = Index::build(now);
    let code = code_print(now);
    let mut found = Vec::new();
    for (path, (header, text)) in &rules_now {
        let codes: Vec<_> = std::iter::once(&header.code).chain(&header.was).collect();
        let old = rules_before.values().find(|(h, _)| h.id == header.id);
        let named = guards(now, header, &codes);
        let was = guards(before, old.map_or(header, |(h, _)| h), &codes);
        let governs = |o| matches!(o, Origin::Files | Origin::Checks);
        // Notes that mention each other govern no code of each other.
        let source = |p: &str| changed.contains(p) && !p.ends_with(".md");
        let touched = changed.contains(path)
            || index.from(path).any(|l| governs(l.origin) && source(&l.to))
            || index.to(path).any(|l| source(&l.from))
            || was.iter().any(|t| source(&t.path));
        if !touched {
            continue;
        }
        let gone = was
            .iter()
            .filter(|t| named.iter().all(|n| n.name != t.name));
        let gone = gone.map(id).collect();
        let files = index.from(path).filter(|l| governs(l.origin));
        let mut files: BTreeSet<_> = files.map(|l| l.to.as_str()).collect();
        files.extend(index.to(path).map(|l| l.from.as_str()));
        files.insert(path);
        let mut hasher = code.clone();
        for file in files {
            (file, now.text(file)).hash(&mut hasher);
        }
        let print = format!("{:016x}", hasher.finish());
        if !passed(path, &print) {
            found.push((path, header, *text, named, gone, print));
        }
    }
    let all: Vec<_> = found.iter().flat_map(|f| f.3.clone()).collect();
    let mut said = run(now, &all, limit).into_iter();
    let rules = found
        .into_iter()
        .map(|(path, header, text, named, gone, print)| Rule {
            path: (*path).to_owned(),
            code: header.code.clone(),
            text: lead(text, LEAD).unwrap_or_else(|| header.title.clone()),
            tests: named.into_iter().zip(said.by_ref()).collect(),
            gone,
            print,
        });
    Finish {
        since: before.commit.to_string()[..7].to_owned(),
        changed: all_changed.iter().cloned().collect(),
        rules: rules.collect(),
        first,
        edited,
        new: new
            .into_keys()
            .filter(|name| !old.contains_key(name))
            .collect(),
    }
}

/// Lists the first lines and counts the others.
pub(crate) fn list(out: &mut String, title: &str, lines: &[String]) -> bool {
    if lines.is_empty() {
        return false;
    }
    let _ = writeln!(out, "\n**{title}**\n");
    for line in lines.iter().take(SHOWN) {
        let _ = writeln!(out, "- {line}");
    }
    let more = lines.len().saturating_sub(SHOWN);
    if more > 0 {
        let _ = writeln!(out, "- and {more} more");
    }
    more > 0
}

impl Finish {
    fn verdict(&self) -> Verdict {
        let mut said = self.rules.iter().flat_map(|r| &r.tests);
        if self.rules.iter().any(|r| !r.wrong().is_empty()) {
            Verdict::Bad
        } else if said.any(|(_, said)| matches!(said, Said::Unknown(_))) {
            Verdict::Open
        } else {
            Verdict::Good
        }
    }

    /// What a reviewer should see first: tests of rules that are not in order, then rules, tests
    /// and files that were edited, skipped or removed.
    pub(crate) fn first(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut named = Vec::new();
        for rule in &self.rules {
            for (name, what) in rule.wrong() {
                let name = format!("`{}`", plain(&name));
                out.push(format!(
                    "For the rule {}, {name} {}",
                    rule.code,
                    plain(&what)
                ));
                named.push(name);
            }
        }
        // What is said about a rule's test needs no second line that says it is gone or skipped.
        let said = |l: &&String| l.starts_with("A test ") && named.iter().any(|n| l.contains(n));
        out.extend(self.first.iter().filter(|l| !said(l)).cloned());
        out
    }

    /// One page for the person who reviews the change.
    pub fn summary(&self) -> String {
        let mut out = format!(
            "{} changed since {}.\n",
            count(self.changed.len(), "file"),
            self.since
        );
        let (mut good, mut open, mut without) = (Vec::new(), Vec::new(), Vec::new());
        for rule in &self.rules {
            let passed = rule
                .tests
                .iter()
                .filter(|(_, s)| *s == Said::Passed)
                .count();
            for (test, said) in &rule.tests {
                if let Said::Unknown(why) = said {
                    open.push(format!(
                        "{}: `{}` ({})",
                        rule.code,
                        plain(&id(test)),
                        plain(why)
                    ));
                }
            }
            match rule.tests.is_empty() {
                true if rule.wrong().is_empty() => {
                    without.push(format!("{}: {}", rule.code, plain(&rule.text)));
                }
                false if passed == rule.tests.len() => good.push(format!(
                    "{}, {}: {}",
                    rule.code,
                    count(passed, "test"),
                    plain(&rule.text)
                )),
                _ => {}
            }
        }
        if !open.is_empty() {
            let _ = writeln!(
                out,
                "\nNot complete: {} of touched rules could not run, so nothing is known about them.",
                count(open.len(), "test")
            );
        }
        let new: Vec<_> = self.new.iter().map(|n| format!("`{}`", plain(n))).collect();
        let parts = [
            ("Look here first", self.first()),
            ("Touched rules whose tests pass", good),
            ("Touched rules that no test names", without),
            ("Tests that Undercar could not run", open),
            ("New tests", new),
        ];
        let mut long = false;
        for (title, lines) in &parts {
            long |= list(&mut out, title, lines);
        }
        if parts.iter().all(|(_, lines)| lines.is_empty()) {
            out += "No rule, earlier test or whole file was touched.\n";
        }
        if long {
            out += "\nThis is more than fits on one page. Smaller changes are easier to review.\n";
        }
        out
    }

    /// What an agent should hear before it stops, about these rules.
    pub fn message(&self, rules: &[&Rule]) -> String {
        let mut out =
            "Before you finish: a test that checks a rule of this repository did not pass.\n"
                .to_owned();
        for rule in rules.iter().take(SHOWN) {
            let _ = writeln!(
                out,
                "- {} \"{}\" ({})",
                rule.code,
                plain(&rule.text),
                rule.path
            );
            for (name, what) in rule.wrong().iter().take(SHOWN) {
                let edited = match self.edited.contains(name) {
                    true => ". This change edited that test",
                    false => "",
                };
                let _ = writeln!(out, "  {} {}{edited}", plain(name), plain(what));
            }
        }
        if rules.len() > SHOWN {
            let _ = writeln!(out, "and {} more rules", rules.len() - SHOWN);
        }
        out + "Fix the code or bring the test back. If the rule or the test is what is wrong, or this has another cause, leave it and say so in your report. You hear this once.\n"
    }
}

/// The summary of the checkout since it left the main branch or a named commit, and whether the
/// tests of all touched rules are in order.
pub fn summary(now: &Snapshot, since: Option<&str>, limit: Duration) -> Result<(String, Verdict)> {
    let before = Snapshot::at_in(now.root(), &now.base(since)?)?;
    let all = look(now, &before, limit, |_, _| false);
    Ok((all.summary(), all.verdict()))
}
