//! Looks at a finished change: whether the tests of the rules that it touches pass, and which
//! rules and tests it edited, skipped or removed.
use crate::{
    codes::Code,
    guides::is_code,
    header::Header,
    history::{began, text_at},
    hook::RULES,
    links::{Index, Origin, Source, matching},
    named::{Away, Said, Test, run, skipped_groups, skips, tests},
    report::{LEAD, Role, lead, role},
    snapshot::Snapshot,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    time::{Duration, Instant, SystemTime},
};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

/// Lines in one part of the summary. A list that is longer is no longer read.
const SHOWN: usize = 8;

/// A rule that the change touches, with every test that names it.
pub struct Rule {
    pub path: String,
    pub(crate) code: String,
    /// Its first sentences.
    pub text: String,
    pub tests: Vec<(Test, Said)>,
    /// Stands for the rule, the files that it names, its tests and what the build needs.
    pub version: String,
    /// Names of tests that named it before and do not now.
    gone: Vec<String>,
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
    pub changed: Vec<String>,
    pub rules: Vec<Rule>,
    /// What a person should see first.
    pub(crate) first: Vec<Point>,
    /// Earlier tests that say something else now, by the name that `id` writes.
    pub(crate) edited: BTreeSet<String>,
    altered: Vec<Test>,
    pub(crate) new: Vec<Test>,
}

/// Why something needs eyes. The order is the one on the page.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Why {
    RuleEdited,
    RuleGone,
    RuleNew,
    TestSkipped,
    TestGone,
    TestEdited,
    /// It checks all that it did, and more.
    TestExtended,
    /// A test of the rule, decision or other note was edited or is gone, and its text is as before.
    NoteKept,
    FileGone,
    Data,
    Package,
    Automatic,
    Checks,
}

/// Something in the change that a person should see.
pub(crate) struct Point {
    pub(crate) why: Why,
    /// The rule with its title, the test, the file or the package.
    pub(crate) what: String,
    pub(crate) path: String,
    /// First and last line, in the old version if it is gone.
    pub(crate) lines: Option<(usize, usize)>,
}

impl Why {
    pub(crate) fn gone(self) -> bool {
        matches!(self, Self::RuleGone | Self::TestGone | Self::FileGone)
    }

    /// What it means for the person who decides.
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::RuleEdited => "**A rule was edited,** and every agent follows it",
            Self::RuleGone => "**A rule no longer counts,** so agents stop following it",
            Self::RuleNew => {
                "**A new rule,** which every agent will follow. Did a person ask for it?"
            }
            Self::TestSkipped => "**A test is switched off,** so nothing notices if this breaks",
            Self::TestGone => "**A test was removed,** so nothing may notice if this breaks",
            Self::TestEdited => {
                "**An earlier test was changed,** so it may allow what it caught before"
            }
            Self::TestExtended => "**An earlier test checks more**",
            Self::NoteKept => {
                "**A test was changed or removed, but not the note that it checked.** Is the note still right?"
            }
            Self::FileGone => "**A file was deleted**",
            Self::Data => "**Stored data changes,** which can be hard to undo",
            Self::Package => "**New code from outside** comes in",
            Self::Automatic => "**What runs by itself** was changed",
            Self::Checks => "**The settings of a check were changed,** so it may let more through",
        }
    }
}

impl Point {
    /// The line for a second agent.
    fn line(&self) -> String {
        let what = plain(&self.what);
        let rule = |state: &str| match what.split_once(": ") {
            Some((code, title)) => format!("The rule {code} is {state}: {title}"),
            None => format!("The rule {what} is {state}"),
        };
        match self.why {
            Why::RuleEdited => rule("edited"),
            Why::RuleGone => rule("no longer in force"),
            Why::RuleNew => match what.split_once(": ") {
                Some((code, title)) => {
                    format!("A new rule, {code}. Did a person ask for it? {title}")
                }
                None => format!("A new rule, {what}. Did a person ask for it?"),
            },
            Why::TestSkipped => format!("A test is now skipped: `{what}`"),
            Why::TestGone => format!("A test is gone: `{what}`"),
            Why::TestEdited | Why::TestExtended => format!("An earlier test was edited: `{what}`"),
            Why::NoteKept => format!(
                "A test was edited or is gone, and the note that it checked is as before. Is the note still right? {what}"
            ),
            Why::FileGone => format!("A file is deleted: `{what}`"),
            Why::Data => format!("Stored data changes, which can be hard to undo: `{what}`"),
            Why::Package => format!("A new package: `{what}` in `{}`", plain(&self.path)),
            Why::Checks => format!("The settings of a check were changed: `{what}`"),
            Why::Automatic => format!("What runs by itself was changed: `{what}`"),
        }
    }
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

/// A test without the marks that switch it off.
fn unmarked(text: &str) -> String {
    let mark = |l: &&str| {
        let line = l.trim_start();
        line.starts_with("#[ignore") || line.starts_with('@') && line.contains("skip")
    };
    let lines: Vec<_> = text.lines().filter(|l| !mark(l)).collect();
    let text = lines.join("\n").replace(".skip(", "(");
    let first = text.replacen("xit(", "it(", 1);
    first.replacen("xtest(", "test(", 1)
}

/// Whether most words of a test are still there, such as after a move to another file.
fn alike(now: &str, before: &str) -> bool {
    let mut left = code(now);
    let old = code(before);
    let found = old.iter().filter(|w| {
        let at = left.iter().position(|l| l == *w);
        at.map(|i| left.swap_remove(i)).is_some()
    });
    found.count() * 5 >= old.len() * 4
}

/// Whether a test is the same as before up to its end, where only new lines were added. An early
/// `return` or another mark above it would change what the old lines do.
fn extends(now: &str, before: &str) -> bool {
    // Any new line can be the one that panics.
    if now.contains("should_panic") {
        return false;
    }
    let full = |l: &&str| !l.trim().is_empty();
    let mut old: Vec<_> = before.lines().filter(full).collect();
    let new: Vec<_> = now.lines().filter(full).collect();
    // The last line closes the test, and what is above it has to be whole.
    if old.last().is_some_and(|l| matches!(l.trim(), "}" | "});")) {
        let end = old.pop();
        let whole = old
            .last()
            .is_some_and(|l| l.trim_end().ends_with([';', '{']));
        if !whole || new.last().copied() != end {
            return false;
        }
    }
    new.starts_with(&old)
}

/// The lines from the first to the last difference, counted from 1. `None` if the file is new.
fn span(now: &str, before: &str) -> Option<(usize, usize)> {
    let (now, before): (Vec<_>, Vec<_>) = (now.lines().collect(), before.lines().collect());
    if before.is_empty() || now.is_empty() {
        return None;
    }
    let same = now.iter().zip(&before).take_while(|(a, b)| a == b).count();
    let end = now[same..].iter().rev().zip(before[same..].iter().rev());
    let end = now.len() - end.take_while(|(a, b)| a == b).count();
    let from = (same + 1).min(now.len());
    Some((from, end.max(from)))
}

/// The rules in force, by their path.
fn rules(files: &Snapshot) -> BTreeMap<&str, (Header, &str)> {
    let mut all = notes(files);
    all.retain(|path, _| Code::of_file(path).is_some_and(|c| RULES.contains(&c.kind)));
    all
}

/// Every note that counts now, by its path.
fn notes(files: &Snapshot) -> BTreeMap<&str, (Header, &str)> {
    let all = files
        .texts()
        .filter(|(path, _)| Code::of_file(path).is_some() && role(files, path) == Role::Note);
    let all = all.filter_map(|(path, text)| Some((path, (Header::parse(text).ok()?.0, text))));
    all.filter(|(_, (h, _))| h.status == "current").collect()
}

/// What a rule says: the body alone, because a new link in the header changes no rule.
fn said(text: &str) -> Option<&str> {
    text.splitn(3, "---").nth(2)
}

/// The tests that name one of these codes.
pub(crate) fn naming(files: &Snapshot, codes: &[&String]) -> Vec<Test> {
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
        now.exists(path) != before.exists(path)
            || now.text(path) != before.text(path)
            || now.text(path).is_none() && !now.same(before, path)
    };
    paths.into_iter().filter(differs).cloned().collect()
}

/// Whether a file only explains something. Other text files can be part of a program, such as
/// `requirements.txt`.
pub(crate) fn explains(path: &str) -> bool {
    let kind = Path::new(path).extension().and_then(|e| e.to_str());
    kind.is_some_and(|k| ["md", "rst", "adoc"].contains(&k))
}

/// The line where a file asks for this package, counted from 1.
fn listed(path: &str, text: &str, package: &str) -> Option<usize> {
    let list = |l: &str| {
        let words = [
            "dependenc",
            "[patch",
            "[replace",
            "sources",
            "overrides",
            "resolutions",
        ];
        let line = l.to_lowercase();
        words.iter().any(|w| line.contains(w)) || l.starts_with("requires")
    };
    // The other files hold nothing but packages.
    let mut inside = !(path.ends_with("package.json") || path.ends_with(".toml"));
    let mut lines = text.lines().map(str::trim);
    let found = lines.position(|line| {
        // A table or an object starts, or a list of packages.
        if line.starts_with('[') || line.ends_with('{') || list(line) && line.contains('=') {
            inside = list(line);
        }
        inside && names(line, package)
    });
    Some(found? + 1)
}

/// The part of a file that sets what tests, formatters or linters accept.
fn checks(path: &str, text: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    let starts = [
        "tsconfig",
        ".eslintrc",
        "eslint.config.",
        "jest.config.",
        "vitest.config.",
        ".prettierrc",
        "biome.json",
        ".golangci.",
        ".mocharc.",
        ".stylelintrc",
        "stylelint.config.",
        "prettier.config.",
    ];
    let whole = [
        "ruff.toml",
        ".ruff.toml",
        "clippy.toml",
        ".clippy.toml",
        "rustfmt.toml",
        ".rustfmt.toml",
        "mypy.ini",
        "pytest.ini",
        "tox.ini",
        "setup.cfg",
        "deny.toml",
        ".flake8",
        ".pylintrc",
        "pylintrc",
        ".coveragerc",
    ];
    // Flags for the compiler can silence every warning.
    let cargo = [".cargo/config.toml", ".cargo/config"];
    if cargo.iter().any(|c| path.ends_with(c)) {
        return text.to_owned();
    }
    if whole.contains(&file) || starts.iter().any(|s| file.starts_with(s)) {
        return text.to_owned();
    }
    if file == "package.json" {
        let doc: Option<serde_json::Value> = serde_json::from_str(text).ok();
        let keys = [
            "jest",
            "vitest",
            "mocha",
            "eslintConfig",
            "stylelint",
            "prettier",
        ];
        let all = keys
            .iter()
            .filter_map(|k| Some(format!("{k}{}", doc.as_ref()?.get(k)?)));
        let words = ["test", "lint", "check", "type", "format"];
        let scripts = scripts(text).into_iter();
        let scripts = scripts.filter(|(name, _)| words.iter().any(|w| name.contains(w)));
        return all.chain(scripts.map(|(n, s)| format!("{n}{s}"))).collect();
    }
    let part = match file {
        "Cargo.toml" => ["[lints", "[workspace.lints"],
        // Poetry keeps its packages there, which are listed as packages.
        "pyproject.toml" => ["[tool.", "[[tool."],
        _ => return String::new(),
    };
    let mut inside = false;
    let mut other = false;
    let lines = text.lines().filter(|line| {
        if line.starts_with('[') {
            // Neither is a test.
            other = line.starts_with("[[bench") || line.starts_with("[[example");
            let ours = part.iter().any(|p| line.starts_with(p));
            inside = ours && !line.starts_with("[tool.poetry");
        }
        // These leave out tests.
        let key = line.split('=').next().unwrap_or_default().trim();
        let tests = ["autotests", "test", "doctest", "harness"];
        inside || file == "Cargo.toml" && !other && line.contains('=') && tests.contains(&key)
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The commands of a `package.json`.
fn scripts(text: &str) -> BTreeMap<String, String> {
    let doc: Option<serde_json::Value> = serde_json::from_str(text).ok();
    let all = doc.as_ref().and_then(|d| d["scripts"].as_object());
    let all = all.into_iter().flatten();
    all.filter_map(|(name, s)| Some((name.clone(), s.as_str()?.to_owned())))
        .collect()
}

/// The commands that run when somebody installs the packages.
fn at_install(path: &str, text: &str) -> Vec<String> {
    let names = [
        "preinstall",
        "install",
        "postinstall",
        "prepare",
        "prepublish",
    ];
    let ours = path.rsplit('/').next() == Some("package.json");
    let all = ours.then(|| scripts(text)).into_iter().flatten();
    all.filter(|(name, _)| names.contains(&name.as_str()))
        .map(|(name, script)| format!("{name}: {script}"))
        .collect()
}

/// The packages that come from another place than the usual server, and that place.
fn places(path: &str, text: &str) -> BTreeMap<String, String> {
    fn walk(table: &dyn toml_edit::TableLike, inside: bool, found: &mut BTreeMap<String, String>) {
        for (key, item) in table.iter() {
            let here = inside
                || key.ends_with("dependencies")
                || ["patch", "replace", "sources"].contains(&key);
            let Some(table) = item.as_table_like() else {
                continue;
            };
            let keys = [
                "git",
                "url",
                "registry",
                "registry-index",
                "index",
                "package",
            ];
            let place = keys
                .iter()
                .filter_map(|k| Some((k, table.get(k)?.as_str()?)));
            let place: Vec<_> = place.map(|(k, v)| format!("{k} {v}")).collect();
            if here && !place.is_empty() {
                found.insert(key.to_owned(), place.join(" "));
            } else {
                walk(table, here, found);
            }
        }
    }
    let file = path.rsplit('/').next().unwrap_or(path);
    let mut out = BTreeMap::new();
    match file {
        "Cargo.toml" | "pyproject.toml" => {
            if let Ok(doc) = text.parse::<toml_edit::DocumentMut>() {
                walk(doc.as_table(), false, &mut out);
            }
        }
        "package.json" => {
            let doc: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
            for (key, all) in doc.as_object().into_iter().flatten() {
                let swaps = ["overrides", "resolutions"].contains(&key.as_str());
                if !swaps && !key.to_lowercase().ends_with("dependencies") {
                    continue;
                }
                for (name, from) in all.as_object().into_iter().flatten() {
                    let from = from.as_str().map_or(from.to_string(), str::to_owned);
                    // These stay in the repository. A version has no such mark at all.
                    let here = [
                        "workspace:",
                        "catalog:",
                        "file:",
                        "link:",
                        "portal:",
                        ".",
                        "/",
                    ];
                    let here = here.iter().any(|h| from.starts_with(h));
                    if !here && (swaps || from.contains([':', '/'])) {
                        out.insert(name.clone(), from);
                    }
                }
            }
        }
        "go.mod" => {
            let lines = text
                .lines()
                .map(|l| l.trim().trim_start_matches("replace "));
            let lines = lines.filter_map(|l| l.split_once("=>"));
            let lines = lines.filter(|(_, to)| !to.trim().starts_with(['.', '/']));
            out.extend(lines.map(|(name, to)| {
                let name = name.split_whitespace().next().unwrap_or_default();
                (name.to_owned(), to.trim().to_owned())
            }));
        }
        _ => {}
    }
    // `name @ git+https://…` and a line with another server.
    if file == "pyproject.toml" || file.ends_with(".txt") && file.starts_with("requirements") {
        let lines = text
            .lines()
            .map(|l| l.trim().trim_matches(['"', '\'', ',']));
        for line in lines.filter(|l| !l.starts_with('#') && l.contains("://")) {
            if let Some((name, from)) = line.split_once(" @ ") {
                let name = name.split('[').next().unwrap_or(name).trim();
                out.insert(name.to_owned(), from.to_owned());
            } else if line.starts_with('-') {
                out.insert(line.to_owned(), line.to_owned());
            }
        }
    }
    out
}

/// Whether a file changes data that is kept, or says how it is kept.
fn stores(path: &str) -> bool {
    let path = path.to_lowercase();
    let folders = ["migrations", "migration", "migrate", "alembic"];
    let file = path.rsplit('/').next().unwrap_or(&path);
    path.split('/').any(|f| folders.contains(&f)) || ["schema.sql", "schema.prisma"].contains(&file)
}

/// Whether a line of a file that lists packages is about this one.
fn names(line: &str, package: &str) -> bool {
    let line = line.trim_start().trim_start_matches("require ");
    let line = line.trim_start_matches(['"', '\'']);
    let rest = line.strip_prefix(package);
    rest.is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || "-_./".contains(c)))
}

/// Whether a file that lists packages can be read, so that an empty answer means none.
pub(crate) fn lists_well(path: &str, text: &str) -> bool {
    let text = text.trim_start_matches('\u{feff}');
    match path.rsplit('/').next().unwrap_or(path) {
        "Cargo.toml" | "pyproject.toml" => text.parse::<toml_edit::DocumentMut>().is_ok(),
        "package.json" => serde_json::from_str::<serde_json::Value>(text).is_ok(),
        _ => true,
    }
}

/// The packages that a file asks for by name.
pub(crate) fn packages(path: &str, text: &str) -> BTreeSet<String> {
    // Some editors on Windows put a mark before the text.
    let text = text.trim_start_matches('\u{feff}');
    let file = path.rsplit('/').next().unwrap_or(path);
    // `requests>=2.1` or `rich[all]; python_version > "3"`.
    let name = |line: &str| {
        let end = line.find(|c: char| !(c.is_alphanumeric() || "-_./@".contains(c)));
        line[..end.unwrap_or(line.len())].to_owned()
    };
    let lists = |key: &str| {
        key.to_lowercase().ends_with("dependencies")
            || matches!(key, "dependency-groups" | "requires")
    };
    let mut out = BTreeSet::new();
    match file {
        "Cargo.toml" | "pyproject.toml" => {
            fn walk(
                table: &dyn toml_edit::TableLike,
                inside: bool,
                lists: &dyn Fn(&str) -> bool,
                found: &mut dyn FnMut(&str),
            ) {
                for (key, item) in table.iter() {
                    let here = lists(key);
                    if let (true, Some(all)) = (here || inside, item.as_array()) {
                        all.iter().filter_map(|v| v.as_str()).for_each(&mut *found);
                    } else if inside {
                        found(key);
                        // `queue = { package = "old-queue" }` has another name in the code.
                        let real = item.as_table_like().and_then(|t| t.get("package"));
                        real.and_then(|r| r.as_str())
                            .into_iter()
                            .for_each(&mut *found);
                    } else if let Some(table) = item.as_table_like() {
                        walk(table, here, lists, found);
                    }
                }
            }
            if let Ok(doc) = text.parse::<toml_edit::DocumentMut>() {
                walk(doc.as_table(), false, &lists, &mut |n| {
                    out.insert(name(n));
                });
            }
        }
        "package.json" => {
            let doc: Option<serde_json::Value> = serde_json::from_str(text).ok();
            let all = doc
                .as_ref()
                .and_then(|d| d.as_object())
                .into_iter()
                .flatten();
            let all = all
                .filter(|(key, _)| lists(key))
                .filter_map(|(_, v)| v.as_object());
            for (name, version) in all.flatten() {
                out.insert(name.clone());
                // `npm:old-queue@1` is that package under another name.
                let real = version.as_str().and_then(|v| v.strip_prefix("npm:"));
                let real = real.map(|r| r.rfind('@').filter(|at| *at > 0).map_or(r, |at| &r[..at]));
                out.extend(real.map(str::to_owned));
            }
        }
        "go.mod" => {
            // `require example.org/a v1.2.3`, alone or in a block.
            let lines = text
                .lines()
                .map(|l| l.trim().trim_start_matches("require "));
            let words = lines.map(|l| l.split_whitespace().collect::<Vec<_>>());
            let asks = |w: &Vec<&str>| w.len() > 1 && w[1].starts_with('v') && !w.contains(&"=>");
            // What only another package asks for has a note.
            let asks = |w: &Vec<&str>| asks(w) && !w.contains(&"indirect");
            out.extend(words.filter(asks).map(|w| w[0].to_owned()));
        }
        _ if file.ends_with(".txt")
            && path.rsplit('/').take(2).any(|f| f.contains("requirements")) =>
        {
            let lines = text.lines().map(str::trim);
            let lines = lines.filter(|l| !l.is_empty() && !l.starts_with(['#', '-']));
            out.extend(lines.map(name));
        }
        _ => {}
    }
    out.retain(|n| !n.is_empty());
    out
}

/// Whether a file decides what a server or an agent runs without being asked.
fn by_itself(path: &str) -> bool {
    let folders = [
        ".github/workflows/",
        ".github/actions/",
        ".circleci/",
        ".claude/",
        ".codex/",
        ".husky/",
    ];
    let files = [
        ".undercar.toml",
        ".pre-commit-config.yaml",
        "prek.toml",
        ".gitlab-ci.yml",
        "azure-pipelines.yml",
        "Jenkinsfile",
    ];
    folders.iter().any(|f| path.starts_with(f)) || files.contains(&path)
}

/// Stands for the content of all files here that Git does not ignore. A commit alone changes
/// nothing in it. Any file counts, because a test can read any.
pub fn state(now: &Snapshot) -> String {
    version(now, |_, _| true)
}

/// Stands for the content of the files that `counts` picks.
fn version(now: &Snapshot, counts: impl Fn(&str, &str) -> bool) -> String {
    let mut state = DefaultHasher::new();
    for (path, file) in &now.files {
        if !counts(path, file.text.as_deref().unwrap_or_default()) {
            continue;
        }
        path.hash(&mut state);
        if let Ok(text) = &file.text {
            text.hash(&mut state);
        }
        let known = now.root().join(path).symlink_metadata().ok();
        // Nobody looks into another repository, so what is in it could be new each time.
        if known.as_ref().is_some_and(std::fs::Metadata::is_dir) {
            SystemTime::now().hash(&mut state);
        }
        if let (Some(known), Err(_)) = (&known, &file.text) {
            (known.len(), known.modified().ok()).hash(&mut state);
        }
        #[cfg(unix)]
        known.map(|m| m.permissions().mode()).hash(&mut state);
    }
    format!("{:016x}", state.finish())
}

/// Whether a file can decide how any test is built or run, or what it reads, whatever the rule
/// names. That is every file but code and text for people. Some settings are written as code.
fn builds(path: &str) -> bool {
    const SETTINGS: [&str; 5] = ["build", "conftest", "noxfile", "settings", "setup"];
    let name = path.rsplit('/').next().unwrap_or(path);
    let mut parts = name.split('.');
    let settings = parts.any(|p| p.ends_with("config") || SETTINGS.contains(&p));
    !explains(path) && Code::of_file(path).is_none() && (settings || !is_code(path))
}

/// What a change did to the tests.
struct Tests {
    /// What needs eyes.
    points: Vec<Point>,
    /// Those that say something else now, by the name that `id` writes.
    edited: BTreeSet<String>,
    /// The same, as they are now.
    altered: Vec<Test>,
    new: Vec<Test>,
    /// Earlier ones, as they were, that no longer ask for all that they did.
    lost: Vec<Test>,
}

/// Compares the tests of the changed files one by one.
fn compared(now: &Snapshot, before: &Snapshot, changed: &BTreeSet<&str>) -> Tests {
    let mut first = Vec::new();
    // Tests by file and name, to compare them one by one.
    let mut old = BTreeMap::new();
    let mut new = BTreeMap::new();
    for path in changed {
        for (files, all) in [(before, &mut old), (now, &mut new)] {
            let mut times = BTreeMap::new();
            for test in tests(path, files.text(path).unwrap_or_default()) {
                // Two classes, modules or suites of a file can each have one with this name.
                let name = (id(&test), test.inside.clone());
                let time = times.entry(name.clone()).or_insert(0);
                *time += 1;
                all.insert((name, *time), test);
            }
        }
    }
    // Those that have a new name, or stand in another place.
    let mut free: Vec<_> = new
        .iter()
        .filter(|(id, _)| !old.contains_key(*id))
        .map(|(_, t)| t)
        .collect();
    let mut edited = BTreeSet::new();
    let mut altered = Vec::new();
    let mut lost = Vec::new();
    for (name, test) in &old {
        let mut other = |same: &dyn Fn(&Test) -> bool| {
            let at = free.iter().position(|t| t.name == test.name && same(t));
            at.map(|i| free.remove(i))
        };
        let now = new.get(name);
        // The same test somewhere else, or another one in its file that may replace it.
        let now = now.or_else(|| other(&|t| code(&t.text) == code(&test.text)));
        let now = now.or_else(|| other(&|t| t.path == test.path || alike(&t.text, &test.text)));
        let (why, at) = match now {
            None => (Why::TestGone, test),
            Some(now) if skips(&now.path, &now.text) > skips(&test.path, &test.text) => {
                (Why::TestSkipped, now)
            }
            Some(now) if code(&now.text) != code(&test.text) => {
                edited.insert(id(test));
                altered.push(now.clone());
                match extends(&now.text, &test.text) {
                    true => (Why::TestExtended, now),
                    false => (Why::TestEdited, now),
                }
            }
            Some(_) => continue,
        };
        // A new name or place takes nothing back, and neither does a mark that switches it off.
        let words = |t: &Test| code(&t.text).join(" ").replacen(&t.name, &test.name, 1);
        let there = new.values().any(|t| words(t) == words(test));
        let less = match why {
            Why::TestSkipped => {
                let now = unmarked(&at.text);
                code(&now) != code(&test.text) && !extends(&now, &test.text)
            }
            Why::TestExtended => false,
            _ => true,
        };
        if less && !there {
            lost.push(test.clone());
        }
        first.push(Point {
            why,
            what: id(test),
            path: test.path.clone(),
            lines: Some(at.lines),
        });
    }
    let new = new
        .into_iter()
        .filter(|(name, _)| !old.contains_key(name))
        .map(|(_, test)| test)
        .collect();
    Tests {
        points: first,
        edited,
        altered,
        new,
        lost,
    }
}

/// A note whose text is as before, though a test of it was rewritten or is gone.
pub(crate) struct Kept {
    pub(crate) path: String,
    /// Its code and title.
    pub(crate) note: String,
    /// Those tests, by the name that `id` writes.
    pub(crate) tests: Vec<String>,
}

/// The notes that may no longer say what is true, because of these tests.
fn kept(now: &Snapshot, before: &Snapshot, lost: &[Test]) -> Vec<Kept> {
    if lost.is_empty() {
        return Vec::new();
    }
    let notes_now = notes(now);
    // Whoever changed the note too has thought of it, also if its new text still waits. Without
    // a branch, as in CI, nobody knows for which one it does.
    let loose = now.repository().head_name().is_ok_and(|n| n.is_none());
    let waits = |id, text: &str| {
        let mut later = now.later.iter().filter(|l| l.own || loose);
        later.any(|l| l.about() == Some(id) && said(l.text()) != said(text))
    };
    let mut then = BTreeMap::new();
    let mut out = Vec::new();
    for (old, text) in notes(before).values() {
        let here = notes_now.iter().find(|(_, (h, _))| h.id == old.id);
        let Some((path, (new, now_text))) = here else {
            continue;
        };
        let codes = std::iter::once(&old.code).chain(&old.was);
        let names = |h: &Header, t: &Test| h.checked_by.contains(&id(t));
        let ours = |h: &Header, t: &Test| {
            names(h, t) || codes.clone().any(|c| t.text.contains(c.as_str()))
        };
        // Whoever renamed a test had to change the header of the note.
        let own = now.config.as_ref().and_then(|c| c.on_branch(path));
        let was = own.filter(|_| now.notes.is_some()).and_then(|_| {
            let tip = now.home_of(path).0;
            let commit = *then.entry(tip).or_insert_with(|| began(now, before, tip));
            text_at(now, commit?, path)
        });
        let header = was.as_ref().and_then(|t| Header::parse(t).ok());
        let header = header.map(|(h, _)| h);
        let ours = lost
            .iter()
            .filter(|t| ours(old, t) || header.as_ref().is_some_and(|h| names(h, t)));
        let tests: BTreeSet<_> = ours.map(id).collect();
        let same = |t: &str| said(t) == said(now_text);
        let kept = same(text) && was.as_deref().is_none_or(same) && !waits(old.id, now_text);
        if kept && !tests.is_empty() {
            out.push(Kept {
                path: (*path).to_owned(),
                note: format!("{}: {}", new.code, new.title),
                tests: tests.into_iter().collect(),
            });
        }
    }
    out
}

/// The same for two versions, without a run of any test.
pub(crate) fn kept_since(now: &Snapshot, before: &Snapshot) -> Vec<Kept> {
    let changed = changed(now, before);
    let changed = changed.iter().map(String::as_str).collect();
    kept(now, before, &compared(now, before, &changed).lost)
}

/// Compares the checkout with an earlier version, and runs the tests of the touched rules.
pub fn look(now: &Snapshot, before: &Snapshot, limit: Duration) -> Finish {
    look_again(now, before, limit, |_, _| false)
}

/// The same, but leaves out each rule whose tests `passed` at this version, by path and version.
pub fn look_again(
    now: &Snapshot,
    before: &Snapshot,
    limit: Duration,
    passed: impl Fn(&str, &str) -> bool,
) -> Finish {
    let all_changed = changed(now, before);
    let changed: BTreeSet<_> = all_changed.iter().map(String::as_str).collect();
    let mut first = Vec::new();

    let (rules_before, rules_now) = (rules(before), rules(now));
    let ids: BTreeMap<_, _> = rules_now
        .iter()
        .map(|(p, (h, t))| (h.id, (*p, *t)))
        .collect();
    for (was, (old, text)) in &rules_before {
        let what = match ids.get(&old.id) {
            None => Why::RuleGone,
            Some((_, new)) if said(new) != said(text) => Why::RuleEdited,
            Some(_) => continue,
        };
        first.push(Point {
            why: what,
            what: format!("{}: {}", old.code, old.title),
            path: match ids.get(&old.id) {
                Some((path, ..)) => (*path).to_owned(),
                None => (*was).to_owned(),
            },
            lines: ids.get(&old.id).and_then(|(_, new)| span(new, text)),
        });
    }

    // An agent can turn anything into a rule, so a person should see each new one.
    let known: BTreeSet<_> = rules_before.values().map(|(h, _)| h.id).collect();
    for (path, (new, _)) in rules_now
        .iter()
        .filter(|(_, (h, _))| !known.contains(&h.id))
    {
        first.push(Point {
            why: Why::RuleNew,
            what: format!("{}: {}", new.code, new.title),
            path: (*path).to_owned(),
            lines: None,
        });
    }

    let compared = compared(now, before, &changed);
    first.extend(compared.points);
    first.extend(kept(now, before, &compared.lost).into_iter().map(|k| {
        let more = match k.tests.len() {
            1 => String::new(),
            n => format!(" and {} more", n - 1),
        };
        Point {
            why: Why::NoteKept,
            what: format!("{} ({}{more})", k.note, k.tests[0]),
            path: k.path,
            lines: None,
        }
    }));
    for path in &changed {
        let groups = |files: &Snapshot| skipped_groups(path, files.text(path).unwrap_or_default());
        let (old, new) = (groups(before), groups(now));
        if new.len() > old.len() {
            first.push(Point {
                why: Why::TestSkipped,
                what: (*path).to_owned(),
                path: (*path).to_owned(),
                lines: span(
                    now.text(path).unwrap_or_default(),
                    before.text(path).unwrap_or_default(),
                )
                .and_then(|(from, to)| new.iter().find(|n| from <= **n && **n <= to))
                .or(new.first())
                .map(|n| (*n, *n)),
            });
        }
    }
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
    first.extend(deleted.map(|p| Point {
        why: Why::FileGone,
        what: (*p).to_owned(),
        path: (*p).to_owned(),
        lines: None,
    }));
    for path in &changed {
        if !now.exists(path) {
            continue;
        }
        // Nothing is known about the lines of a binary file.
        let text = now.text(path).unwrap_or_default();
        let old = before.text(path).unwrap_or_default();
        let had = packages(path, old);
        let mut new = packages(path, text);
        new.retain(|p| !had.contains(p));
        let from = places(path, old);
        let to = places(path, text).into_iter();
        new.extend(to.filter(|(p, to)| from.get(p) != Some(to)).map(|(p, _)| p));
        let new = new.into_iter();
        first.extend(new.map(|name| Point {
            why: Why::Package,
            lines: listed(path, text, &name).map(|n| (n, n)),
            what: name,
            path: (*path).to_owned(),
        }));
        if explains(path) {
            continue;
        }
        let whys = [
            (
                by_itself(path) || at_install(path, text) != at_install(path, old),
                Why::Automatic,
            ),
            (stores(path), Why::Data),
            (checks(path, text) != checks(path, old), Why::Checks),
        ];
        first.extend(whys.into_iter().filter(|w| w.0).map(|(_, why)| Point {
            why,
            what: (*path).to_owned(),
            path: (*path).to_owned(),
            lines: span(text, old),
        }));
    }
    first.sort_by_key(|p| p.why);

    let index = Index::build(now);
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
        let gone: Vec<_> = gone.map(id).collect();
        // The index leaves out what is no text, and a function that it cannot find.
        let entries = header.files.iter().chain(&header.checked_by);
        let entries = entries.map(|e| e.rsplit_once('#').map_or(e.as_str(), |(file, _)| file));
        let paths = || now.files.keys().map(|p| p.as_ref());
        let governed: BTreeSet<&str> = entries
            .flat_map(|e| matching(e, paths()))
            // Notes that mention it change nothing in how it is tested.
            .chain(
                index
                    .to(path)
                    .map(|l| l.from.as_str())
                    .filter(|p| !explains(p)),
            )
            .chain(named.iter().map(|t| t.path.as_str()))
            .collect();
        let version = version(now, |p, text| {
            p == *path || governed.contains(p) || builds(p) || !packages(p, text).is_empty()
        });
        if !named.is_empty() && gone.is_empty() && passed(path, &version) {
            continue;
        }
        found.push((path, header, *text, named, gone, version));
    }
    let all: Vec<_> = found.iter().flat_map(|f| f.3.clone()).collect();
    let mut said = run(now, &all, Instant::now() + limit, &Away::default()).into_iter();
    let rules = found
        .into_iter()
        .map(|(path, header, text, named, gone, version)| Rule {
            path: (*path).to_owned(),
            code: header.code.clone(),
            text: lead(text, LEAD).unwrap_or_else(|| header.title.clone()),
            tests: named.into_iter().zip(said.by_ref()).collect(),
            version,
            gone,
        });
    Finish {
        changed: all_changed.iter().cloned().collect(),
        rules: rules.collect(),
        first,
        altered: compared.altered,
        edited: compared.edited,
        new: compared.new,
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
    /// Leaves out notes that the change does not hold. If notes have branches of their own, the
    /// copy here is often older or newer than what Undercar compares it with. One that nobody
    /// saved yet stays.
    pub(crate) fn own(&mut self, now: &Snapshot) {
        let own = |path: &str| {
            let elsewhere = now.config.as_ref().and_then(|c| c.on_branch(path));
            elsewhere.is_none() || now.files.get(path).is_some_and(|f| f.uncommitted)
        };
        self.changed.retain(|p| own(p));
        // That one is about a note which did not change.
        self.first
            .retain(|p| p.why == Why::NoteKept || own(&p.path));
    }

    pub(crate) fn verdict(&self) -> Verdict {
        let mut said = self.rules.iter().flat_map(|r| &r.tests);
        if self.rules.iter().any(|r| !r.wrong().is_empty()) {
            Verdict::Bad
        } else if said.any(|(_, said)| matches!(said, Said::Unknown(_))) {
            Verdict::Open
        } else {
            Verdict::Good
        }
    }

    /// The new and changed tests, which should show that the change works.
    pub(crate) fn shown(&self) -> Vec<Test> {
        self.new.iter().chain(&self.altered).cloned().collect()
    }

    /// Tests of rules that are not in order, as lines and by the name that `id` writes.
    pub(crate) fn wrong(&self) -> (Vec<String>, BTreeSet<String>) {
        let mut names = BTreeSet::new();
        let mut out = Vec::new();
        for rule in &self.rules {
            for (name, what) in rule.wrong() {
                let test = plain(&name);
                let what = plain(&what);
                out.push(format!("For the rule {}, `{test}` {what}", rule.code));
                names.insert(name);
            }
        }
        (out, names)
    }

    /// What a second agent should see first: tests of rules that are not in order, then rules,
    /// tests and files that were edited, skipped or removed.
    pub(crate) fn first(&self) -> Vec<String> {
        let (mut out, named) = self.wrong();
        // What is said about a rule's test needs no second line that says it is gone or skipped.
        let said = |p: &&Point| {
            matches!(p.why, Why::TestGone | Why::TestSkipped) && named.contains(&p.what)
        };
        out.extend(self.first.iter().filter(|p| !said(p)).map(Point::line));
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
