//! What reports of other tools say about a file: which lines ran in tests, what failed there, and
//! what a security or lint tool found.
//! The tools write the reports. Undercar runs none of them and stores nothing.
use crate::{
    Result,
    connect::ago,
    links::{Lines, Source as _, decode},
    report::count,
    snapshot::Snapshot,
    symbols::symbols,
};
use quick_xml::{XmlVersion, events::Event};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    time::UNIX_EPOCH,
};

/// Where tools write their reports unless they are told otherwise. `reports` in
/// `.undercar.toml` adds others.
pub(crate) const USUAL: [&str; 8] = [
    "coverage.lcov",
    "coverage.json",
    "coverage/lcov.info",
    "lcov.info",
    "junit.xml",
    "results.sarif",
    "target/nextest/default/junit.xml",
    "target/nextest/ci/junit.xml",
];
const MAX_BYTES: u64 = 64 << 20;
/// Names that one line lists, and failures that an answer shows.
const NAMES: usize = 3;
const FAILURES: usize = 3;
const FINDINGS: usize = 5;
pub(crate) const MESSAGE: usize = 120;

/// The part of the code that an answer is about.
pub struct Place<'a> {
    pub path: &'a str,
    pub lines: Option<Lines>,
    /// The function that these lines are, if they are one.
    pub name: Option<&'a str>,
}

impl Place<'_> {
    pub fn holds(&self, line: usize) -> bool {
        self.lines.is_none_or(|(a, b)| (a..=b).contains(&line))
    }
}

pub(crate) fn modified(path: &Path) -> Option<u64> {
    let time = fs::metadata(path).ok()?.modified().ok()?;
    Some(time.duration_since(UNIX_EPOCH).ok()?.as_secs())
}

/// The text of a report. It must lie in the repository, because its name comes from a file that
/// everyone who can change the repository can change.
pub(crate) fn read(root: &Path, report: &str) -> Result<Option<String>> {
    let Ok(path) = fs::canonicalize(root.join(report)) else {
        return Ok(None);
    };
    if !path.starts_with(fs::canonicalize(root)?) {
        return Err("it is outside this repository".into());
    }
    if fs::metadata(&path)?.len() > MAX_BYTES {
        return Err(format!("it is larger than {} MiB", MAX_BYTES >> 20).into());
    }
    let bytes = fs::read(path)?;
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

/// Finds the file that a report means. A report can name it from the root, from the folder of a
/// package, or with the path it has on this machine.
pub(crate) struct Paths<'a> {
    files: &'a Snapshot,
    root: String,
    /// The folder of the report and the folders above it, the nearest first.
    folders: Vec<&'a str>,
}

impl<'a> Paths<'a> {
    pub fn new(files: &'a Snapshot, report: &'a str) -> Self {
        Self::of(files, files.root(), report)
    }

    /// For a report in another folder, which tells of the same files at an earlier time.
    pub fn of(files: &'a Snapshot, root: &Path, report: &'a str) -> Self {
        let mut folders = Vec::new();
        let mut at = report;
        while let Some((folder, _)) = at.rsplit_once('/') {
            folders.push(folder);
            at = folder;
        }
        folders.push("");
        let root = fs::canonicalize(root).unwrap_or_else(|_| root.to_owned());
        let root = root.to_string_lossy().replace('\\', "/") + "/";
        Self {
            files,
            root,
            folders,
        }
    }

    /// A text of the report without the place that the folder has on this machine.
    pub fn plain(&self, text: &str) -> String {
        text.replace(&self.root, "")
    }

    pub fn find(&self, raw: &str) -> Option<String> {
        let raw = raw
            .strip_prefix("file://")
            .unwrap_or(raw)
            .replace('\\', "/");
        let raw = raw.strip_prefix("%SRCROOT%/").unwrap_or(&raw);
        let raw = raw.strip_prefix("./").unwrap_or(raw);
        if let Some(path) = raw.strip_prefix(&self.root) {
            return self.files.files.contains_key(path).then(|| path.to_owned());
        }
        if raw.starts_with('/') {
            return None;
        }
        let mut all = self.folders.iter().map(|folder| match *folder {
            "" => raw.to_owned(),
            folder => format!("{folder}/{raw}"),
        });
        all.find(|path| self.files.files.contains_key(path))
    }

    /// Whether a path in running text means this file. Some tools print only its last part.
    fn means(&self, raw: &str, path: &str) -> bool {
        if self.find(raw).is_some_and(|found| found == path) {
            return true;
        }
        let ends = |path: &str| {
            let rest = path.strip_suffix(raw);
            rest.is_some_and(|r| r.is_empty() || r.ends_with('/'))
        };
        !raw.starts_with('/')
            && ends(path)
            && self.files.files.keys().filter(|p| ends(p)).count() == 1
    }

    /// The lines of a file that a text names, as in `a.py:3` or `"a.py", line 3`.
    fn lines(&self, text: &str, path: &str) -> Vec<usize> {
        let last = path.rsplit('/').next().unwrap_or(path);
        let part = |c: char| c.is_alphanumeric() || "/\\._-@+".contains(c);
        let mut out = Vec::new();
        for (at, _) in text.match_indices(last) {
            let after = &text[at + last.len()..];
            let number = after
                .strip_prefix(':')
                .or_else(|| after.strip_prefix("\", line "));
            let digits = number.map_or("", |n| {
                &n[..n.find(|c: char| !c.is_ascii_digit()).unwrap_or(n.len())]
            });
            let Ok(line) = digits.parse() else { continue };
            let before = &text[..at];
            let start = before.trim_end_matches(part).len();
            if self.means(&text[start..at + last.len()], path) {
                out.push(line);
            }
        }
        out
    }
}

/// Which lines of a file ran, from one report.
#[derive(Default)]
struct Coverage {
    /// Every line that can run, and whether it did.
    lines: BTreeMap<usize, bool>,
}

fn lcov_report(text: &str, paths: &Paths, path: &str) -> Result<Coverage> {
    let mut out = Coverage::default();
    let mut here = false;
    for record in lcov::Reader::new(text.as_bytes()) {
        match record {
            Ok(lcov::Record::SourceFile { path: file }) => {
                here = paths.find(&file.to_string_lossy()).as_deref() == Some(path);
            }
            Ok(lcov::Record::LineData { line, count, .. }) if here => {
                let line = line as usize;
                *out.lines.entry(line).or_default() |= count > 0;
            }
            // A newer version of the format can hold other kinds of lines.
            Ok(_)
            | Err(lcov::reader::Error::ParseRecord(
                _,
                lcov::record::ParseRecordError::UnknownRecord,
            )) => {}
            Err(_) => return Err("a line of it is not valid LCOV".into()),
        }
    }
    Ok(out)
}

/// The report of `coverage json`. With `--show-contexts` it names the test behind each line.
#[derive(Deserialize)]
struct Python {
    files: BTreeMap<String, PythonFile>,
}

#[derive(Deserialize)]
struct PythonFile {
    executed_lines: Vec<usize>,
    missing_lines: Vec<usize>,
    #[serde(default)]
    contexts: BTreeMap<usize, Vec<String>>,
}

fn python_report(text: &str, paths: &Paths, path: &str) -> Result<Coverage> {
    // The parser would quote the report in its message.
    let all: Python =
        serde_json::from_str(text).map_err(|_| "it is not a report of coverage.py")?;
    let mut out = Coverage::default();
    let mut files = all.files.into_iter();
    if let Some((_, file)) = files.find(|(p, _)| paths.find(p).as_deref() == Some(path)) {
        out.lines
            .extend(file.missing_lines.into_iter().map(|l| (l, false)));
        out.lines
            .extend(file.executed_lines.into_iter().map(|l| (l, true)));
    }
    Ok(out)
}

impl Coverage {
    /// The lines of a function that show whether it was called. Loading a Python file already
    /// runs the line with `def`.
    fn inside(&self, (first, last): Lines) -> BTreeMap<usize, bool> {
        let part = |first: usize| self.lines.range(first..=last.max(first));
        let body: BTreeMap<_, _> = part(first + 1).map(|(l, ran)| (*l, *ran)).collect();
        match body.is_empty() || first == last {
            true => part(first).map(|(l, ran)| (*l, *ran)).collect(),
            false => body,
        }
    }

    fn say(&self, files: &Snapshot, place: &Place) -> Vec<String> {
        let lines = match (place.name, place.lines) {
            (Some(_), Some(lines)) => self.inside(lines),
            _ => {
                let all = self.lines.iter().filter(|(line, _)| place.holds(**line));
                all.map(|(l, ran)| (*l, *ran)).collect()
            }
        };
        if lines.is_empty() {
            return Vec::new();
        }
        let ran = lines.values().filter(|ran| **ran).count();
        let mut out = vec![match ran {
            0 => "no test ran this".to_owned(),
            _ => format!("tests ran {ran} of {}", count(lines.len(), "line")),
        }];
        if place.lines.is_none() && ran > 0 {
            let text = files.text(place.path).unwrap_or_default();
            let all = symbols(place.path, text).and_then(Result::ok);
            let never = all.iter().flatten().filter(|s| {
                let own = matches!(s.kind.as_str(), "function" | "method");
                let lines = self.inside(s.lines);
                own && !lines.is_empty() && lines.values().all(|ran| !ran)
            });
            let never: Vec<_> = never.map(|s| s.name.as_str()).collect();
            if !never.is_empty() {
                out.push(format!("  never ran: {}", some(never.into_iter())));
            }
        }
        out
    }
}

/// The first few names, and how many more there are.
pub(crate) fn some<'a>(names: impl ExactSizeIterator<Item = &'a str>) -> String {
    let more = names.len().saturating_sub(NAMES);
    let first: Vec<_> = names.take(NAMES).collect();
    match more {
        0 => first.join(", "),
        n => format!("{} and {n} more", first.join(", ")),
    }
}

/// A test in a report in the JUnit format.
#[derive(Default)]
pub(crate) struct Case {
    pub name: String,
    /// The suites around it, the outer one first.
    pub suite: String,
    pub class: String,
    pub file: String,
    pub failed: bool,
    pub skipped: bool,
    /// It failed at first, and passed when it ran again.
    pub flaky: bool,
    message: String,
    text: String,
}

/// Whether a JUnit report counts failures and names none, as after a crash or a file that could
/// not be loaded.
pub(crate) fn nameless(xml: &str, cases: &[Case]) -> bool {
    let mut reader = quick_xml::Reader::from_str(xml);
    let (mut counted, mut inside) = (false, false);
    while let Ok(event) = reader.read_event() {
        match event {
            Event::Start(tag) | Event::Empty(tag)
                if tag.local_name().as_ref().starts_with(b"testsuite") =>
            {
                let bad = tag.attributes().flatten().any(|a| {
                    let number = String::from_utf8_lossy(&a.value).trim().parse::<u64>();
                    matches!(a.key.as_ref(), b"failures" | b"errors") && number.is_ok_and(|n| n > 0)
                });
                counted |= bad;
            }
            Event::Start(tag) if tag.local_name().as_ref() == b"testcase" => inside = true,
            Event::End(tag) if tag.local_name().as_ref() == b"testcase" => inside = false,
            Event::Start(tag) | Event::Empty(tag)
                if !inside && matches!(tag.local_name().as_ref(), b"error" | b"failure") =>
            {
                return true;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    counted && !cases.iter().any(|c| c.failed || c.flaky)
}

/// The tests in a JUnit report. Tools differ in how they nest suites and in which attributes
/// they write, so this takes only what it needs and asks for no fixed layout.
pub(crate) fn cases(xml: &str) -> Result<Vec<Case>> {
    let bad = || "it is not valid XML".to_owned();
    let mut reader = quick_xml::Reader::from_str(xml);
    let (mut out, mut open): (Vec<Case>, Option<Case>) = (Vec::new(), None);
    // Whether the text now belongs to a failure.
    let mut inside = false;
    let (mut depth, mut suites) = (0_usize, Vec::new());
    loop {
        let event = reader.read_event().map_err(|_| bad())?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
        match event {
            Event::Start(tag) | Event::Empty(tag) => {
                let mut fields = BTreeMap::new();
                for a in tag.attributes().flatten() {
                    let key = String::from_utf8_lossy(a.key.as_ref()).into_owned();
                    let value = a.normalized_value(XmlVersion::Implicit1_0);
                    fields.insert(key, value.map_err(|_| bad())?.into_owned());
                }
                let mut field = |key: &str| fields.remove(key).unwrap_or_default();
                let tag = tag.local_name();
                match (tag.as_ref(), &mut open) {
                    (b"testsuite", _) if !empty => suites.push(field("name")),
                    (b"testcase", _) => {
                        // Some tools say only here that a test failed or did not run.
                        let said = [field("status"), field("result")].map(|s| s.to_lowercase());
                        let says = |all: &[&str]| said.iter().any(|s| all.contains(&s.as_str()));
                        let case = Case {
                            suite: suites.join(" "),
                            failed: says(&["failed", "failure", "error"]),
                            skipped: says(&["notrun", "disabled", "skipped", "suppressed"]),
                            name: field("name"),
                            class: field("classname"),
                            file: field("file"),
                            ..Case::default()
                        };
                        match empty {
                            true => out.push(case),
                            false => open = Some(case),
                        }
                    }
                    (b"skipped", Some(case)) => case.skipped = true,
                    (
                        kind @ (b"failure" | b"error" | b"flakyFailure" | b"flakyError"),
                        Some(case),
                    ) => {
                        match kind.starts_with(b"flaky") {
                            true => case.flaky = true,
                            false => case.failed = true,
                        }
                        if case.message.is_empty() {
                            case.message = field("message");
                        }
                        inside = !empty;
                    }
                    _ => {}
                }
            }
            Event::End(tag) => match tag.local_name().as_ref() {
                b"testcase" => out.extend(open.take()),
                b"testsuite" => drop(suites.pop()),
                b"failure" | b"error" | b"flakyFailure" | b"flakyError" => inside = false,
                _ => {}
            },
            Event::Text(text) if inside => {
                if let Some(case) = &mut open {
                    case.text += &text.xml10_content().map_err(|_| bad())?;
                }
            }
            Event::CData(text) if inside => {
                if let Some(case) = &mut open {
                    case.text += &text.xml10_content().map_err(|_| bad())?;
                }
            }
            Event::GeneralRef(name) if inside => {
                let known = name
                    .resolve_char_ref()
                    .map_err(|_| bad())?
                    .map(String::from);
                let name = name.decode().map_err(|_| bad())?;
                let known = known.or_else(|| {
                    quick_xml::escape::resolve_predefined_entity(&name).map(str::to_owned)
                });
                if let Some(case) = &mut open {
                    case.text += &known.unwrap_or_default();
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    match open {
        // The run was cut off while it wrote this.
        None if depth == 0 => Ok(out),
        _ => Err(bad().into()),
    }
}

/// Whether an answer of JavaScript says that a name does not exist. An assertion about errors can
/// catch that and fail with it.
pub fn lacks(text: &str) -> bool {
    let signs = [
        "is not a function",
        "is not a constructor",
        "is not defined",
        "Cannot read properties of undefined",
    ];
    signs.iter().any(|s| text.contains(s))
}

impl Case {
    /// Whether the test itself is in this file, as far as the report says.
    fn is_in(&self, paths: &Paths, path: &str) -> bool {
        if paths.find(&self.file).is_some_and(|f| f == path) {
            return true;
        }
        // pytest writes tests/test_a.py as tests.test_a, with a class behind it.
        let python = path.strip_suffix(".py").is_some_and(|stem| {
            let rest = self.class.strip_prefix(&stem.replace('/', "."));
            rest.is_some_and(|r| r.is_empty() || r.starts_with('.'))
        });
        // vitest writes the file itself there.
        python || paths.find(&self.class).is_some_and(|f| f == path)
    }

    /// Whether an assertion failed, and not something else on the way to it.
    pub fn asserted(&self, family: &str) -> bool {
        if family != "python" && (lacks(&self.message) || lacks(&self.text)) {
            return false;
        }
        let starts = ["assert", "AssertionError", "Failed: DID NOT RAISE"];
        starts
            .iter()
            .any(|s| self.message.trim_start().starts_with(s))
            || self.text.contains("ERR_ASSERTION")
            || self.text.trim_start().starts_with("AssertionError")
    }

    /// The first line that says what went wrong.
    pub fn why(&self) -> &str {
        // Rust says only where on that line, and the reason on the next one.
        let panic = self.text.split_once("panicked at ");
        let panic = panic.and_then(|(_, rest)| rest.split_once('\n'));
        let texts = [
            panic.map_or("", |(_, rest)| rest),
            &self.message,
            &self.text,
        ];
        let mut lines = texts.into_iter().flat_map(str::lines).map(str::trim);
        lines.find(|l| !l.is_empty()).unwrap_or_default()
    }

    /// Where in the file it failed. The outer `None` means that it has to do with other files.
    fn at(&self, paths: &Paths, place: &Place) -> Option<Option<usize>> {
        let mut lines = paths.lines(&self.text, place.path);
        lines.extend(paths.lines(&self.message, place.path));
        // Python ends with the innermost call. JavaScript and Java start with it, as `at ...`.
        let first = self.text.lines().any(|l| l.trim_start().starts_with("at "));
        if first {
            lines.reverse();
        }
        if let Some(line) = lines.iter().rev().find(|l| place.holds(**l)) {
            return Some(Some(*line));
        }
        let bare = self.name.split(['[', '(']).next().unwrap_or(&self.name);
        let named = || {
            place
                .name
                .is_some_and(|n| bare.rsplit([':', '.', ' ']).next() == Some(n))
        };
        let whole = place.lines.is_none();
        let here = (whole || named()) && self.is_in(paths, place.path);
        here.then_some(None)
    }
}

fn junit_report(text: &str, paths: &Paths, place: &Place) -> Result<Vec<String>> {
    let all = cases(text)?;
    let mut found: Vec<_> = all
        .iter()
        .filter(|c| c.failed || c.flaky)
        .filter_map(|c| Some((c, c.at(paths, place)?)))
        .collect();
    if found.is_empty() {
        return Ok(Vec::new());
    }
    found.sort_by_key(|(c, _)| !c.failed);
    let failed = found.iter().filter(|(c, _)| c.failed).count();
    let flaky = found.len() - failed;
    let mut parts = Vec::new();
    if failed > 0 {
        parts.push(format!("{failed} failed here"));
    }
    if flaky > 0 {
        parts.push(format!("{flaky} passed only when run again"));
    }
    let mut out = vec![format!(
        "of {}, {}",
        count(all.len(), "test"),
        parts.join(" and ")
    )];
    for (case, line) in found.iter().take(FAILURES) {
        let why = case.why();
        let why = &why[..why.floor_char_boundary(MESSAGE)];
        let line = line.map(|l| format!(", line {l}")).unwrap_or_default();
        out.push(format!("  {}{line}: {why}", case.name));
    }
    if found.len() > FAILURES {
        out.push(format!("  and {} more", found.len() - FAILURES));
    }
    Ok(out)
}

/// The parts of a SARIF report that say what is wrong where. The standard has many more.
#[derive(Deserialize)]
pub(crate) struct Sarif {
    pub runs: Vec<Run>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Run {
    pub tool: Tool,
    /// The outer `None` means that the report does not have it, the inner one that it has `null`.
    #[serde(default, deserialize_with = "given")]
    results: Option<Option<Vec<Finding>>>,
    #[serde(default)]
    pub invocations: Option<Vec<Invocation>>,
    /// Which of several runs of one tool this is, such as one for each language.
    pub automation_details: Option<Details>,
    /// The files that a result can name by number.
    #[serde(default)]
    artifacts: Option<Vec<Listed>>,
}

fn given<'de, D: serde::Deserializer<'de>>(
    from: D,
) -> std::result::Result<Option<Option<Vec<Finding>>>, D::Error> {
    Option::deserialize(from).map(Some)
}

impl Run {
    /// Without a list, the tool did not get as far as looking. An empty one says that all is well.
    pub fn results(&self) -> Option<&Vec<Finding>> {
        self.results.as_ref()?.as_ref()
    }
}

#[derive(Deserialize)]
struct Listed {
    location: Option<Artifact>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Invocation {
    pub execution_successful: Option<bool>,
    #[serde(default)]
    tool_execution_notifications: Option<Vec<Notice>>,
    #[serde(default)]
    tool_configuration_notifications: Option<Vec<Notice>>,
}

/// What a tool says about its own run, such as a file that it could not read.
#[derive(Deserialize)]
struct Notice {
    level: Option<String>,
    message: Option<Message>,
}

impl Invocation {
    /// The first line of each trouble that the tool had.
    pub fn troubles(&self) -> impl Iterator<Item = &str> {
        let all = [
            &self.tool_execution_notifications,
            &self.tool_configuration_notifications,
        ];
        let all = all.into_iter().flatten().flatten();
        // The standard says that one without a level is a warning.
        let bad = all.filter(|n| !matches!(n.level.as_deref(), Some("none" | "note")));
        bad.map(|n| {
            let text = n.message.as_ref().and_then(|m| m.text.as_deref());
            text.and_then(|t| t.lines().next())
                .unwrap_or("no reason given")
        })
    }
}

#[derive(Deserialize)]
pub(crate) struct Details {
    pub id: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct Tool {
    pub driver: Driver,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Driver {
    pub name: String,
    version: Option<Value>,
    semantic_version: Option<Value>,
    #[serde(default)]
    rules: Option<Vec<Rule>>,
}

#[derive(Deserialize)]
struct Rule {
    id: Option<String>,
}

impl Driver {
    pub fn version(&self) -> Option<String> {
        let found = self.semantic_version.as_ref().or(self.version.as_ref())?;
        Some(
            found
                .as_str()
                .map_or_else(|| found.to_string(), str::to_owned),
        )
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Finding {
    rule_id: Option<String>,
    rule: Option<Rule>,
    rule_index: Option<i64>,
    baseline_state: Option<String>,
    level: Option<String>,
    /// Anything but `fail` is no problem, such as `pass`.
    kind: Option<String>,
    message: Message,
    #[serde(default)]
    locations: Vec<Location>,
    /// A person decided to live with it.
    #[serde(default)]
    suppressions: Option<Vec<Value>>,
}

#[derive(Deserialize)]
pub(crate) struct Message {
    text: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Location {
    physical_location: Option<Physical>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Physical {
    artifact_location: Option<Artifact>,
    region: Option<Region>,
}

#[derive(Deserialize)]
pub(crate) struct Artifact {
    uri: Option<String>,
    index: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Region {
    start_line: Option<usize>,
}

impl Finding {
    /// Whether the tool found a problem at all.
    pub fn counts(&self) -> bool {
        self.kind.as_deref().is_none_or(|k| k == "fail")
            && self.baseline_state.as_deref() != Some("absent")
    }

    /// Whether a person decided to live with it.
    pub fn quiet(&self) -> bool {
        self.suppressions.as_ref().is_some_and(|s| !s.is_empty())
    }

    /// The first line of what the tool says.
    pub fn message(&self) -> &str {
        let text = self.message.text.as_deref().unwrap_or_default();
        text.lines().next().unwrap_or_default()
    }

    pub fn rule<'a>(&'a self, run: &'a Run) -> Option<&'a str> {
        let named = self.rule.as_ref().and_then(|r| r.id.as_deref());
        let listed = || {
            let at = usize::try_from(self.rule_index?).ok()?;
            run.tool.driver.rules.as_ref()?.get(at)?.id.as_deref()
        };
        self.rule_id.as_deref().or(named).or_else(listed)
    }

    /// The first file that it names, as the report writes it, and the line there.
    pub fn first(&self, run: &Run) -> Option<(String, Option<usize>)> {
        self.locations.iter().find_map(|l| {
            let at = l.physical_location.as_ref()?;
            let file = at.artifact_location.as_ref()?;
            let listed = || {
                let at = usize::try_from(file.index?).ok()?;
                let file = run.artifacts.as_ref()?.get(at)?.location.as_ref()?;
                file.uri.as_deref()
            };
            let uri = file.uri.as_deref().or_else(listed)?;
            Some((decode(uri), at.region.as_ref().and_then(|r| r.start_line)))
        })
    }
}

fn sarif_report(text: &str, paths: &Paths, place: &Place) -> Result<Vec<String>> {
    let all: Sarif = serde_json::from_str(text).map_err(|_| "it is not valid SARIF")?;
    let mut out = Vec::new();
    for run in all.runs {
        if matches!(run.results, Some(None)) {
            out.push(format!("{} did not finish", run.tool.driver.name));
        }
        let mut found = Vec::new();
        for f in run.results().into_iter().flatten() {
            if f.quiet() || !f.counts() {
                continue;
            }
            let at = f.locations.iter().filter_map(|l| {
                let at = l.physical_location.as_ref()?;
                let uri = at.artifact_location.as_ref()?.uri.as_deref()?;
                let here = paths.find(&decode(uri))? == place.path;
                here.then(|| at.region.as_ref().and_then(|r| r.start_line))
            });
            let mut at = at.filter(|l| match l {
                Some(line) => place.holds(*line),
                None => place.lines.is_none(),
            });
            let Some(line) = at.next() else { continue };
            let level = f.level.as_deref().unwrap_or("warning");
            let rank = ["error", "warning"].iter().position(|l| *l == level);
            found.push((rank.unwrap_or(2), line, level, f));
        }
        if found.is_empty() {
            continue;
        }
        found.sort_by_key(|(rank, line, ..)| (*rank, *line));
        let what = count(found.len(), "problem");
        out.push(format!("{} found {what} here", run.tool.driver.name));
        // One line for each rule, because a tool often repeats itself.
        let mut rules: Vec<(&str, &str, &Finding, Vec<String>)> = Vec::new();
        for (_, line, level, f) in found {
            let rule = f.rule_id.as_deref().unwrap_or("no rule");
            let line = line.map(|l| l.to_string());
            match rules.iter_mut().find(|r| (r.0, r.1) == (level, rule)) {
                Some(known) => known.3.extend(line),
                None => rules.push((level, rule, f, line.into_iter().collect())),
            }
        }
        for (level, rule, f, lines) in rules.iter().take(FINDINGS) {
            let places = some(lines.iter().map(String::as_str));
            let at = match lines.len() {
                0 => String::new(),
                1 => format!(", line {places}"),
                _ => format!(", lines {places}"),
            };
            let text = f.message();
            let text = &text[..text.floor_char_boundary(MESSAGE)];
            out.push(format!("  {level} {rule}{at}: {text}"));
        }
        if rules.len() > FINDINGS {
            let more = count(rules.len() - FINDINGS, "more rule");
            out.push(format!("  and problems with {more}"));
        }
    }
    Ok(out)
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Tests,
    Problems,
    Coverage,
}

/// What a report is about, by its text, and where that text really starts.
pub(crate) fn kind(text: &str) -> (Kind, &str) {
    let start = text.trim_start_matches('\u{feff}').trim_start();
    let runs = || start.contains("\"runs\"") && !start.contains("\"executed_lines\"");
    let kind = match start.starts_with('{') {
        _ if start.starts_with('<') => Kind::Tests,
        true if runs() => Kind::Problems,
        _ => Kind::Coverage,
    };
    (kind, start)
}

/// What one report says about a place. It is recognized by its text, because names vary.
fn say(files: &Snapshot, report: &str, text: &str, place: &Place) -> Result<Vec<String>> {
    let paths = Paths::new(files, report);
    let (kind, start) = kind(text);
    match kind {
        Kind::Tests => return junit_report(start, &paths, place),
        Kind::Problems => return sarif_report(start, &paths, place),
        Kind::Coverage => {}
    }
    let coverage = match start.starts_with('{') {
        true => python_report(start, &paths, place.path)?,
        false => lcov_report(start, &paths, place.path)?,
    };
    Ok(coverage.say(files, place))
}

/// The lines of every file that each test ran, as `(test, path, line, still current)`. Only the
/// reports of coverage.py know this.
pub fn tests(files: &Snapshot) -> Vec<(String, String, usize, bool)> {
    let mut out = Vec::new();
    let own = files.config.iter().flat_map(|c| &c.reports);
    let all: BTreeSet<_> = own.map(String::as_str).chain(USUAL).collect();
    for report in all.into_iter().filter(|r| r.ends_with(".json")) {
        // `links` on a file says why a report cannot be read.
        let Ok(Some(text)) = read(files.root(), report) else {
            continue;
        };
        let Ok(all) = serde_json::from_str::<Python>(&text) else {
            continue;
        };
        let paths = Paths::new(files, report);
        let written = modified(&files.root().join(report));
        for (path, file) in all.files {
            let Some(path) = paths.find(&path) else {
                continue;
            };
            let current = written >= modified(&files.root().join(&path));
            for (line, names) in file.contexts {
                for name in names {
                    let name = name.rsplit_once('|').map_or(name.as_str(), |(n, _)| n);
                    // `test|setup` and `test|run` are parts of one test, and no name means no test.
                    let bare = name.split('[').next().unwrap_or(name);
                    let Some((file, rest)) = bare.split_once("::") else {
                        continue;
                    };
                    let Some(file) = paths.find(file) else {
                        continue;
                    };
                    let name = rest.rsplit("::").next().unwrap_or(rest);
                    out.push((format!("{file}#{name}"), path.clone(), line, current));
                }
            }
        }
    }
    out
}

/// What the reports in this checkout say about a place, in a few lines each.
pub fn about(files: &Snapshot, place: &Place) -> Vec<String> {
    if place.path.ends_with(".md") {
        return Vec::new();
    }
    let own = files.config.iter().flat_map(|c| &c.reports);
    let own: BTreeSet<_> = own.map(String::as_str).collect();
    let edited = modified(&files.root().join(place.path));
    let usual = USUAL.iter().copied().filter(|r| !own.contains(r));
    let (mut out, mut said) = (Vec::new(), BTreeSet::new());
    for report in own.iter().copied().chain(usual) {
        let found = match read(files.root(), report) {
            Ok(None) if own.contains(report) => Err("it does not exist here yet".into()),
            Ok(None) => continue,
            Ok(Some(text)) => say(files, report, &text, place),
            Err(e) => Err(e),
        };
        let mut lines = match found {
            // Two formats of one run say the same.
            Ok(lines) if lines.is_empty() || !said.insert(lines[0].clone()) => continue,
            Ok(lines) => lines,
            Err(e) => {
                out.push(format!("{report} was not read: {e}"));
                continue;
            }
        };
        let written = modified(&files.root().join(report));
        if written < edited {
            // Its line numbers belong to other text.
            out.push(format!(
                "{report} is older than the last edit of this file. Run the tests again for what they say about it"
            ));
            continue;
        }
        let age = written.map_or(String::new(), |t| format!(", {}", ago(t)));
        lines[0] += &format!(", says {report}{age}");
        out.extend(lines);
    }
    out
}
