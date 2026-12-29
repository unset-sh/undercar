//! What a change did to the reports of other tools: which problems are new, which are gone, and
//! which nobody can compare. A check that failed, did not run or was silenced repairs nothing, so
//! it never counts as gone. Undercar runs no tool here and stores no report.
use crate::{
    Result,
    finish::explains,
    git,
    links::Source,
    report::count,
    reports::{Case, Finding, Kind, MESSAGE, Paths, Run, Sarif, USUAL, cases, kind, modified},
    reports::{nameless, read, some},
    snapshot::Snapshot,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    path::Path,
};

/// Lines that one part of an answer lists. The rest is counted.
const SHOWN: usize = 10;
/// Comments that tell a tool to say nothing about a place.
const SILENCERS: [&str; 16] = [
    "noqa",
    "nosec",
    "nosemgrep",
    "nolint",
    "noinspection",
    "eslint-disable",
    "oxlint-disable",
    "biome-ignore",
    "ts-ignore",
    "ts-expect-error",
    "type: ignore",
    "pylint: disable",
    "rubocop:disable",
    "shellcheck disable",
    "suppresswarnings",
    "allow(",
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
fn number(text: &str) -> usize {
    match kind(text) {
        (Kind::Tests, text) => cases(text).map_or(0, |all| all.iter().filter(|c| c.failed).count()),
        (Kind::Problems, text) => serde_json::from_str::<Sarif>(text).map_or(0, |all| {
            let found = all.runs.iter().flat_map(|r| r.results.iter().flatten());
            found.filter(|f| f.counts() && !f.quiet()).count()
        }),
        (Kind::Coverage, _) => 0,
    }
}

/// How to learn which of the problems in the reports a change made.
pub(crate) fn hint(now: &Snapshot, then: &Snapshot) -> String {
    let all = places(now).into_iter();
    let texts = all.filter_map(|r| read(now.root(), r).ok().flatten());
    let found: usize = texts.map(|t| number(&t)).sum();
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
            if let [_, (.., Some(new))] = &texts[..]
                && number(new) > 0
            {
                let n = count(number(new), "problem");
                out.unsure.push(format!(
                    "{report} names {n}, and there is no such report from before"
                ));
            }
            continue;
        };
        if kind(old).0 == Kind::Coverage {
            continue;
        }
        seen = true;
        let Some(new) = new else {
            let n = count(number(old), "problem");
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
        let paths = [Paths::of(then, &folder, report), Paths::new(now, report)];
        let done = match (kind(old), kind(new)) {
            ((Kind::Tests, old), (Kind::Tests, new)) => tests([old, new], &paths, report, &mut out),
            ((Kind::Problems, old), (Kind::Problems, new)) => {
                problems([old, new], &paths, [then, now], &mut out)
            }
            _ => Err("it has another format than before".into()),
        };
        if let Err(why) = done {
            out.unsure.push(format!("{report} was not compared: {why}"));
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

fn by_name(all: &[Case], paths: &Paths) -> BTreeMap<[String; 3], Ran> {
    let mut out = BTreeMap::<_, Ran>::new();
    for case in all {
        let name = [&case.class, &case.name, &case.file].map(|t| paths.plain(t));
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
    let say = |name: &[String; 3]| match &name[..] {
        [class, name, _] if class.is_empty() || name.starts_with(class.as_str()) => name.clone(),
        [class, name, ..] => format!("{class} {name}"),
        _ => unreachable!(),
    };
    let none = Ran::default();
    for (name, now) in new.iter().filter(|(_, r)| r.failed > 0) {
        let then = old.get(name).unwrap_or(&none);
        let (list, what) = match () {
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
    rule: String,
    /// The file in the repository, or what the report calls it.
    path: String,
    line: Option<usize>,
    /// The text of that line. For a problem without a line, what the tool says.
    text: String,
    message: String,
    quiet: bool,
}

impl Problem {
    fn new(f: &Finding, paths: &Paths, files: &Snapshot) -> std::result::Result<Self, String> {
        let message = f.message()[..f.message().floor_char_boundary(MESSAGE)].to_owned();
        let (path, line) = f.first().unwrap_or_default();
        let known = paths.find(&path);
        let bare = path.strip_prefix("file://").unwrap_or(&path);
        // A path of another computer is never the same twice.
        if known.is_none() && (bare.starts_with('/') || bare.get(1..3) == Some(":/")) {
            return Err(path);
        }
        let path = known.unwrap_or(path);
        let at = line.and_then(|n| files.text(&path)?.lines().nth(n.checked_sub(1)?));
        let text = at.map_or_else(|| paths.plain(&message), |t| t.trim().to_owned());
        Ok(Self {
            rule: f.rule_id.clone().unwrap_or_else(|| message.clone()),
            path,
            line,
            text,
            message,
            quiet: f.quiet(),
        })
    }

    fn say(&self, tool: &str) -> String {
        let line = self.line.map(|l| format!(":{l}")).unwrap_or_default();
        format!(
            "{tool} {} in {}{line}: {}",
            self.rule, self.path, self.message
        )
    }
}

/// Everything that one tool said, also in several runs of the same kind.
#[derive(Default)]
struct Said {
    found: Vec<Problem>,
    /// Problems in files that have no place in this repository.
    lost: usize,
    /// It says itself that it did not get through.
    broken: bool,
    version: Option<String>,
}

fn by_tool(all: &[Run], paths: &Paths, files: &Snapshot) -> BTreeMap<(String, String), Said> {
    let mut out = BTreeMap::<_, Said>::new();
    for run in all {
        // The last part of the name is only about this one run.
        let id = run
            .automation_details
            .as_ref()
            .and_then(|d| d.id.as_deref());
        let id = id
            .and_then(|id| id.rsplit_once('/'))
            .map_or("", |(kind, _)| kind);
        let driver = &run.tool.driver;
        let said = out.entry((driver.name.clone(), id.to_owned())).or_default();
        let failed = run
            .invocations
            .iter()
            .flatten()
            .any(|i| i.execution_successful == Some(false));
        said.broken |= failed || run.results.is_none();
        said.version = driver
            .semantic_version
            .clone()
            .or_else(|| driver.version.clone());
        for f in run.results.iter().flatten().filter(|f| f.counts()) {
            match Problem::new(f, paths, files) {
                Ok(problem) => said.found.push(problem),
                Err(_) => said.lost += usize::from(!f.quiet()),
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

/// Whether a line is long enough to know it again in another file.
fn tells(line: &str) -> bool {
    line.chars().filter(|c| c.is_alphanumeric()).count() >= 12
}

fn problems(
    texts: [&str; 2],
    paths: &[Paths; 2],
    files: [&Snapshot; 2],
    out: &mut Compared,
) -> Result<()> {
    let mut all = Vec::new();
    for i in 0..2 {
        let when = ["before", "now"][i];
        let read = serde_json::from_str::<Sarif>(texts[i]);
        let read = read.map_err(|_| format!("{when}, it is not valid SARIF"))?;
        all.push(by_tool(&read.runs, &paths[i], files[i]));
    }
    let (mut new, old) = (all.pop().unwrap_or_default(), all.pop().unwrap_or_default());
    for (key, then) in old {
        let name = match key.1.is_empty() {
            true => key.0.clone(),
            false => format!("{} ({})", key.0, key.1),
        };
        let open = then.found.iter().filter(|p| !p.quiet).count() + then.lost;
        let Some(now) = new.remove(&key) else {
            let n = count(open, "problem");
            out.unsure
                .push(format!("{name} did not run now. It named {n} before"));
            continue;
        };
        one_tool(&name, then, now, files, out);
    }
    for ((name, _), now) in new {
        let open = now.found.iter().filter(|p| !p.quiet).count() + now.lost;
        if open > 0 {
            let n = count(open, "problem");
            out.unsure
                .push(format!("{name} names {n}, and did not run before"));
        }
    }
    Ok(())
}

fn one_tool(name: &str, then: Said, now: Said, files: [&Snapshot; 2], out: &mut Compared) {
    if then.version != now.version
        && let (Some(a), Some(b)) = (&then.version, &now.version)
    {
        out.unsure.push(format!(
            "{name} is {b} now and was {a} before, which can add or drop problems by itself"
        ));
    }
    for (when, said) in [("before", &then), ("now", &now)] {
        if said.lost > 0 {
            let n = count(said.lost, "problem");
            out.unsure.push(format!(
                "{name} named {n} {when} in files that Undercar does not know"
            ));
        }
        if said.broken {
            out.unsure.push(format!("{name} did not finish {when}"));
        }
    }
    let (_, mut old) = then.found.into_iter().partition::<Vec<_>, _>(|p| p.quiet);
    let (mut quiet, mut new) = now.found.into_iter().partition::<Vec<_>, _>(|p| p.quiet);
    let same =
        |o: &Problem, n: &Problem| (&o.rule, &o.path, &o.text) == (&n.rule, &n.path, &n.text);
    out.still += pair(&mut old, &mut new, same).len();
    for p in pair(&mut old, &mut quiet, same) {
        out.unsure.push(format!("silenced now: {}", p.say(name)));
    }
    // Code that went to another file took its problems along.
    let moved =
        |o: &Problem, n: &Problem| (&o.rule, &o.text) == (&n.rule, &n.text) && tells(&o.text);
    out.still += pair(&mut old, &mut new, moved).len();
    // Some say how many lines or branches there are, so numbers do not count.
    let words = |p: &Problem| p.message.replace(|c: char| c.is_ascii_digit(), "");
    let near =
        |o: &Problem, n: &Problem| (&o.rule, &o.path) == (&n.rule, &n.path) && words(o) == words(n);
    for p in pair(&mut old, &mut new, near) {
        out.unsure.push(format!(
            "new, or an earlier one in an edited line: {}",
            p.say(name)
        ));
    }
    for p in old {
        let texts = files.map(|f| f.text(&p.path));
        let lines = |i: usize| {
            let all = texts[i].unwrap_or_default().lines();
            all.filter(|l| l.trim() == p.text).count()
        };
        let silencers = |i: usize| -> usize {
            let text = texts[i].unwrap_or_default().to_lowercase();
            SILENCERS.iter().map(|s| text.matches(s).count()).sum()
        };
        let say = p.say(name);
        match () {
            () if now.broken || now.lost > 0 => out.unsure.push(format!("not named now: {say}")),
            () if !files[1].exists(&p.path) && files[0].exists(&p.path) => {
                out.gone.push(format!("{say}, went with its file"));
            }
            () if silencers(1) > silencers(0) => out.unsure.push(format!(
                "not named now, but its file has a new comment that silences a tool: {say}"
            )),
            () if lines(0) > 0 && lines(1) >= lines(0) => out
                .unsure
                .push(format!("not named now, but its line is still there: {say}")),
            () => out.gone.push(say),
        }
    }
    for p in new {
        let say = p.say(name);
        match then.broken || then.lost > 0 {
            true => out.unsure.push(format!("maybe there before: {say}")),
            false => out.new.push(say),
        }
    }
}
