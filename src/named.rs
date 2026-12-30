//! The single tests in a source file, and what they say when only they run. A test belongs to a
//! note when it names the note's code, in a comment above it or inside it.
use crate::{
    Result, graph::family, links::Source, reports, snapshot::Snapshot, symbols::symbols, tools,
};
use anstream::adapter::strip_str;
#[cfg(unix)]
use rustix::process::{Pid, Signal, kill_process_group};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

/// How many bytes from the end of a program's output are kept.
const TAIL: usize = 64 << 10;
/// How long a program that was asked to stop may take to end.
const GRACE: Duration = Duration::from_secs(5);

/// What a test says if its whole file could not be loaded.
pub(crate) const UNLOADED: &str = "its file could not be loaded";

/// What a test in a copy says if it did not reach an assertion that failed.
pub(crate) const UNSURE: &str = "it stopped before an assertion failed";

/// What a test of Rust says if it passed in a program that did not finish.
const EARLY: &str = "its program ended before all of its tests did";

/// Where tests run that are not run in the checkout.
#[derive(Default)]
pub struct Away {
    /// All that a program there gets to know. Anything else could lead it to the checkout.
    pub env: Vec<(OsString, OsString)>,
    /// Names the process group of what runs now, so that it can be stopped if Undercar ends.
    pub group: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct Test {
    pub path: String,
    pub name: String,
    /// The Rust modules or Python classes around it in this file, such as `tests::`.
    pub inside: String,
    /// With the comments and attributes above it.
    pub text: String,
    /// First and last line of that text, counted from 1.
    pub lines: (usize, usize),
}

/// What a test said.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Passed,
    Failed(String),
    Skipped,
    /// It should have run and did not, such as code that does not compile.
    DidNotRun(String),
    /// Undercar could not find out, which says nothing about the test.
    Unknown(String),
}

/// Whether a line belongs to the function below it.
pub(crate) fn above(line: &str) -> bool {
    let line = line.trim_start();
    ["#", "//", "/*", "*", "@"]
        .iter()
        .any(|s| line.starts_with(s))
}

/// The first line of what belongs to the function or module in this line, both counted from 0.
pub(crate) fn top(lines: &[&str], mut line: usize) -> usize {
    // How many brackets a line leaves open, without those in its strings.
    let open = |l: &str| {
        let mut depth = 0isize;
        let mut rest = l.chars();
        while let Some(c) = rest.next() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                '"' | '\'' if rest.as_str().contains(c) => {
                    while let Some(inner) = rest.next() {
                        match inner {
                            '\\' => drop(rest.next()),
                            _ if inner == c => break,
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        depth
    };
    while line > 0 {
        let last = lines[line - 1].trim();
        if above(last) {
            line -= 1;
            continue;
        }
        // The end of a mark that takes several lines.
        if !last.ends_with([')', ']']) {
            break;
        }
        let mut depth = 0;
        let start = (0..line).rev().find(|i| {
            depth += open(lines[*i]);
            depth >= 0
        });
        match start {
            Some(i) if lines[i].trim_start().starts_with(['@', '#']) => line = i,
            _ => break,
        }
    }
    line
}

/// The name of a test that starts here in JavaScript: `test('name', …)` or `it.skip("name", …)`.
fn called(line: &str, next: &str) -> Option<String> {
    let line = line.trim_start();
    let rest = line.strip_prefix("test").or(line.strip_prefix("it"))?;
    let (word, rest) = rest.split_once('(')?;
    let plain = |c: char| c.is_alphanumeric() || c == '.';
    if !(word.is_empty() || word.starts_with('.')) || !word.chars().all(plain) {
        return None;
    }
    // The table of `test.each([…])(` comes first, if it is on the same line.
    let rest = match word.ends_with(".each") {
        true => rest.rsplit_once(")(")?.1,
        false => rest,
    };
    let rest = if rest.trim().is_empty() { next } else { rest };
    let rest = rest.trim_start();
    let quote = rest.chars().next().filter(|c| "'\"`".contains(*c))?;
    let mut name = String::new();
    let mut rest = rest[1..].chars();
    loop {
        match rest.next()? {
            '\\' => name.push(rest.next()?),
            c if c == quote => return Some(name),
            c => name.push(c),
        }
    }
}

/// The tests in a source file, in order. Tests that a macro writes are not seen.
pub fn tests(path: &str, text: &str) -> Vec<Test> {
    let lines: Vec<_> = text.lines().collect();
    let up = |line: usize| top(&lines, line);
    let test = |name: String, inside: String, start: usize, end: usize| Test {
        path: path.into(),
        name,
        inside,
        text: lines[up(start)..end.min(lines.len())].join("\n"),
        lines: (up(start) + 1, end.min(lines.len())),
    };
    if !matches!(family(path), "rust" | "python") {
        // Any other ending counts as JavaScript there.
        if symbols(path, "").is_none() {
            return Vec::new();
        }
        let next = |i: usize| lines.get(i + 1).copied().unwrap_or_default();
        let found = (0..lines.len()).filter_map(|i| Some((i, called(lines[i], next(i))?)));
        return found
            .map(|(i, name)| {
                let indent = |l: &str| l.len() - l.trim_start().len();
                let closes =
                    |l: &&str| indent(l) == indent(lines[i]) && l.trim().starts_with(['}', ')']);
                let end = match lines[i].trim_end().ends_with(';') {
                    true => Some(0),
                    false => lines[i + 1..].iter().position(closes).map(|n| n + 1),
                };
                test(name, String::new(), i, i + 1 + end.unwrap_or(0))
            })
            .collect();
    }
    let found = symbols(path, text).and_then(Result::ok).unwrap_or_default();
    let holder = match family(path) {
        "python" => "class",
        _ => "module",
    };
    let (modules, found): (Vec<_>, Vec<_>) = found.into_iter().partition(|s| s.kind == holder);
    let inside = |at: usize| {
        let mut around: Vec<_> = modules
            .iter()
            .filter(|m| m.lines.0 <= at && at <= m.lines.1)
            .collect();
        around.sort_by_key(|m| m.lines.0);
        let names = around.into_iter().map(|m| format!("{}::", m.name));
        names.collect::<String>()
    };
    let found = found.into_iter().filter(|s| s.kind != "class");
    let all = found.map(|s| {
        let inside = inside(s.lines.0);
        test(s.name, inside, s.lines.0 - 1, s.lines.1)
    });
    let marked = |t: &Test| {
        let mut marks = t.text.lines().map(str::trim);
        let mut marks = marks
            .by_ref()
            .take_while(|l| above(l) || !l.contains("fn "));
        marks.any(|l| l.starts_with("#[") && (l.contains("test]") || l.contains("test(")))
    };
    all.filter(|t| match family(path) {
        "rust" => marked(t),
        _ => t.name.starts_with("test"),
    })
    .collect()
}

/// How Cargo names the tests of a file in the program that starts at `root`: `pump::valve::` for
/// `src/pump/valve.rs` in `src/main.rs`. `None` if the file cannot be part of it.
fn module(root: &str, path: &str) -> Option<String> {
    if root == path {
        return Some(String::new());
    }
    let folder = root.rsplit_once('/').map_or("", |(folder, _)| folder);
    let path = path.strip_prefix(folder)?.trim_start_matches('/');
    let mut names: Vec<_> = path.strip_suffix(".rs")?.split('/').collect();
    if names.last() == Some(&"mod") {
        names.pop();
    }
    Some(names.into_iter().map(|n| format!("{n}::")).collect())
}

/// The words before `.skip(` that stand for tests in JavaScript. Other things have that too.
const GROUPS: [&str; 4] = ["describe", "suite", "context", "test.describe"];
const SINGLE: [&str; 3] = ["test", "it", "t"];

/// Whether a line of JavaScript calls one of these: `it.skip(`, but not `items.skip(`.
fn calls(line: &str, names: &[&str], ends: &[&str]) -> bool {
    let named = |before: &str| {
        names.iter().any(|n| {
            let rest = before.strip_suffix(n);
            rest.is_some_and(|r| !r.ends_with(|c: char| c.is_alphanumeric() || "_$.".contains(c)))
        })
    };
    let mut places = ends.iter().flat_map(|e| line.match_indices(e));
    places.any(|(at, _)| named(&line[..at]))
}

/// How often a text says that a test should not count.
pub fn skips(path: &str, text: &str) -> usize {
    let marks: &[&str] = match family(path) {
        "rust" => &["#[ignore"],
        "python" => &[
            "mark.skip",
            "mark.xfail",
            "pytest.skip(",
            "unittest.skip",
            "skipTest(",
        ],
        _ => {
            let ends = [".skip(", ".skipIf(", ".todo(", ".skip.each("];
            let off = |l: &&str| calls(l, &SINGLE, &ends);
            return text.lines().filter(off).count();
        }
    };
    marks.iter().map(|m| text.matches(m).count()).sum()
}

/// The lines that switch off a whole group of tests, counted from 1.
pub fn skipped_groups(path: &str, text: &str) -> Vec<usize> {
    let tests = tests(path, text);
    if tests.is_empty() {
        return Vec::new();
    }
    let outside = |n: usize| !tests.iter().any(|t| t.lines.0 <= n && n <= t.lines.1);
    let off = |(n, line): (usize, &str)| {
        let line = line.trim_start();
        match family(path) {
            "rust" => false,
            "python" => {
                outside(n)
                    && (line.starts_with('@')
                        || line.starts_with("pytestmark")
                        || line.contains("allow_module_level"))
                    && skips(path, line) > 0
            }
            // With `only`, the others in the file do not run.
            _ => {
                let all = [&GROUPS[..], &SINGLE[..]].concat();
                ["xdescribe(", "fdescribe("]
                    .iter()
                    .any(|s| line.starts_with(s))
                    || calls(line, &GROUPS, &[".skip(", ".skipIf("])
                    || calls(line, &all, &[".only("])
            }
        }
    };
    let lines = text.lines().enumerate().map(|(i, l)| (i + 1, l));
    lines.filter(|l| off(*l)).map(|(n, _)| n).collect()
}

/// The folder and the words of a command. `None` if it needs a shell for more than a folder.
fn words(command: &str) -> Option<(&str, Vec<&str>)> {
    let inner = command
        .strip_prefix("(cd ")
        .and_then(|c| c.strip_suffix(')'));
    let (folder, command) = match inner {
        Some(inner) => inner.split_once(" && ")?,
        None => ("", command),
    };
    let shell = |c: char| "&|;<>()$`'\"\\*".contains(c);
    (!command.contains(shell)).then(|| (folder, command.split_whitespace().collect()))
}

/// Python and its options from the first line of a program, without those that make it ignore
/// `PYTHONPATH`. `None` if there are none of these, or if the line is not that simple.
#[cfg(unix)]
fn deaf(program: &[u8]) -> Option<Vec<String>> {
    let line = program.strip_prefix(b"#!")?.split(|b| *b == b'\n').next()?;
    let (python, options) = std::str::from_utf8(line)
        .ok()?
        .trim()
        .split_once([' ', '\t'])?;
    let name = Path::new(python).file_name()?.to_str()?;
    let options = options.trim().strip_prefix('-')?;
    // The others take a value, or are none.
    let simple = options.chars().all(|c| "bBdEiIOPqRsSuv".contains(c));
    if !name.starts_with("python") || !simple || !options.contains(['E', 'I']) {
        return None;
    }
    // `-I` also leaves out the packages of the person, as `-s` does.
    let rest = options.replace('E', "").replace('I', "s");
    let mut start = vec![python.to_owned()];
    if !rest.is_empty() {
        start.push(format!("-{rest}"));
    }
    Some(start)
}

/// This repository's commands: those that a person chose, then those that its files suggest.
fn commands(files: &Snapshot) -> Vec<String> {
    let own = files.config.as_ref().and_then(|c| c.tools.get("checks"));
    let own = own.into_iter().flatten().cloned();
    own.chain(tools::checks(files)).collect()
}

/// What each test said, by its place in the list. One run answers for all tests of a program.
type Answers = Vec<(usize, Said)>;

struct Run<'a> {
    files: &'a Snapshot,
    tests: &'a [Test],
    until: Instant,
    away: &'a Away,
}

impl Run<'_> {
    /// Runs a command in a folder of the checkout. The outer error says why it did not work.
    fn start(
        &self,
        folder: &str,
        argv: &[String],
    ) -> std::result::Result<(Option<i32>, String), String> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("there was no time left".into());
        }
        let mut command = Command::new(&argv[0]);
        let place = self.files.root().join(folder);
        if self.away.group.is_some() {
            command.env_clear().env("PWD", &place);
        }
        command
            .args(&argv[1..])
            .envs(self.away.env.iter().map(|(name, value)| (name, value)))
            .current_dir(place);
        match watch(&mut command, Some(left), self.away.group.as_deref()) {
            Ok((Some(status), output)) => Ok((status.code(), output)),
            Ok((None, _)) => Err("it took too long".into()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// The tests of one crate.
    fn rust(&self, folder: &str, which: &[usize]) -> std::result::Result<Answers, String> {
        let own = commands(self.files);
        let own = own.iter().filter_map(|c| words(c));
        let mut own = own.filter(|(at, w)| {
            *at == folder && w.starts_with(&["cargo", "test"]) && !w.contains(&"PACKAGE")
        });
        let base = own.next().map_or(vec!["cargo", "test"], |(_, w)| w);
        let mut base = base.into_iter().take_while(|w| *w != "--").peekable();
        // The packages of a workspace can hold tests with the same name in files with the same
        // name, so only the one of this folder is asked.
        let base = std::iter::from_fn(|| {
            loop {
                match base.next()? {
                    "--workspace" | "--all" => {}
                    "--exclude" => drop(base.next()),
                    word if word.starts_with("--exclude=") => {}
                    word => return Some(word),
                }
            }
        });
        let mut argv: Vec<_> = base.map(str::to_owned).collect();
        argv.push("--no-fail-fast".into());
        let inside = |path: &str| path[folder.len()..].trim_start_matches('/').to_owned();
        let target = |i: &usize| {
            let path = inside(&self.tests[*i].path);
            let name = path.strip_prefix("tests/")?.strip_suffix(".rs")?.to_owned();
            (!name.contains('/')).then_some(name)
        };
        // Other tests can be part of any program, so then all of them are asked.
        if let Some(mut targets) = which.iter().map(target).collect::<Option<Vec<_>>>() {
            targets.sort();
            targets.dedup();
            argv.extend(targets.into_iter().flat_map(|t| ["--test".into(), t]));
        }
        argv.extend(["--", "--format", "pretty"].map(str::to_owned));
        argv.extend(which.iter().map(|i| self.tests[*i].name.clone()));
        let (_, output) = self.start(folder, &argv)?;
        let mut lines = Vec::new();
        // Each program says how many tests it runs, and at its end how they went.
        let (mut part, mut parts, mut ended) = (0, Vec::new(), Vec::new());
        let counts = |line: &str| {
            let n = line
                .strip_prefix("running ")
                .and_then(|l| l.split_once(" test"));
            n.is_some_and(|(n, rest)| n.parse::<usize>().is_ok() && matches!(rest, "" | "s"))
        };
        let mut file = "";
        for line in output.lines().map(str::trim_start) {
            if let Some(rest) = line.strip_prefix("Running ") {
                let rest = rest.strip_prefix("unittests ").unwrap_or(rest);
                file = rest.split(" (").next().unwrap_or(rest);
            } else if counts(line) {
                part += 1;
            } else if line.starts_with("test result: ") {
                ended.push(part);
            } else if let Some((name, said)) = line
                .strip_prefix("test ")
                .and_then(|l| l.rsplit_once(" ... "))
            {
                let name = name.split(" - ").next().unwrap_or(name);
                lines.push((file, name, said));
                parts.push(part);
            }
        }
        // What a test started can bring the program down after its answer.
        for ((_, _, said), part) in lines.iter_mut().zip(parts) {
            if *said == "ok" && !ended.contains(&part) {
                *said = EARLY;
            }
        }
        if lines.is_empty() && !output.contains("running 0 tests") {
            let error = output.lines().find(|l| l.starts_with("error"));
            let error = error.unwrap_or("cargo test ran nothing").to_owned();
            if output.contains("could not compile") {
                let why = format!("the code does not compile, {error}");
                return Ok(which
                    .iter()
                    .map(|i| (*i, Said::DidNotRun(why.clone())))
                    .collect());
            }
            return Err(error);
        }
        let is = |test: &Test, file: &str, name: &str| {
            let module = module(file, &inside(&test.path));
            let rest =
                module.and_then(|m| name.strip_prefix(&format!("{m}{}{}", test.inside, test.name)));
            // `rstest` writes one test for each of its cases.
            rest.is_some_and(|r| r.is_empty() || r.starts_with("::case_"))
        };
        Ok(self.answers(which, |test| {
            let mut mine: Vec<_> = lines.iter().filter(|(f, n, _)| is(test, f, n)).collect();
            if mine.is_empty() {
                // `#[path]` and `include!` put a file into any module. Then the name is enough, if
                // no other test in the sources has it.
                let end = format!("{}{}", test.inside, test.name);
                let alike = |name: &str| name == end || name.ends_with(&format!("::{end}"));
                mine = lines.iter().filter(|(_, n, _)| alike(n)).collect();
                let sources = self.files.texts().filter(|(p, t)| {
                    p.ends_with(".rs") && p.starts_with(folder) && t.contains(&test.name)
                });
                let others: Vec<_> = sources
                    .flat_map(|(p, t)| tests(p, t))
                    .filter(|t| t.name == test.name)
                    .filter(|t| t.path != test.path || t.inside != test.inside)
                    .collect();
                let found = mine.len();
                mine.retain(|(f, n, _)| !others.iter().any(|t| is(t, f, n)));
                // Another test that is not where its file says could be the one that ran.
                let astray = |t: &Test| {
                    t.inside == test.inside && !lines.iter().any(|(f, n, _)| is(t, f, n))
                };
                if found > 0 && (mine.is_empty() || others.iter().any(astray)) {
                    let why = "it cannot be told from another test with the same name";
                    return vec![Said::Unknown(why.into())];
                }
            }
            // Only the end of a long output is kept.
            if mine.is_empty() && output.len() >= TAIL {
                return vec![Said::Unknown("its answer was lost in a long output".into())];
            }
            let mine = mine.into_iter();
            mine.map(|(_, name, said)| match *said {
                EARLY => Said::Unknown(EARLY.into()),
                "ok" => Said::Passed,
                said if said.starts_with("ignored") => Said::Skipped,
                said if said.starts_with("FAILED")
                    || output.contains(&format!("---- {name} stdout ----")) =>
                {
                    let why = panic(&output, name);
                    Said::Failed(
                        match self.away.group.is_some() && !self.asserted(folder, &output, name) {
                            true => format!("{UNSURE}: {why}"),
                            false => why,
                        },
                    )
                }
                // What a test's own programs print can stand where the answer should be.
                _ => Said::Unknown("other output hides its answer".into()),
            })
            .collect()
        }))
    }

    /// Whether a test of Rust stopped at an assertion, which the source shows: any other panic
    /// can mean that something is missing.
    fn asserted(&self, folder: &str, output: &str, name: &str) -> bool {
        let Some(text) = printed(output, name) else {
            return false;
        };
        let expected = [
            "did not panic as expected",
            "did not contain expected string",
        ];
        if expected.iter().any(|e| text.contains(e)) {
            return true;
        }
        let place = text.split_once("panicked at ").and_then(|(_, rest)| {
            let mut parts = rest.lines().next()?.trim_end_matches(':').rsplitn(3, ':');
            let column: usize = parts.next()?.parse().ok()?;
            let line: usize = parts.next()?.parse().ok()?;
            Some((parts.next()?, line, column))
        });
        let macro_there = place.and_then(|(path, line, column)| {
            // Cargo names it from the workspace, which can lie above or below this folder.
            let inside = Path::new(folder).join(path);
            let source = self.files.text(&inside.to_string_lossy());
            let line = source.or(self.files.text(path))?.lines().nth(line - 1)?;
            let at = line.char_indices().nth(column - 1)?.0;
            let (name, _) = line[at..].split_once('!')?;
            let plain = |c: char| c.is_alphanumeric() || "_:".contains(c);
            name.chars()
                .all(plain)
                .then(|| name.rsplit(':').next().unwrap_or(name))
        });
        let known = ["assert", "debug_assert", "prop", "panic", "unreachable"];
        macro_there.is_some_and(|m| known.iter().any(|k| m.starts_with(k)))
    }

    /// The worst answer for each test, because one name can stand for several runs.
    fn answers(&self, which: &[usize], find: impl Fn(&Test) -> Vec<Said>) -> Answers {
        let rank = |s: &Said| match s {
            Said::Failed(_) => 0,
            Said::Skipped => 1,
            Said::Unknown(_) => 2,
            _ => 3,
        };
        let worst = |i: &usize| {
            let found = find(&self.tests[*i]).into_iter().min_by_key(rank);
            (
                *i,
                found.unwrap_or_else(|| Said::DidNotRun("no test with this name ran".into())),
            )
        };
        which.iter().map(worst).collect()
    }

    /// Runs a tool that writes a report, and reads it. The number is how the tool ended.
    fn report(
        &self,
        folder: &str,
        argv: impl FnOnce(&str) -> Vec<String>,
    ) -> std::result::Result<(String, Option<i32>), String> {
        let place = match self.away.group.as_deref().and_then(Path::parent) {
            Some(copy) => tempfile::tempdir_in(copy),
            None => tempfile::tempdir(),
        };
        let place = place.map_err(|e| e.to_string())?;
        let report = place.path().join("report");
        let (code, output) = self.start(folder, &argv(&report.to_string_lossy()))?;
        let text = fs::read_to_string(&report).map_err(|_| {
            let mut lines = output.lines().rev().map(str::trim);
            let last = lines
                .find(|l| !l.is_empty())
                .unwrap_or("it wrote no report");
            format!("it wrote no report: {last}")
        })?;
        Ok((text, code))
    }

    /// `whole` says whether a case stands for the file of a test, which could not be loaded.
    fn cases(
        &self,
        which: &[usize],
        report: &str,
        same: impl Fn(&Test, &reports::Case) -> bool,
        whole: impl Fn(&Test, &reports::Case) -> bool,
    ) -> std::result::Result<Answers, String> {
        let cases = reports::cases(report).map_err(|e| e.to_string())?;
        Ok(self.answers(which, |test| {
            let mine = cases.iter().filter(|c| same(test, c) || whole(test, c));
            mine.map(|c| match () {
                () if c.failed && !same(test, c) => {
                    Said::Failed(format!("{UNLOADED}: {}", c.why()))
                }
                () if c.failed && self.away.group.is_some() && !c.asserted(family(&test.path)) => {
                    Said::Failed(format!("{UNSURE}: {}", c.why()))
                }
                () if c.failed => Said::Failed(c.why().to_owned()),
                () if c.skipped => Said::Skipped,
                () => Said::Passed,
            })
            .collect()
        }))
    }

    fn python(&self, which: &[usize]) -> std::result::Result<Answers, String> {
        let all = commands(self.files);
        let mut all = all.iter().filter_map(|c| words(c));
        let found = all.find(|(_, w)| w.contains(&"pytest"));
        let (folder, base) = found.ok_or("no pytest command is known here")?;
        let paths = self.paths(folder, which)?;
        let names: Vec<_> = which.iter().map(|i| self.tests[*i].name.as_str()).collect();
        let (report, code) = self.report(folder, |report| {
            // Folders that a person's command names would bring back every test.
            let here = self.files.root().join(folder);
            let base = base.iter().filter(|w| !here.join(w).exists());
            let mut argv: Vec<_> = base.map(|w| (*w).to_owned()).collect();
            argv.push(format!("--junitxml={report}"));
            argv.extend(["-k".into(), names.join(" or ")]);
            argv.extend(paths);
            // Not a program that only starts pytest, such as Poetry. The copy could hide what it
            // needs itself.
            #[cfg(unix)]
            if argv[0] == "pytest"
                && let Some(start) = self.listening(&here, "pytest")
            {
                argv.splice(..1, start);
            }
            argv
        })?;
        let stem = |test: &Test| {
            let stem = Path::new(&test.path).file_stem().unwrap_or_default();
            stem.to_string_lossy().into_owned()
        };
        let same = |test: &Test, case: &reports::Case| {
            if case.name.split('[').next() != Some(&test.name) {
                return false;
            }
            // `tests.test_a.TestA.TestB`, from the folder that pytest takes as its root.
            let full = |text: &str| {
                let parts = text.split(['.', '/']).filter(|p| !p.is_empty());
                parts.map(str::to_owned).collect::<Vec<_>>()
            };
            let mut case = full(&case.class);
            for class in test.inside.rsplit("::").filter(|c| !c.is_empty()) {
                if case.pop().as_deref() != Some(class) {
                    return false;
                }
            }
            let file = full(test.path.trim_end_matches(".py"));
            !case.is_empty() && (file.ends_with(&case) || case.ends_with(&file))
        };
        let mut all = self.cases(which, &report, same, |test, case| {
            // It is one failed case with the module as its name.
            let name = case.name.rsplit('.').next();
            case.failed && case.class.is_empty() && name == Some(&stem(test))
        })?;
        // With 1 a test failed or too little code was covered. Above that pytest itself stopped.
        if !matches!(code, Some(0 | 1)) {
            for (_, said) in all.iter_mut().filter(|(_, s)| *s == Said::Passed) {
                *said = Said::Unknown("pytest itself stopped with an error".into());
            }
        }
        Ok(all)
    }

    /// How to start a Python program in a copy if its first line keeps it from reading
    /// `PYTHONPATH`, as pipx writes it. Only that variable leads to the code of the copy. `None`
    /// if the program can start as usual.
    #[cfg(unix)]
    fn listening(&self, place: &Path, program: &str) -> Option<Vec<String>> {
        use std::os::unix::fs::PermissionsExt;
        self.away.group.as_ref()?;
        let (_, path) = self.away.env.iter().find(|(name, _)| name == "PATH")?;
        let mut all = std::env::split_paths(path).map(|p| place.join(p).join(program));
        let found = all.find(|p| {
            p.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })?;
        let mut start = deaf(&fs::read(&found).ok()?)?;
        start.push(found.to_str()?.into());
        Some(start)
    }

    /// The files of these tests as seen from a folder.
    fn paths(&self, folder: &str, which: &[usize]) -> std::result::Result<Vec<String>, String> {
        let mut paths = Vec::new();
        for i in which {
            let path = Path::new(&self.tests[*i].path).strip_prefix(folder);
            let path = path.map_err(|_| format!("its command runs in {folder}"))?;
            // `./` keeps a name that starts with a dash from being an option.
            let path = format!("./{}", path.to_string_lossy());
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        Ok(paths)
    }

    fn javascript(&self, which: &[usize]) -> std::result::Result<Answers, String> {
        let all = commands(self.files);
        let all: Vec<_> = all.iter().filter_map(|c| words(c)).collect();
        let runner = |name: &str| {
            all.iter().find_map(|(folder, words)| {
                let at = words.iter().position(|w| *w == name)?;
                Some((
                    *folder,
                    words[..=at]
                        .iter()
                        .map(|w| (*w).to_owned())
                        .collect::<Vec<_>>(),
                ))
            })
        };
        let names = which.iter().map(|i| pattern(&self.tests[*i].name));
        let names = names.collect::<Vec<_>>().join("|");
        // Suites come before the name, in different ways.
        let same = |test: &Test, name: &str| {
            let fixed = fixed(&test.name);
            match fixed == test.name {
                true => name == fixed || name.ends_with(&format!(" > {fixed}")),
                false => name.contains(fixed),
            }
        };
        let file = |test: &Test, path: &str| {
            Path::new(path).file_name() == Path::new(&test.path).file_name()
        };
        if let Some((folder, mut argv)) = runner("vitest") {
            let paths = self.paths(folder, which)?;
            let (report, _) = self.report(folder, |report| {
                argv.push("run".into());
                // vitest looks for this text in full paths.
                argv.extend(paths.iter().map(|p| p[2..].to_owned()));
                argv.extend(["-t".into(), names]);
                argv.push("--reporter=junit".into());
                argv.push(format!("--outputFile={report}"));
                argv
            })?;
            let same = |t: &Test, c: &reports::Case| file(t, &c.class) && same(t, &c.name);
            return self.cases(which, &report, same, |_, _| false);
        }
        if let Some((folder, mut argv)) = runner("jest") {
            let paths = self.paths(folder, which)?;
            let (report, _) = self.report(folder, |report| {
                argv.extend(["--json".into(), format!("--outputFile={report}")]);
                argv.push(format!("--testNamePattern={names}"));
                argv.push("--runTestsByPath".into());
                argv.extend(paths);
                argv
            })?;
            let report: Value = serde_json::from_str(&report).map_err(|e| e.to_string())?;
            let suites = report["testResults"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            return Ok(self.answers(which, |test| {
                let mine = suites
                    .iter()
                    .filter(|s| s["name"].as_str().is_some_and(|name| file(test, name)));
                let mut out = Vec::new();
                for suite in mine {
                    let cases = suite["assertionResults"].as_array();
                    if cases.is_none_or(Vec::is_empty) && suite["status"] == "failed" {
                        let why = first(&suite["message"]);
                        out.push(Said::Failed(format!("{UNLOADED}: {why}")));
                    }
                    for case in cases.into_iter().flatten() {
                        if same(test, case["title"].as_str().unwrap_or_default()) {
                            out.push(match case["status"].as_str() {
                                Some("passed") => Said::Passed,
                                Some("failed") => {
                                    let why = first(&case["failureMessages"][0]);
                                    let all = case["failureMessages"].to_string();
                                    let asserted = (why.contains("expect(")
                                        || why.contains("Assertion"))
                                        && !reports::lacks(&all);
                                    Said::Failed(match self.away.group.is_some() && !asserted {
                                        true => format!("{UNSURE}: {why}"),
                                        false => why,
                                    })
                                }
                                _ => Said::Skipped,
                            });
                        }
                    }
                }
                out
            }));
        }
        // Node runs tests by itself, and the script says what it needs for TypeScript.
        let mut folders = Path::new(&self.tests[which[0]].path).ancestors().skip(1);
        let script = folders.find_map(|folder| {
            let path = folder.join("package.json");
            let manifest = self
                .files
                .text(&path.to_string_lossy().replace('\\', "/"))?;
            let manifest: Value = serde_json::from_str(manifest).ok()?;
            Some((
                folder.to_str()?,
                manifest["scripts"]["test"].as_str()?.to_owned(),
            ))
        });
        let (folder, script) = script.ok_or("no command for single tests is known here")?;
        let node = words(&script).map(|(_, words)| words);
        let node = node.filter(|w| w[..].first() == Some(&"node") && w.contains(&"--test"));
        let node = node.ok_or("only vitest, jest and node --test are known for JavaScript")?;
        let paths = self.paths(folder, which)?;
        let (report, _) = self.report(folder, |report| {
            let own = node
                .iter()
                .filter(|w| w.starts_with('-') && !w.starts_with("--test-"));
            let mut argv = vec!["node".to_owned()];
            argv.extend(own.map(|w| (*w).to_owned()));
            argv.push("--test-reporter=junit".into());
            argv.push(format!("--test-reporter-destination={report}"));
            argv.push(format!("--test-name-pattern={names}"));
            argv.extend(paths);
            argv
        })?;
        // Node 22 writes a quotation mark with two levels of escapes.
        let same = |t: &Test, c: &reports::Case| same(t, &c.name.replace("&quot;", "\""));
        // A file that cannot be loaded fails as a test with the name of the file.
        self.cases(which, &report, same, |t, c| c.failed && file(t, &c.name))
    }
}

fn first(text: &Value) -> String {
    let mut lines = text.as_str().unwrap_or_default().lines().map(str::trim);
    lines.find(|l| !l.is_empty()).unwrap_or_default().to_owned()
}

/// The name up to where a runner fills something in, such as `%s`.
fn fixed(name: &str) -> &str {
    name.split(['%', '$']).next().unwrap_or(name)
}

fn pattern(name: &str) -> String {
    let mut out = String::new();
    for c in fixed(name).chars() {
        if r"\^$.|?*+()[]{}/".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// What a failed test of Rust printed, up to where the next one begins.
fn printed<'o>(output: &'o str, name: &str) -> Option<&'o str> {
    let (_, rest) = output.split_once(&format!("---- {name} stdout ----"))?;
    Some(rest.split("\n---- ").next().unwrap_or(rest))
}

/// The first line that says why it failed.
fn panic(output: &str, name: &str) -> String {
    let text = printed(output, name).and_then(|own| own.split_once("panicked at "));
    let text = text.map(|(_, rest)| rest.lines().skip(1).find(|l| !l.trim().is_empty()));
    text.flatten().unwrap_or("it failed").trim().to_owned()
}

/// Runs these tests and no others, as far as their runner allows. `away` is for
/// those that run in a copy.
pub fn run(files: &Snapshot, tests: &[Test], until: Instant, away: &Away) -> Vec<Said> {
    let run = Run {
        files,
        tests,
        until,
        away,
    };
    let mut groups: BTreeMap<(&str, &str), Vec<usize>> = BTreeMap::new();
    for (i, test) in tests.iter().enumerate() {
        let family = family(&test.path);
        let folder = match family {
            "rust" => {
                let mut folders = Path::new(&test.path).ancestors().skip(1);
                let own = |f: &&Path| {
                    let path = f.join("Cargo.toml");
                    files.exists(&path.to_string_lossy().replace('\\', "/"))
                };
                folders.find(own).and_then(Path::to_str).unwrap_or_default()
            }
            _ => "",
        };
        groups.entry((family, folder)).or_default().push(i);
    }
    let mut out = vec![Said::Unknown(String::new()); tests.len()];
    for ((family, folder), which) in groups {
        let said = match family {
            "rust" => run.rust(folder, &which),
            "python" => run.python(&which),
            _ => run.javascript(&which),
        };
        match said {
            Ok(said) => said.into_iter().for_each(|(i, said)| out[i] = said),
            Err(why) => which
                .iter()
                .for_each(|i| out[*i] = Said::Unknown(why.clone())),
        }
    }
    out
}

/// Everything a program printed, and how it ended. `None` if it had to be stopped.
fn watch(
    command: &mut Command,
    limit: Option<Duration>,
    group: Option<&Path>,
) -> Result<(Option<ExitStatus>, String)> {
    let file = match group.and_then(Path::parent) {
        Some(copy) => tempfile::NamedTempFile::new_in(copy)?,
        None => tempfile::NamedTempFile::new()?,
    };
    // One file for both keeps their order, and a full pipe cannot block the program.
    command
        .stdin(Stdio::null())
        .stdout(file.as_file().try_clone()?)
        .stderr(file.as_file().try_clone()?);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    let name = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .spawn()
        .map_err(|e| format!("cannot start {name}: {e}"))?;
    if let Some(group) = group {
        fs::write(group, child.id().to_string())?;
    }
    let start = Instant::now();
    let mut asked = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break (!asked).then_some(status);
        }
        if let Some(limit) = limit {
            let late = start.elapsed().checked_sub(limit);
            // A recorder can still save what it has when it is asked to stop.
            if late.is_some() && !asked {
                asked = true;
                stop(&mut child, false);
            } else if late.is_some_and(|l| l > GRACE) {
                stop(&mut child, true);
                child.wait()?;
                break None;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    if asked {
        // Programs that the test started can outlive it.
        stop(&mut child, true);
    }
    if let Some(group) = group {
        // Programs that the test started can outlive it, and would change the copy.
        stop(&mut child, true);
        fs::remove_file(group)?;
    }
    let all = fs::read(file.path())?;
    let text = String::from_utf8_lossy(&all[all.len().saturating_sub(TAIL)..]);
    // Without the codes that color a terminal. One that never ends would hide all that follows, so
    // each line begins anew.
    let lines = text.split('\n').map(|l| strip_str(l).to_string());
    Ok((status, lines.collect::<Vec<_>>().join("\n")))
}

/// Sends a signal to a program and all that it started.
#[cfg(unix)]
fn stop(child: &mut Child, force: bool) {
    let signal = if force { Signal::KILL } else { Signal::TERM };
    let _ = kill_process_group(Pid::from_child(child), signal);
}

#[cfg(not(unix))]
fn stop(child: &mut Child, _force: bool) {
    let _ = child.kill();
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn finds_tests_with_what_stands_above_them() {
        let rust = "fn help() {}\n\n/// UN-1\n#[test]\n#[ignore]\nfn a() {\n}\nmod m {\n    #[tokio::test]\n    async fn b() {}\n}\n";
        let python = "def helper(): pass\n\nclass TestX:\n    # UN-1\n    @mark.skip\n    def test_a(self):\n        assert 1\n";
        let script = "// UN-1\ntest('it\\'s \"a\"', () => {\n  test_b();\n});\ndescribe('x', () => {\n  it.skip(\n    `b`, () => {\n  });\n  it.each([1])('c %i', f);\n  items.test('no');\n  testing('no');\n});\n";
        for (path, text, names, first) in [
            (
                "a.rs",
                rust,
                "a b",
                "/// UN-1\n#[test]\n#[ignore]\nfn a() {\n}",
            ),
            (
                "a.py",
                python,
                "test_a",
                "    # UN-1\n    @mark.skip\n    def test_a(self):\n        assert 1",
            ),
            (
                "a.test.ts",
                script,
                "it's \"a\" b c %i",
                "// UN-1\ntest('it\\'s \"a\"', () => {\n  test_b();\n});",
            ),
        ] {
            let found = tests(path, text);
            let all: Vec<_> = found.iter().map(|t| t.name.as_str()).collect();
            assert_eq!(all.join(" "), names);
            assert_eq!(found[0].text, first);
        }
        assert!(tests("a.md", "test('a', f);").is_empty());
        assert_eq!(
            skips("a.rs", rust) + skips("a.py", python) + skips("a.js", script),
            3
        );
        assert_eq!(
            skips("a.rs", "it.skip(1)") + skips("a.js", "items.skip(1)"),
            0
        );
    }

    #[cfg(unix)]
    #[test]
    fn only_a_plain_first_line_of_python_is_changed() {
        let to = |line: &str| deaf(format!("{line}\nimport sys\n").as_bytes()).map(|w| w.join(" "));
        for (line, start) in [
            ("#!/v/bin/python -E", "/v/bin/python"),
            ("#!/v/bin/python3.13 -sE\r", "/v/bin/python3.13 -s"),
            ("#! /v/bin/python -I", "/v/bin/python -s"),
        ] {
            assert_eq!(to(line).as_deref(), Some(start));
        }
        for line in [
            "#!/v/bin/python",
            "#!/v/bin/python -s",
            "#!/v/bin/python -EXdev",
            "#!/v/bin/python -E -s",
            "#!/usr/bin/env -S python -E",
            "#!/bin/sh -E",
            "import sys",
        ] {
            assert_eq!(to(line), None, "{line}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn colors_and_links_of_a_terminal_are_left_out() {
        let print = r"printf '\033[1;31mred\033[0m \033]8;;https://a.b\033\\link\033]8;;\033\\\n\033]0;open\nred'";
        let (_, said) = watch(Command::new("sh").args(["-c", print]), None, None).unwrap();
        assert_eq!(said, "red link\n\nred");
    }

    #[test]
    fn a_command_is_split_only_if_it_needs_no_shell() {
        assert_eq!(
            words("uv run pytest -q"),
            Some(("", vec!["uv", "run", "pytest", "-q"]))
        );
        assert_eq!(
            words("(cd a/b && npm test)"),
            Some(("a/b", vec!["npm", "test"]))
        );
        for no in ["make && pytest", "pytest $X", "pytest 'a b'", "(cd a; b)"] {
            assert_eq!(words(no), None);
        }
    }
}
