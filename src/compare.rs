//! What a change did to the reports of other tools: which problems are new, which are gone, and
//! which nobody can compare. A check that failed, did not run or was silenced repairs nothing, so
//! it never counts as gone. Undercar runs no tool here and stores no report.
use crate::{
    Result,
    finish::{changed, explains},
    git, git_output,
    links::Source,
    near::is_code,
    report::count,
    reports::{Case, Finding, Kind, MESSAGE, Paths, Run, Sarif, USUAL, cases, kind, modified},
    reports::{nameless, read, some},
    snapshot::Snapshot,
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Write,
    fs,
    path::Path,
};

/// Lines that one part of an answer lists. The rest is counted.
const SHOWN: usize = 10;
/// Comments that tell a tool to say nothing about a place, without their spaces.
const SILENCERS: [&str; 33] = [
    "noqa",
    "nosec",
    "nosemgrep",
    "nosonar",
    "nolint",
    "noinspection",
    "eslint-disable",
    "oxlint-disable",
    "stylelint-disable",
    "ktlint-disable",
    "biome-ignore",
    "deno-lint-ignore",
    "ts-ignore",
    "ts-expect-error",
    "ts-nocheck",
    "type:ignore",
    "pyright:ignore",
    "pylint:disable",
    "rubocop:disable",
    "swiftlint:disable",
    "shellcheckdisable",
    "phpcs:ignore",
    "phpstan-ignore",
    "psalm-suppress",
    "checkov:skip",
    "trivy:ignore",
    "tfsec:ignore",
    "codeql[",
    "lgtm[",
    "suppresswarnings",
    "pragmawarning",
    "[allow(",
    "[expect(",
];
/// How the settings of tools are called. A file with the name of the tool counts too.
const SETTINGS: [&str; 10] = [
    "setup.cfg",
    "tox.ini",
    ".flake8",
    "sonar-project",
    "tsconfig",
    "clippy",
    "detekt",
    "checkstyle",
    "lint",
    "ignore",
];
/// Rules that say that a file could not be read as code.
const UNREADABLE: [&str; 8] = [
    "invalid-syntax",
    "syntax-error",
    "parse-error",
    "parsing-error",
    "parse_error",
    "e999",
    "e902",
    "e0001",
];

/// What became of the problems, one line for each.
#[derive(Default)]
pub(crate) struct Compared {
    pub new: Vec<String>,
    pub gone: Vec<String>,
    pub unsure: Vec<String>,
    /// Problems that were there before and still are.
    still: usize,
}

impl Compared {
    pub fn text(&self, folder: &Path) -> String {
        let mut out = format!(
            "\nREPORTS of your tools, compared with {}\n",
            folder.display()
        );
        let parts = [
            ("new", &self.new),
            ("gone", &self.gone),
            ("nobody can compare", &self.unsure),
        ];
        for (title, all) in parts {
            if all.is_empty() {
                continue;
            }
            let _ = writeln!(out, "  {title} ({})", all.len());
            for line in all.iter().take(SHOWN) {
                let line = line.replace(char::is_control, " ");
                let _ = writeln!(out, "    {line}");
            }
            if all.len() > SHOWN {
                let _ = writeln!(out, "    and {} more", all.len() - SHOWN);
            }
        }
        if self.new.is_empty() && self.gone.is_empty() && self.unsure.is_empty() {
            out += "  nothing is new and nothing is gone\n";
        }
        if self.still > 0 {
            let _ = writeln!(out, "  {} as before", count(self.still, "problem"));
        }
        out
    }
}

/// Where reports can be: what the settings name, and the usual places.
fn places(files: &Snapshot) -> BTreeSet<&str> {
    let own = files.config.iter().flat_map(|c| &c.reports);
    own.map(String::as_str).chain(USUAL).collect()
}

/// The file that was edited after a report was written. The report is then about other code.
fn later(files: &Snapshot, root: &Path, report: &str) -> Option<String> {
    let written = modified(&root.join(report))?;
    let mut code = files.files.keys().filter(|p| !explains(p) && *p != report);
    code.find(|p| modified(&root.join(p)).is_some_and(|t| t > written))
        .cloned()
}

/// The file that may have been deleted after a report was written. Nothing says when a file went,
/// only when its folder last gained or lost one. A file that was in no commit and is not staged
/// goes unseen.
fn deleted(files: &Snapshot, base: &str, report: &str) -> Result<Option<String>> {
    let root = files.root();
    let Some(written) = modified(&root.join(report)) else {
        return Ok(None);
    };
    let place = root.to_string_lossy();
    // Names of files need not be UTF-8.
    let run = |args: &[&str]| -> Result<Vec<u8>> {
        let out = git_output(&[&["-C", &place], args].concat())?;
        match out.status.success() {
            true => Ok(out.stdout),
            false => Err(String::from_utf8_lossy(&out.stderr).into_owned().into()),
        }
    };
    let quiet = "--no-show-signature";
    let moves = ["log", "-g", quiet, "--date=unix", "--format=%H %gd", "HEAD"];
    let moves = run(&moves).unwrap_or_default();
    let moves = String::from_utf8_lossy(&moves);
    // What was already gone from the commit that the report was made on, went before it. Commits
    // since then count also if an amend replaced them.
    let (mut on, mut since) = (base, BTreeSet::from(["HEAD"]));
    for line in moves.lines() {
        let Some((commit, time)) = line.split_once(" HEAD@{") else {
            continue;
        };
        if time
            .trim_end_matches('}')
            .parse()
            .is_ok_and(|t: u64| t < written)
        {
            on = commit;
            break;
        }
        since.insert(commit);
    }
    let names = ["--no-renames", "--name-only", "-z"];
    let mut all = run(&[&["diff", "--diff-filter=D"], &names[..], &[on, "--"]].concat())?;
    let since: Vec<_> = since.into_iter().collect();
    let log = [&["log", "-m", quiet, "--format="], &names[..], &since];
    all.extend(run(&[&log.concat()[..], &["--not", on, "--"]].concat())?);
    all.extend(run(&["ls-files", "--deleted", "-z"])?);
    let later = |name: &&[u8]| {
        let Ok(path) = gix::path::from_byte_slice(name) else {
            return false;
        };
        let path = root.join(path);
        let mut folders = path.ancestors().skip(1);
        // A folder that lost its last file is often gone as well.
        fs::symlink_metadata(&path).is_err()
            && folders.find_map(modified).is_some_and(|t| t > written)
    };
    let text = |name: &[u8]| String::from_utf8_lossy(name).into_owned();
    let mut all = all.split(|b| *b == 0).filter(|n| !n.is_empty());
    Ok(all.find(|n| !explains(&text(n)) && later(n)).map(text))
}

/// Whether the folder is a checkout of its own. It then has to be the version before the change.
fn checkout(folder: &Path, then: &Snapshot) -> Result<bool> {
    let place = folder.to_string_lossy();
    let Ok(top) = git(&["-C", &place, "rev-parse", "--show-toplevel"]) else {
        return Ok(false);
    };
    if fs::canonicalize(top.trim_end_matches(['\r', '\n'])).ok() != Some(folder.to_owned()) {
        return Ok(false);
    }
    let head = git(&["-C", &place, "rev-parse", "HEAD"])?;
    let (head, base) = (head.trim(), then.commit.to_string());
    let edited = git(&[
        "-C",
        &place,
        "status",
        "--porcelain",
        "--untracked-files=no",
        "-z",
    ])?;
    // Building often writes the list of exact versions again.
    let code = |p: &str| !explains(p) && !p.ends_with(".lock") && !p.ends_with("-lock.json");
    if let Some(path) = edited
        .split('\0')
        .filter_map(|l| l.get(3..))
        .find(|p| code(p))
    {
        return Err(format!(
            "{path} was edited in {place}, so its reports are not about the version before"
        )
        .into());
    }
    if head != base {
        return Err(format!(
            "{place} is at {}, and this change began at {}. Check that out there and run the tools again",
            head.get(..7).unwrap_or(head),
            &base[..7]
        )
        .into());
    }
    Ok(true)
}

/// How many problems a report names, if it is about problems.
fn number(text: &str) -> Result<usize> {
    Ok(match kind(text) {
        (Kind::Tests, text) => {
            let all = cases(text)?;
            if nameless(text, &all) {
                return Err("it says that something failed and names no test".into());
            }
            all.iter().filter(|c| c.failed).count()
        }
        (Kind::Problems, text) => {
            let all = serde_json::from_str::<Sarif>(text).map_err(|_| "it is not valid SARIF")?;
            let found = all
                .runs
                .iter()
                .flat_map(|r| r.results().into_iter().flatten());
            found.filter(|f| f.counts() && !f.quiet()).count()
        }
        (Kind::Coverage, _) => 0,
    })
}

/// Whether this is about coverage. An empty file or one with other text looks like it too.
fn covers(report: &str, text: &str) -> bool {
    kind(text).0 == Kind::Coverage && !report.ends_with(".xml") && !report.ends_with(".sarif")
}

/// How to learn which of the problems in the reports a change made.
pub(crate) fn hint(now: &Snapshot, then: &Snapshot) -> String {
    let all = places(now).into_iter();
    let texts = all.filter_map(|r| read(now.root(), r).ok().flatten());
    let found: usize = texts.map(|t| number(&t).unwrap_or(0)).sum();
    if found == 0 {
        return String::new();
    }
    let base = &then.commit.to_string()[..7];
    format!(
        "\nREPORTS of your tools name {}. To see which are new, run the same tools in a copy of the version before (git worktree add --detach ../before {base}), and add --before ../before\n",
        count(found, "problem")
    )
}

/// Compares the reports in this checkout with those of an earlier run in another folder.
pub(crate) fn reports(now: &Snapshot, then: &Snapshot, folder: &Path) -> Result<Compared> {
    let named = folder.display();
    let folder = fs::canonicalize(folder).map_err(|_| format!("there is no folder {named}"))?;
    if Some(&folder) == fs::canonicalize(now.root()).ok().as_ref() {
        return Err(
            "--before needs the reports from before the change, and names this checkout".into(),
        );
    }
    let own = checkout(&folder, then)?;
    let code = Texts::new(then, now);
    let mut out = Compared::default();
    let mut seen = false;
    for report in places(now) {
        let mut texts = Vec::new();
        for (when, files, root) in [("before", then, &*folder), ("now", now, now.root())] {
            let text = match read(root, report) {
                Ok(text) => text,
                Err(e) => {
                    out.unsure
                        .push(format!("{report} was not read {when}: {e}"));
                    texts.clear();
                    break;
                }
            };
            texts.push((when, files, root, text));
        }
        let [(.., Some(old)), (.., new)] = &texts[..] else {
            seen |= texts.is_empty();
            // Nothing says which of these are new.
            if let [_, (.., Some(new))] = &texts[..] {
                let what = match number(new) {
                    Ok(0) => continue,
                    Ok(n) => format!("names {}", count(n, "problem")),
                    Err(why) => format!("was not read: {why}"),
                };
                out.unsure.push(format!(
                    "{report} {what}, and there is no such report from before"
                ));
            }
            continue;
        };
        if covers(report, old) && new.as_ref().is_none_or(|new| covers(report, new)) {
            continue;
        }
        seen = true;
        let Some(new) = new else {
            let n = count(number(old).unwrap_or(0), "problem");
            out.unsure
                .push(format!("{report} was not written now. It named {n} before"));
            continue;
        };
        let stale = texts.iter().find_map(|(when, files, root, _)| {
            let path = later(files, root, report).filter(|_| *when == "now" || own)?;
            Some(format!(
                "{report} from {when} is older than the last edit of {path}. Run the tool again"
            ))
        });
        if let Some(why) = stale {
            out.unsure.push(why);
            continue;
        }
        let doubt = deleted(now, &then.commit.to_string(), report)?;
        if let Some(path) = &doubt {
            out.unsure.push(format!(
                "{report} from now may be older than the deletion of {path}. Run the tool again, and if this line stays, commit the deletion first"
            ));
        }
        let sure = out.gone.len();
        let paths = [Paths::of(then, &folder, report), Paths::new(now, report)];
        let done = match (kind(old), kind(new)) {
            ((Kind::Tests, old), (Kind::Tests, new)) => tests([old, new], &paths, report, &mut out),
            ((Kind::Problems, old), (Kind::Problems, new)) => {
                problems([old, new], &paths, &code, &mut out)
            }
            _ => Err("the two are not in the same format, or one is empty".into()),
        };
        if let Err(why) = done {
            out.unsure.push(format!("{report} was not compared: {why}"));
        }
        // A problem that is new stays one, because an old report is only a guess.
        if doubt.is_some() {
            let gone = out.gone.split_off(sure);
            let gone = gone.iter().map(|line| format!("maybe gone: {line}"));
            out.unsure.extend(gone);
        }
    }
    if !seen {
        let all: Vec<_> = places(now).into_iter().collect();
        return Err(format!(
            "{named} has no report of tests or problems. Undercar looks there for {}. Name others under reports in .undercar.toml",
            all.join(", ")
        )
        .into());
    }
    Ok(out)
}

/// What became of one test. Some reports have several with one name.
#[derive(Default)]
struct Ran {
    all: usize,
    failed: usize,
    skipped: usize,
    flaky: usize,
    why: String,
}

impl Ran {
    /// Whether every one of them ran and was good at once.
    fn passed(&self) -> bool {
        self.all > 0 && self.failed + self.skipped + self.flaky == 0
    }
}

fn by_name(all: &[Case], paths: &Paths) -> BTreeMap<[String; 4], Ran> {
    let mut out = BTreeMap::<_, Ran>::new();
    for case in all {
        let name = [&case.class, &case.name, &case.suite, &case.file].map(|t| paths.plain(t));
        let ran = out.entry(name).or_default();
        ran.all += 1;
        match () {
            () if case.failed => ran.failed += 1,
            () if case.skipped => ran.skipped += 1,
            () if case.flaky => ran.flaky += 1,
            () => {}
        }
        if case.failed && ran.why.is_empty() {
            let why = case.why();
            ran.why = why[..why.floor_char_boundary(MESSAGE)].to_owned();
        }
    }
    out
}

fn tests(texts: [&str; 2], paths: &[Paths; 2], report: &str, out: &mut Compared) -> Result<()> {
    let mut all = Vec::new();
    for ((when, text), paths) in ["before", "now"].into_iter().zip(texts).zip(paths) {
        let found = cases(text).map_err(|e| format!("{when}, {e}"))?;
        if nameless(text, &found) {
            out.unsure.push(format!(
                "{report} from {when} says that something failed and names no test"
            ));
        }
        all.push(by_name(&found, paths));
    }
    let [old, new] = &all[..] else { unreachable!() };
    // Some tools give tests the same name in several suites.
    let mut named = BTreeMap::<_, BTreeSet<_>>::new();
    for key in old.keys().chain(new.keys()) {
        named.entry(&key[..2]).or_default().insert(&key[2]);
    }
    let say = |key: &[String; 4]| {
        let [class, name, suite, _] = key;
        let twice = named[&key[..2]].len() > 1 && !suite.is_empty();
        let suite = if twice {
            format!("{suite} ")
        } else {
            String::new()
        };
        match class.is_empty() || name.starts_with(class.as_str()) {
            true => format!("{suite}{name}"),
            false => format!("{suite}{class} {name}"),
        }
    };
    let none = Ran::default();
    for (name, now) in new.iter().filter(|(_, r)| r.failed > 0) {
        let then = old.get(name).unwrap_or(&none);
        let (list, what) = match () {
            () if then.failed == now.failed && now.failed < now.all => (
                &mut out.unsure,
                "fails in one of several cases with this name, and maybe in another than before",
            ),
            () if then.failed >= now.failed => {
                out.still += 1;
                continue;
            }
            () if then.failed > 0 => (&mut out.new, "fails in more cases than before"),
            () if then.all == 0 => (&mut out.new, "fails, and is not in the report from before"),
            () if then.passed() => (&mut out.new, "fails, and passed before"),
            () if then.flaky > 0 => (
                &mut out.unsure,
                "fails, and passed before only when run again",
            ),
            () => (&mut out.unsure, "fails, and was skipped before"),
        };
        let why = if now.why.is_empty() {
            String::new()
        } else {
            format!(": {}", now.why)
        };
        list.push(format!("test {} {what}{why}", say(name)));
    }
    let mut missing = Vec::new();
    for (name, then) in old {
        let now = new.get(name).unwrap_or(&none);
        if now.failed > 0 {
            continue;
        }
        if then.failed == 0 {
            if now.flaky > 0 && then.passed() {
                out.unsure
                    .push(format!("test {} passes only when run again", say(name)));
            } else if then.passed() && !now.passed() {
                missing.push(say(name));
            }
            continue;
        }
        let what = match () {
            () if now.all == 0 => "failed before, and did not run now",
            () if now.skipped > 0 => "failed before, and is skipped now",
            () if now.flaky > 0 => "failed before, and passes only when run again",
            () if now.all < then.all => "failed before, and ran in fewer cases now",
            () => {
                out.gone
                    .push(format!("test {} failed before, and passes", say(name)));
                continue;
            }
        };
        out.unsure.push(format!("test {} {what}", say(name)));
    }
    if !missing.is_empty() {
        out.unsure.push(format!(
            "{} of {report} passed before and did not run now: {}",
            count(missing.len(), "test"),
            some(missing.iter().map(String::as_str))
        ));
    }
    Ok(())
}

/// One problem that a tool names, with what stays the same when other lines move it.
struct Problem {
    /// The rule, or without one what the tool says.
    rule: String,
    /// The file in the repository, or what the report calls it.
    path: String,
    /// Whether the repository has that file.
    known: bool,
    line: Option<usize>,
    /// The text of that line. For a problem without a line, what the tool says.
    text: String,
    message: String,
    quiet: bool,
    /// The tool could not read the file.
    unreadable: bool,
}

/// What a message says without its numbers. Some say how many lines or branches there are.
fn words(message: &str) -> String {
    message.replace(|c: char| c.is_ascii_digit(), "")
}

impl Problem {
    /// `None` if it has a path of another computer, which is never the same twice.
    fn new(f: &Finding, run: &Run, paths: &Paths, files: &Snapshot) -> Option<Self> {
        let message = f.message()[..f.message().floor_char_boundary(MESSAGE)].to_owned();
        let (path, line) = f.first(run).unwrap_or_default();
        let found = paths.find(&path);
        let bare = path.strip_prefix("file://").unwrap_or(&path);
        let drive = |p: &str| p.get(1..3).is_some_and(|s| s == ":/" || s == ":\\");
        if found.is_none() && (bare.starts_with(['/', '\\']) || drive(bare)) {
            return None;
        }
        let known = found.is_some();
        let path = found.unwrap_or(path);
        let at = line.and_then(|n| files.text(&path)?.lines().nth(n.checked_sub(1)?));
        let text = at.map_or_else(|| paths.plain(&message), |t| t.trim().to_owned());
        let id = f.rule(run);
        let low = id.unwrap_or_default().to_lowercase();
        Some(Self {
            rule: id.map_or_else(|| words(&message), str::to_owned),
            path,
            known,
            line,
            text,
            quiet: f.quiet(),
            unreadable: UNREADABLE.contains(&low.rsplit('/').next().unwrap_or(&low)),
            message,
        })
    }

    fn say(&self, tool: &str) -> String {
        let rule = match self.rule == words(&self.message) {
            true => String::new(),
            false => format!(" {}", self.rule),
        };
        let line = self.line.map(|l| format!(":{l}")).unwrap_or_default();
        let place = match self.path.is_empty() {
            true => String::new(),
            false => format!(" in {}{line}", self.path),
        };
        format!("{tool}{rule}{place}: {}", self.message)
    }
}

/// Everything that one tool said, also in several runs of the same kind.
#[derive(Default)]
struct Said {
    runs: usize,
    found: Vec<Problem>,
    /// Problems in files that have no place in this repository.
    lost: usize,
    /// It says itself that it did not get through.
    broken: bool,
    /// What it says went wrong with its own run.
    troubles: BTreeSet<String>,
    version: Option<String>,
}

impl Said {
    fn open(&self) -> usize {
        self.found.iter().filter(|p| !p.quiet).count() + self.lost
    }

    /// Why this run may have left something out that the other one names.
    fn lacking(&self, other: &Self) -> Vec<String> {
        let mut out = Vec::new();
        if self.lost > 0 {
            let n = count(self.lost, "problem");
            out.push(format!("named {n} in files that Undercar does not know"));
        }
        if self.broken {
            out.push("did not finish".to_owned());
        }
        if self.runs < other.runs {
            out.push(format!(
                "ran {}, and {} the other time",
                count(self.runs, "time"),
                other.runs
            ));
        }
        let new = self.troubles.difference(&other.troubles);
        out.extend(new.map(|t| format!("had trouble: {t}")));
        out
    }
}

fn by_tool(all: &[Run], paths: &Paths, files: &Snapshot) -> BTreeMap<(String, String), Said> {
    let mut out = BTreeMap::<_, Said>::new();
    for run in all {
        // The last part of the name is only about this one run.
        let id = run
            .automation_details
            .as_ref()
            .and_then(|d| d.id.as_deref());
        let id = id.map_or("", |id| id.rsplit_once('/').map_or(id, |(kind, _)| kind));
        let driver = &run.tool.driver;
        let said = out.entry((driver.name.clone(), id.to_owned())).or_default();
        let calls = || run.invocations.iter().flatten();
        let failed = calls().any(|i| i.execution_successful == Some(false));
        let troubles = calls().flat_map(|i| i.troubles());
        said.troubles
            .extend(troubles.map(|t| words(&paths.plain(t))));
        said.runs += 1;
        said.broken |= failed || run.results().is_none();
        said.version = driver.version();
        for f in run.results().into_iter().flatten().filter(|f| f.counts()) {
            match Problem::new(f, run, paths, files) {
                Some(problem) => said.found.push(problem),
                None => said.lost += usize::from(!f.quiet()),
            }
        }
    }
    out
}

/// Takes out the pairs that agree, and returns the problems of now that had a partner.
fn pair(
    old: &mut Vec<Problem>,
    new: &mut Vec<Problem>,
    same: impl Fn(&Problem, &Problem) -> bool,
) -> Vec<Problem> {
    let mut out = Vec::new();
    old.retain(|o| match new.iter().position(|n| same(o, n)) {
        Some(at) => {
            out.push(new.remove(at));
            false
        }
        None => true,
    });
    out
}

/// A line without the comment at its end, which may be what silences a tool.
fn bare(line: &str) -> &str {
    let line = line.trim();
    let ends = ["#", "//", "/*", "--", "<!--"]
        .iter()
        .filter_map(|c| line.find(c));
    match ends.min() {
        Some(end) if end > 0 => line[..end].trim_end(),
        _ => line,
    }
}

/// Letters and digits in a line. `try:` is everywhere, and tells nothing about another file.
fn letters(line: &str) -> usize {
    line.chars().filter(|c| c.is_alphanumeric()).count()
}

/// What the change did to the text of all files, to see whether the code behind a problem is gone.
struct Texts<'a> {
    files: [&'a Snapshot; 2],
    /// Files that got another name.
    renamed: BTreeMap<String, String>,
    /// How often each line is in the changed files, before and now.
    lines: [HashMap<&'a str, usize>; 2],
    /// The files that have settings of tools and changed.
    settings: Vec<&'a str>,
    silenced: RefCell<BTreeMap<String, bool>>,
}

fn tally(text: &str) -> HashMap<&str, usize> {
    let mut out = HashMap::new();
    for line in text.lines().map(bare).filter(|l| !l.is_empty()) {
        *out.entry(line).or_default() += 1;
    }
    out
}

/// The part of a file that can hold settings of tools. Other parts change with every version.
fn settings(path: &str, text: &str) -> Option<String> {
    let name = path.rsplit('/').next().unwrap_or(path);
    // The lines below the headings that count.
    let below = |counts: fn(&str) -> bool| {
        let mut on = false;
        let lines = text.lines().filter(|l| {
            if let Some(heading) = l.trim_start().strip_prefix('[') {
                on = counts(heading.trim_start_matches('['));
            }
            on
        });
        Some(lines.collect::<Vec<_>>().join("\n"))
    };
    match name {
        "pyproject.toml" => below(|h| h.starts_with("tool") && !h.starts_with("tool.poetry")),
        "Cargo.toml" => below(|h| h.contains("lints")),
        "package.json" => {
            let all: serde_json::Value = serde_json::from_str(text).ok()?;
            let own = all.as_object()?.iter();
            let own = own.filter(|(k, _)| k.contains("lint") || *k == "scripts");
            Some(own.map(|(k, v)| format!("{k}{v}")).collect())
        }
        _ => Some(text.to_owned()),
    }
}

impl<'a> Texts<'a> {
    fn new(then: &'a Snapshot, now: &'a Snapshot) -> Self {
        let files = [then, now];
        let changed = changed(now, then);
        let of = |path: &str| {
            let both = then
                .files
                .get_key_value(path)
                .or(now.files.get_key_value(path));
            both.map(|(p, _)| p.as_str())
        };
        let changed: Vec<&'a str> = changed.iter().filter_map(|p| of(p)).collect();
        let mut lines = [HashMap::new(), HashMap::new()];
        for (files, lines) in files.iter().zip(&mut lines) {
            for text in changed.iter().filter_map(|p| files.text(p)) {
                for (line, n) in tally(text) {
                    *lines.entry(line).or_default() += n;
                }
            }
        }
        let mut renamed = BTreeMap::new();
        let fresh = changed.iter().filter(|p| !then.exists(p));
        let fresh = fresh.filter_map(|p| Some((*p, now.text(p)?)));
        let mut fresh: Vec<_> = fresh.map(|(p, text)| (p, tally(text))).collect();
        for path in changed.iter().filter(|p| !now.exists(p)) {
            let Some(old) = then.text(path).map(tally) else {
                continue;
            };
            let all: usize = old.values().sum();
            let common = |new: &HashMap<&str, usize>| -> usize {
                old.iter()
                    .map(|(l, n)| *n.min(new.get(l).unwrap_or(&0)))
                    .sum()
            };
            // Most files that get another name keep all of their text.
            let whole = fresh
                .iter()
                .position(|(p, _)| now.text(p) == then.text(path));
            let best = || {
                let all = fresh.iter().enumerate().filter_map(|(i, (_, new))| {
                    let n = common(new);
                    (n > 0 && n * 2 >= all.max(new.values().sum())).then_some((n, i))
                });
                all.max().map(|(_, i)| i)
            };
            if let Some(at) = whole.or_else(best) {
                renamed.insert((*path).to_owned(), fresh.remove(at).0.to_owned());
            }
        }
        let differs = |p: &&str| {
            let of = |f: &Snapshot| f.text(p).map(|t| settings(p, t));
            of(then) != of(now)
        };
        Self {
            files,
            renamed,
            lines,
            settings: changed.into_iter().filter(differs).collect(),
            silenced: RefCell::default(),
        }
    }

    /// A changed file that can tell this tool to leave something out.
    fn setting(&self, tool: &str) -> Option<&str> {
        let tool = tool.to_lowercase();
        let tool = tool
            .split(|c: char| !c.is_alphanumeric())
            .next()
            .unwrap_or_default();
        let mut all = self.settings.iter().copied();
        all.find(|path| {
            let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
            let known = matches!(&*name, "pyproject.toml" | "cargo.toml" | "package.json")
                || !tool.is_empty() && name.contains(tool)
                || SETTINGS.iter().any(|s| name.contains(s));
            // A program can have a file with such a name, too.
            let other = matches!(
                &*name,
                ".dockerignore" | ".npmignore" | ".helmignore" | ".prettierignore"
            );
            known
                && !other
                && !explains(path)
                && (!is_code(path) || name.contains("config") || name.contains("rc."))
        })
    }

    /// Whether the file has more comments of one kind that silence a tool.
    fn silenced(&self, path: &str) -> bool {
        if let Some(known) = self.silenced.borrow().get(path) {
            return *known;
        }
        let texts = self.files.map(|f| {
            let text = f.text(path).or_else(|| {
                let old = self.renamed.iter().find(|(_, new)| *new == path);
                old.and_then(|(old, _)| f.text(old))
            });
            text.unwrap_or_default()
                .to_lowercase()
                .replace(char::is_whitespace, "")
        });
        let more = |s: &&str| texts[1].matches(*s).count() > texts[0].matches(*s).count();
        let found = SILENCERS.iter().any(more);
        self.silenced.borrow_mut().insert(path.to_owned(), found);
        found
    }

    /// How many lines are this text, but for a comment, before in the one file and now in the other.
    fn inside(&self, old: &str, new: &str, text: &str) -> [usize; 2] {
        let count = |files: &Snapshot, path: &str| {
            let all = files.text(path).unwrap_or_default().lines();
            all.filter(|l| bare(l) == text).count()
        };
        [count(self.files[0], old), count(self.files[1], new)]
    }

    fn anywhere(&self, text: &str) -> [usize; 2] {
        [0, 1].map(|i| self.lines[i].get(text).copied().unwrap_or(0))
    }
}

fn problems(texts: [&str; 2], paths: &[Paths; 2], files: &Texts, out: &mut Compared) -> Result<()> {
    let mut all = Vec::new();
    for i in 0..2 {
        let when = ["before", "now"][i];
        let read = serde_json::from_str::<Sarif>(texts[i]);
        let read = read.map_err(|_| format!("{when}, it is not valid SARIF"))?;
        all.push(by_tool(&read.runs, &paths[i], files.files[i]));
    }
    let (mut new, old) = (all.pop().unwrap_or_default(), all.pop().unwrap_or_default());
    for (key, then) in old {
        let name = match key.1.is_empty() {
            true => key.0.clone(),
            false => format!("{} ({})", key.0, key.1),
        };
        let Some(now) = new.remove(&key) else {
            let n = count(then.open(), "problem");
            out.unsure
                .push(format!("{name} did not run now. It named {n} before"));
            continue;
        };
        one_tool(&name, then, now, files, out);
    }
    for ((name, _), now) in new {
        if now.open() > 0 {
            let n = count(now.open(), "problem");
            out.unsure
                .push(format!("{name} names {n}, and did not run before"));
        }
    }
    Ok(())
}

fn one_tool(name: &str, then: Said, now: Said, files: &Texts, out: &mut Compared) {
    if then.version != now.version
        && let (Some(a), Some(b)) = (&then.version, &now.version)
    {
        out.unsure.push(format!(
            "{name} is {b} now and was {a} before, which can add or drop problems by itself"
        ));
    }
    let less = [then.lacking(&now), now.lacking(&then)];
    for (when, why) in ["before", "now"].iter().zip(&less) {
        out.unsure
            .extend(why.iter().map(|why| format!("{name} {when}: {why}")));
    }
    let unreadable = |said: &Said| -> BTreeSet<String> {
        let all = said.found.iter().filter(|p| p.unreadable);
        all.map(|p| p.path.clone()).collect()
    };
    let blind = [unreadable(&then), unreadable(&now)];
    // Where a file is now, whatever it was called.
    let here = |path: &str| {
        files
            .renamed
            .get(path)
            .map_or(path, String::as_str)
            .to_owned()
    };
    let (mut hushed, mut old) = then.found.into_iter().partition::<Vec<_>, _>(|p| p.quiet);
    let (mut quiet, mut new) = now.found.into_iter().partition::<Vec<_>, _>(|p| p.quiet);
    let same =
        |o: &Problem, n: &Problem| o.rule == n.rule && o.text == n.text && here(&o.path) == n.path;
    out.still += pair(&mut old, &mut new, same).len();
    let near = |o: &Problem, n: &Problem| o.rule == n.rule && here(&o.path) == n.path;
    // What was silenced before says nothing about a problem that was open.
    pair(&mut hushed, &mut quiet, same);
    pair(&mut hushed, &mut quiet, near);
    for p in pair(&mut old, &mut quiet, same)
        .into_iter()
        .chain(pair(&mut old, &mut quiet, near))
    {
        out.unsure.push(format!("silenced now: {}", p.say(name)));
    }
    // Code that went to another file took its problems along.
    let moved = |o: &Problem, n: &Problem| {
        let text = bare(&o.text);
        let fewer = |[a, b]: [usize; 2]| b < a;
        o.rule == n.rule
            && o.text == n.text
            // `import os` in a new file is seldom the one that left another.
            && letters(text) >= 12
            && fewer(files.inside(&o.path, &here(&o.path), text))
            && !fewer(files.anywhere(text))
    };
    out.still += pair(&mut old, &mut new, moved).len();
    let near = |o: &Problem, n: &Problem| near(o, n) && words(&o.message) == words(&n.message);
    for p in pair(&mut old, &mut new, near) {
        out.unsure.push(format!(
            "new, or an earlier one in an edited line: {}",
            p.say(name)
        ));
    }
    let setting = files.setting(name);
    for p in old {
        let (say, path) = (p.say(name), here(&p.path));
        let text = bare(&p.text);
        let there = |[a, b]: [usize; 2]| a > 0 && b >= a;
        // It counts as gone only if nothing else can explain why the tool names it no longer.
        let why = match () {
            () if !less[1].is_empty() => String::new(),
            () if !p.known => ", and Undercar does not know its file".to_owned(),
            () if blind[1].contains(&path) => ", but the tool could not read its file".to_owned(),
            () if files.silenced(&path) => {
                ", but its file has a new comment that silences a tool".to_owned()
            }
            () if there(files.inside(&p.path, &path, text)) => {
                ", but its line is still there".to_owned()
            }
            () if letters(text) >= 6 && there(files.anywhere(text)) => {
                ", but its line is in another file now".to_owned()
            }
            () if let Some(file) = setting => {
                format!(", but {file} changed, which can tell the tool to leave it out")
            }
            () if !files.files[1].exists(&path) => {
                out.gone.push(format!("{say}, went with its file"));
                continue;
            }
            () => {
                out.gone.push(say);
                continue;
            }
        };
        out.unsure.push(format!("not named now{why}: {say}"));
    }
    for p in new {
        let say = p.say(name);
        let old = files.renamed.iter().find(|(_, new)| **new == p.path);
        let old = old.map_or(&p.path, |(old, _)| old);
        match !less[0].is_empty() || blind[0].contains(old) {
            true => out.unsure.push(format!("maybe there before: {say}")),
            false => out.new.push(say),
        }
    }
}
