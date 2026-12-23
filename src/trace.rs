//! Runs a failing test with its language's own recorder, and names the functions that ran.
//! The ones whose text is most like the test and its error come first.
use crate::{
    Result, links::Source, report::count, snapshot::Snapshot, symbols::symbols, tools::on_path,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    ffi::OsStr,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

/// How much of the end of a test's output is read, and how much of it is shown.
const TAIL: usize = 64 << 10;
const SHOWN: usize = 12;
/// How long a program that was asked to stop may take to save its record.
const GRACE: Duration = Duration::from_secs(5);

pub struct Options {
    /// Functions to print.
    pub limit: usize,
    /// How long the test may run. Building it does not count.
    pub timeout: Duration,
}

#[derive(Clone, Debug, PartialEq)]
enum End {
    Passed,
    Failed,
    /// A signal ended it, such as after a stack overflow.
    Crashed(String),
    Hung,
    NoTest,
    NotBuilt,
}

/// The start line and name of functions, by path from the repository's root.
type Hits = BTreeMap<String, BTreeSet<(usize, String)>>;

/// What one run of the command left behind.
struct Record {
    /// The ending of the files that can hold what ran.
    ending: &'static str,
    end: End,
    output: String,
    took: Duration,
    /// The functions that ran.
    ran: Hits,
    /// What ran only around the test, such as while it was set up. Empty if nothing tells.
    around: Hits,
    /// Why nothing could be read, if so.
    trouble: Option<String>,
}

/// A function of the repository.
struct Function<'a> {
    path: &'a str,
    name: String,
    lines: (usize, usize),
    text: &'a str,
}

/// Everything a program printed, and how it ended. `None` if it had to be stopped.
pub(crate) fn watch(
    command: &mut Command,
    limit: Option<Duration>,
) -> Result<(Option<ExitStatus>, String)> {
    let file = tempfile::NamedTempFile::new()?;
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
                stop(&mut child, "TERM");
            } else if late.is_some_and(|l| l > GRACE) {
                stop(&mut child, "KILL");
                child.wait()?;
                break None;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    if asked {
        // Programs that the test started can outlive it.
        stop(&mut child, "KILL");
    }
    let all = fs::read(file.path())?;
    let text = String::from_utf8_lossy(&all[all.len().saturating_sub(TAIL)..]);
    Ok((status, plain(&text)))
}

fn stop(child: &mut std::process::Child, signal: &str) {
    if cfg!(unix) {
        let group = format!("-{}", child.id());
        let mut kill = Command::new("kill");
        kill.args([&format!("-{signal}"), "--", &group]);
        let _ = kill.stdout(Stdio::null()).stderr(Stdio::null()).status();
    } else {
        let _ = child.kill();
    }
}

/// Text without the codes that color a terminal.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("\u{1b}[") {
        out += before;
        let end = after.find(|c: char| c.is_ascii_alphabetic());
        rest = end.map_or("", |end| &after[end + 1..]);
    }
    out + rest
}

fn signal(status: &ExitStatus) -> Option<String> {
    #[cfg(unix)]
    if let Some(n) = std::os::unix::process::ExitStatusExt::signal(status) {
        return Some(format!("signal {n}"));
    }
    let _ = status;
    None
}

/// Runs a helper program and returns what it printed. Its error says what to do.
fn ask(command: &mut Command) -> Result<String> {
    let out = command.stdin(Stdio::null()).output()?;
    if !out.status.success() {
        let error = String::from_utf8_lossy(&out.stderr);
        let error: Vec<_> = error.lines().rev().take(4).collect();
        let error: Vec<_> = error.into_iter().rev().collect();
        return Err(error.join("\n").into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The functions that ran, from a report in LCOV format.
fn lcov(report: &str, root: &Path) -> Hits {
    let mut all: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    let (mut path, mut starts, mut hit) = (None, HashMap::new(), HashSet::new());
    for line in report.lines() {
        if let Some(file) = line.strip_prefix("SF:") {
            let file = root.join(file);
            let file = fs::canonicalize(&file).unwrap_or(file);
            let file = file.strip_prefix(root).ok();
            path = file.map(|p| p.to_string_lossy().replace('\\', "/"));
        } else if let Some(rest) = line.strip_prefix("FN:") {
            // FN:first,name or FN:first,last,name. A name can hold commas.
            let (first, mut name) = rest.split_once(',').unwrap_or((rest, ""));
            if let Some((last, after)) = name.split_once(',')
                && last.bytes().all(|b| b.is_ascii_digit())
            {
                name = after;
            }
            if let Ok(first) = first.parse::<usize>() {
                starts.insert(name.to_owned(), first);
            }
        } else if let Some(rest) = line.strip_prefix("FNDA:") {
            if let Some((times, name)) = rest.split_once(',')
                && times != "0"
            {
                hit.insert(name.to_owned());
            }
        } else if line == "end_of_record" {
            let ran = hit.drain().filter_map(|n| Some((*starts.get(&n)?, n)));
            let ran: BTreeSet<_> = ran.collect();
            if let Some(path) = path.take().filter(|_| !ran.is_empty()) {
                all.entry(path).or_default().extend(ran);
            }
            starts.clear();
        }
    }
    all
}

/// The functions that ran within a test and those that ran only around it, from the lines
/// that did.
fn lines_ran(lines: &str, root: &Path) -> (Hits, Hits) {
    let mut all: BTreeMap<String, BTreeMap<usize, bool>> = BTreeMap::new();
    for line in lines.lines() {
        if let Ok((file, line, test)) = serde_json::from_str::<(String, usize, bool)>(line)
            && let Ok(path) = Path::new(&file).strip_prefix(root)
        {
            let path = path.to_string_lossy().replace('\\', "/");
            *all.entry(path).or_default().entry(line).or_default() |= test;
        }
    }
    let (mut within, mut around) = (Hits::new(), Hits::new());
    for (path, lines) in all {
        let text = fs::read_to_string(root.join(&path)).unwrap_or_default();
        let bodies = bodies(&text);
        let mut found: BTreeMap<usize, bool> = BTreeMap::new();
        for (line, test) in lines {
            let inside = bodies.iter().filter(|b| {
                // Loading a file already runs the line with `def`.
                (b.1..=b.2).contains(&line) && (line > b.0 || test)
            });
            if let Some((start, ..)) = inside.max_by_key(|b| b.0) {
                *found.entry(*start).or_default() |= test;
            }
        }
        for (start, test) in found {
            let hits = if test { &mut within } else { &mut around };
            let hits = hits.entry(path.clone()).or_default();
            hits.insert((start, String::new()));
        }
    }
    // A test that fails while it is set up never starts.
    if within.is_empty() {
        return (around, within);
    }
    (within, around)
}

/// The first line of each Python function, and the lines of its body.
fn bodies(text: &str) -> Vec<(usize, usize, usize)> {
    let mut parser = tree_sitter::Parser::new();
    let known = parser.set_language(&tree_sitter_python::LANGUAGE.into());
    let Some(tree) = known.ok().and_then(|()| parser.parse(text, None)) else {
        return Vec::new();
    };
    let mut all = Vec::new();
    let mut open = vec![tree.root_node()];
    while let Some(node) = open.pop() {
        if node.kind() == "function_definition"
            && let Some(body) = node.child_by_field_name("body")
        {
            let line = |p: tree_sitter::Point| p.row + 1;
            let (first, last) = (body.start_position(), body.end_position());
            all.push((line(node.start_position()), line(first), line(last)));
        }
        open.extend((0..node.child_count()).filter_map(|i| node.child(i)));
    }
    all
}

/// The command that records this one, or how to get what is missing.
fn record(argv: &[String], root: &Path, options: &Options) -> Result<Record> {
    let first = Path::new(&argv[0]).file_name().unwrap_or(OsStr::new(""));
    if first == "cargo" {
        return rust(argv, root, options);
    }
    let python = python(argv).ok_or(
        "trace knows cargo test, cargo nextest run, pytest, and other commands that start Python. Give it the command itself, without cd or make",
    )?;
    pythonic(argv, &python, root, options)
}

fn rust(argv: &[String], root: &Path, options: &Options) -> Result<Record> {
    let toolchain = argv.get(1).filter(|a| a.starts_with('+'));
    let cargo = |args: &[&str]| {
        let mut c = Command::new(&argv[0]);
        c.args(toolchain).args(args);
        c
    };
    let rest = &argv[1 + usize::from(toolchain.is_some())..];
    let words: Vec<_> = rest.iter().map(String::as_str).collect();
    if !matches!(words[..], ["test" | "t", ..] | ["nextest", "run", ..]) {
        return Err("trace runs cargo test or cargo nextest run".into());
    }
    if !on_path("cargo-llvm-cov") {
        return Err("Rust needs cargo-llvm-cov to record a test. Get it with: rustup component add llvm-tools && cargo install cargo-llvm-cov --locked".into());
    }
    let about = ask(&mut cargo(&[
        "metadata",
        "--no-deps",
        "--format-version",
        "1",
    ]))?;
    let about: serde_json::Value = serde_json::from_str(&about)?;
    let target = about["target_directory"]
        .as_str()
        .ok_or("cargo names no target folder")?;
    // Its own folder, because recording needs another build and must not undo the usual one.
    let target = Path::new(target).join("undercar");
    let set = |command: &mut Command| {
        command.env("CARGO_TARGET_DIR", &target);
        // Recording needs no debug information, which is most of the size and time of a build.
        command.env("CARGO_PROFILE_DEV_DEBUG", "0");
    };
    let mut show = cargo(&["llvm-cov", "show-env", "--sh", "--no-cfg-coverage"]);
    set(&mut show);
    // The shell reads its own quoting best.
    let shown = ask(&mut show)?;
    let names = shown
        .lines()
        .filter_map(|l| l.strip_prefix("export ")?.split_once('='));
    let names: Vec<_> = names.map(|(name, _)| name.to_owned()).collect();
    let script = format!(
        "{shown}\nfor n in {}; do eval \"printf '%s\\\\0' \\\"\\$$n\\\"\"; done",
        names.join(" ")
    );
    let values = ask(Command::new("sh").arg("-c").arg(script))?;
    let mut env: BTreeMap<String, String> = names
        .into_iter()
        .zip(values.split('\0').map(str::to_owned))
        .collect();
    // Counters that live in the file itself survive a crash or a kill. Without this, a test
    // that overflows its stack leaves no record.
    if let Some(flags) = env.get_mut("__CARGO_LLVM_COV_RUSTC_WRAPPER_RUSTFLAGS") {
        *flags += "\u{1f}-Cllvm-args=-runtime-counter-relocation";
        let file = target.join("trace-%p-%m%c.profraw");
        env.insert(
            "LLVM_PROFILE_FILE".into(),
            file.to_string_lossy().into_owned(),
        );
    }
    let with = |mut command: Command| {
        set(&mut command);
        command.envs(&env);
        command
    };
    let clear = || {
        let old = fs::read_dir(&target).into_iter().flatten().flatten();
        for file in old.filter(|f| f.path().extension() == Some(OsStr::new("profraw"))) {
            let _ = fs::remove_file(file.path());
        }
    };
    let at = words.iter().position(|w| *w == "--").unwrap_or(words.len());
    let mut build = words[..at].to_vec();
    build.push("--no-run");
    let first = !target.exists();
    eprintln!(
        "building the tests with a recorder{}",
        if first {
            ". The first time takes as long as a full build"
        } else {
            ""
        }
    );
    let (built, output) = watch(&mut with(cargo(&build)), None)?;
    let mut record = Record {
        ending: ".rs",
        end: End::NotBuilt,
        output,
        took: Duration::ZERO,
        ran: Hits::new(),
        around: Hits::new(),
        trouble: None,
    };
    if !built.is_some_and(|s| s.success()) {
        return Ok(record);
    }
    clear();
    let start = Instant::now();
    let (status, output) = watch(&mut with(cargo(&words)), Some(options.timeout))?;
    record.took = start.elapsed();
    let crash = output
        .split_once("(signal: ")
        .and_then(|(_, r)| r.split_once([')', ':']));
    let ran_none = || {
        let mut counts = output.lines().filter_map(|l| {
            l.trim()
                .strip_prefix("running ")?
                .split_once(" test")
                .map(|(n, _)| n != "0")
        });
        !counts.any(|some| some) && !output.contains("Starting ")
            || output.contains("no tests to run")
    };
    record.end = match status {
        None => End::Hung,
        Some(_) if crash.is_some() => End::Crashed(format!("signal {}", crash.unwrap().0)),
        Some(_) if ran_none() => End::NoTest,
        Some(s) if s.success() => End::Passed,
        Some(_) => End::Failed,
    };
    record.output = output;
    if matches!(record.end, End::NoTest | End::Passed) {
        clear();
        return Ok(record);
    }
    let report = with(cargo(&[
        "llvm-cov",
        "report",
        "--lcov",
        "--no-default-ignore-filename-regex",
    ]))
    .stdin(Stdio::null())
    .output()?;
    clear();
    match report.status.success() {
        true => record.ran = lcov(&String::from_utf8_lossy(&report.stdout), root),
        false => {
            let error = String::from_utf8_lossy(&report.stderr);
            record.trouble = error.lines().last().map(str::to_owned);
        }
    }
    Ok(record)
}

/// The start of a command that runs the same Python as this one.
fn python(argv: &[String]) -> Option<Vec<String>> {
    let word = |i: usize| argv.get(i).map(String::as_str);
    if matches!(word(0)?, "uv" | "poetry" | "pdm" | "pipenv" | "hatch") && word(1) == Some("run") {
        return Some(vec![argv[0].clone(), "run".into(), "python".into()]);
    }
    let name = Path::new(word(0)?).file_name()?.to_str()?;
    if name.starts_with("python") {
        return Some(vec![argv[0].clone()]);
    }
    let path = match argv[0].contains('/') {
        true => PathBuf::from(&argv[0]),
        false => {
            let path = std::env::var_os("PATH")?;
            std::env::split_paths(&path)
                .map(|p| p.join(&argv[0]))
                .find(|p| p.is_file())?
        }
    };
    let start = fs::read(path).ok()?;
    let line = String::from_utf8_lossy(start.split(|b| *b == b'\n').next()?).into_owned();
    let mut words = line.strip_prefix("#!")?.split_whitespace();
    let program = words.next()?;
    let program = if program.ends_with("/env") {
        words.next()?
    } else {
        program
    };
    let name = Path::new(program).file_name()?.to_str()?;
    name.starts_with("python").then(|| vec![program.to_owned()])
}

fn pythonic(argv: &[String], python: &[String], root: &Path, options: &Options) -> Result<Record> {
    let run = |args: &[&OsStr]| {
        let mut c = Command::new(&python[0]);
        c.args(&python[1..]).args(args);
        c
    };
    // Version 7.13 is the first that can start with every Python process.
    let probe = "import coverage, sys; sys.exit(coverage.version_info < (7, 13))";
    if ask(&mut run(&["-c".as_ref(), probe.as_ref()])).is_err() {
        let how = if python[0] == "uv" {
            "uv pip"
        } else {
            "python -m pip"
        };
        return Err(format!("Python needs coverage 7.13 or newer beside the test, in the same environment. Get it with: {how} install 'coverage>=7.13'").into());
    }
    let folder = tempfile::tempdir()?;
    let settings = folder.path().join("coveragerc");
    let base = root.display();
    fs::write(
        &settings,
        format!(
            "[run]\ndata_file = {}\nparallel = true\nsigterm = true\ndynamic_context = test_function\ninclude = {base}/*\nomit = */site-packages/*\n",
            folder.path().join("data").display()
        ),
    )?;
    let mut command = Command::new(&argv[0]);
    command
        .args(&argv[1..])
        .env("COVERAGE_PROCESS_START", &settings)
        // Prints where a crash happened, which is all that is left of one.
        .env("PYTHONFAULTHANDLER", "1");
    let start = Instant::now();
    let (status, output) = watch(&mut command, Some(options.timeout))?;
    let took = start.elapsed();
    let end = match &status {
        None => End::Hung,
        Some(s) if s.success() => End::Passed,
        Some(s) => match (signal(s), s.code()) {
            (Some(signal), _) => End::Crashed(signal),
            // Both pytest and unittest use 5.
            (_, Some(5)) => End::NoTest,
            _ => End::Failed,
        },
    };
    let mut record = Record {
        ending: ".py",
        end,
        output,
        took,
        ran: Hits::new(),
        around: Hits::new(),
        trouble: None,
    };
    if matches!(record.end, End::NoTest | End::Passed) {
        return Ok(record);
    }
    // Coverage saves in between, so a record can be there and lack the test itself.
    if matches!(record.end, End::Crashed(_)) || took > options.timeout + GRACE {
        record.trouble = Some("Python saves no full record when a signal ends it".into());
        return Ok(record);
    }
    // Coverage's own reports read every file again, which doubled the time in Django.
    let script = "
import glob, json, sys, coverage
for name in glob.glob(sys.argv[1]):
    data = coverage.CoverageData(name)
    try: data.read()
    except coverage.CoverageException: continue
    for file in data.measured_files():
        for line, tests in data.contexts_by_lineno(file).items():
            print(json.dumps([file, line, any(tests)]))
";
    let data = folder.path().join("data.*");
    match ask(&mut run(&["-c".as_ref(), script.as_ref(), data.as_ref()])) {
        Ok(lines) => (record.ran, record.around) = lines_ran(&lines, root),
        Err(e) => record.trouble = Some(e.to_string()),
    }
    Ok(record)
}

/// Words and the parts of joined words, in lower case.
fn words(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    for word in text.split(|c: char| !c.is_alphanumeric() && c != '_') {
        let mut parts = Vec::new();
        for piece in word.split('_') {
            let chars: Vec<_> = piece.char_indices().collect();
            let mut from = 0;
            for i in 1..chars.len() {
                let (before, here) = (chars[i - 1].1, chars[i].1);
                let next = chars.get(i + 1).is_some_and(|c| c.1.is_lowercase());
                if here.is_uppercase() && (!before.is_uppercase() || next) {
                    parts.push(&piece[from..chars[i].0]);
                    from = chars[i].0;
                }
            }
            parts.push(&piece[from..]);
        }
        if parts.len() > 1 {
            parts.push(word);
        }
        let long = parts
            .into_iter()
            .filter(|p| p.len() > 2 && !p.starts_with(|c: char| c.is_ascii_digit()));
        all.extend(long.map(str::to_lowercase));
    }
    all
}

/// Whether a file holds tests, from its name alone.
pub(crate) fn is_test(path: &str) -> bool {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.split('.').next().unwrap_or(name);
    folder.split('/').any(|f| {
        // A folder named only `test` can be part of a product, such as django/test. Names such
        // as test-support and test_utils hold helpers of tests.
        let mut parts = f.split(['-', '_', '.']);
        matches!(f, "tests" | "__tests__")
            || f.contains(['-', '_']) && parts.any(|p| matches!(p, "test" | "tests" | "testing"))
    }) || path.starts_with("test/")
        || stem.starts_with("test_")
        || stem.ends_with("_test")
        || matches!(stem, "tests" | "conftest")
        || name.contains(".test.")
        || name.contains(".spec.")
}

/// Every function of the repository in files with this ending.
fn functions<'a>(files: &'a Snapshot, ending: &str) -> Vec<Function<'a>> {
    let files: Vec<_> = files.texts().filter(|(p, _)| p.ends_with(ending)).collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    // Small pieces, because one folder can hold most of the code.
    let next = AtomicUsize::new(0);
    let mut all: Vec<Vec<_>> = files.iter().map(|_| Vec::new()).collect();
    let parts = std::thread::scope(|scope| {
        let work = || {
            let mut done = Vec::new();
            while let Some((path, text)) = {
                let i = next.fetch_add(1, Ordering::Relaxed);
                done.push((i, Vec::new()));
                files.get(i)
            } {
                done.last_mut().unwrap().1 = in_file(path, text);
            }
            done
        };
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        let done = threads
            .into_iter()
            .flat_map(|t| t.join().unwrap_or_default());
        done.collect::<Vec<_>>()
    });
    for (i, found) in parts {
        if let Some(place) = all.get_mut(i) {
            *place = found;
        }
    }
    all.into_iter().flatten().collect()
}

fn in_file<'a>(path: &'a str, text: &'a str) -> Vec<Function<'a>> {
    let Some(Ok(found)) = symbols(path, text) else {
        return Vec::new();
    };
    let mut starts = vec![0];
    starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    let function = |s: &crate::symbols::Symbol| matches!(s.kind.as_str(), "function" | "method");
    let found = found.into_iter().filter(function).map(|s| {
        let end = starts.get(s.lines.1).copied().unwrap_or(text.len());
        Function {
            path,
            name: s.name,
            lines: s.lines,
            text: &text[starts[s.lines.0 - 1]..end],
        }
    });
    found.collect()
}

/// How well each function matches the words, by BM25 over all of them.
fn scores(all: &[Function], query: &BTreeSet<String>) -> Vec<f64> {
    let mut lengths = Vec::new();
    let mut counts: Vec<HashMap<&str, f64>> = Vec::new();
    let mut spread: HashMap<&str, f64> = HashMap::new();
    for f in all {
        let text = [f.path, &f.name, f.text].join(" ");
        let words = words(&text);
        lengths.push(words.len() as f64);
        let mut count: HashMap<&str, f64> = HashMap::new();
        for word in &words {
            if let Some(word) = query.get(word) {
                *count.entry(word).or_default() += 1.0;
            }
        }
        for word in count.keys() {
            *spread.entry(word).or_default() += 1.0;
        }
        counts.push(count);
    }
    let total = all.len() as f64;
    let mean = lengths.iter().sum::<f64>() / total;
    let score = |(count, length): (&HashMap<&str, f64>, &f64)| {
        let one = |(word, n): (&&str, &f64)| {
            let rare = (1.0 + (total - spread[word] + 0.5) / (spread[word] + 0.5)).ln();
            rare * n * 2.2 / (n + 1.2 * (0.25 + 0.75 * length / mean))
        };
        count.iter().map(one).sum()
    };
    counts.iter().zip(&lengths).map(score).collect()
}

/// Lines that every run prints, whatever went wrong.
const USUAL: [&str; 11] = [
    "running ",
    "Running ",
    "test result:",
    "note: run with `RUST_BACKTRACE",
    "error: test failed, to rerun",
    "LLVM Profile",
    "Finished ",
    "stack backtrace:",
    "failures:",
    "Caused by:",
    "process didn't exit successfully",
];

/// The lines of an output that tell what went wrong, without the frames of its trace.
fn error_lines(output: &str) -> Vec<&str> {
    let mut all = Vec::new();
    let mut source = false;
    for line in output.lines() {
        let text = line.trim_start();
        let numbered = text
            .split_once(": ")
            .is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        let frame = text.starts_with("File \"") || text.starts_with("at ") || numbered;
        let usual = USUAL.iter().any(|u| text.starts_with(u));
        if !frame && !source && !usual && !text.is_empty() {
            all.push(line);
        }
        source = text.starts_with("File \"");
    }
    all
}

pub fn run(argv: &[String], options: &Options) -> Result<String> {
    let here = std::env::current_dir()?;
    let root = fs::canonicalize(crate::snapshot::root(&here)?)?;
    // First, because a repository that cannot be read makes the run pointless.
    let files = Snapshot::worktree()?;
    let record = record(argv, &root, options)?;
    let all = functions(&files, record.ending);
    Ok(answer(&record, &all, &argv.join(" "), options))
}

fn answer(record: &Record, all: &[Function], command: &str, options: &Options) -> String {
    let secs = record.took.as_secs_f64();
    let head = match &record.end {
        End::Passed => format!(
            "The test passed in {secs:.1} s, so there is no failure to trace. Give a command that fails."
        ),
        End::NoTest => "No test ran. Check the name in the command.".into(),
        End::NotBuilt => "The tests do not build, so none ran.".into(),
        End::Failed => format!("The test failed after {secs:.1} s."),
        End::Crashed(how) => format!("The test crashed ({how}) after {secs:.1} s."),
        End::Hung => format!(
            "The test did not end within {} s and was stopped.",
            options.timeout.as_secs()
        ),
    };
    let mut out = head + "\n";
    if record.end == End::Passed {
        return out;
    }
    let errors = error_lines(&record.output);
    let mut shown = errors[errors.len().saturating_sub(SHOWN)..].to_vec();
    // After a crash, Python prints the innermost call first.
    let crash = record.output.lines();
    let crash = crash.skip_while(|l| !l.starts_with("Fatal Python error"));
    let crash: Vec<_> = crash.filter(|l| !l.is_empty()).take(SHOWN).collect();
    if !crash.is_empty() {
        shown = crash;
    }
    if !shown.is_empty() && record.end != End::NoTest {
        out += "\nend of its output:\n";
        for line in shown {
            let _ = writeln!(out, "| {}", &line[..line.floor_char_boundary(200)]);
        }
    }
    if matches!(record.end, End::NoTest | End::NotBuilt) {
        return out;
    }

    let mut by_path: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, f) in all.iter().enumerate() {
        by_path.entry(f.path).or_default().push(i);
    }
    let ran = known(&record.ran, all, &by_path);
    let around = known(&record.around, all, &by_path);

    // The test itself is what the command or the output names among the tests that ran.
    let said: HashSet<_> = [command, &record.output]
        .into_iter()
        .flat_map(names)
        .collect();
    let tests: Vec<_> = all
        .iter()
        .enumerate()
        .filter(|(i, f)| {
            let test = is_test(f.path) || f.name.starts_with("test");
            test && said.contains(f.name.as_str())
                && (ran.is_empty() || ran.contains(i) || around.contains(i))
        })
        .map(|(i, _)| i)
        .collect();
    let mut wrong = errors[errors.len().saturating_sub(40)..].join("\n");
    for line in record
        .output
        .lines()
        .filter(|l| l.trim_start().starts_with("File \""))
    {
        if let Some((_, name)) = line.rsplit_once(" in ") {
            let _ = write!(wrong, "\n{name}");
        }
    }
    let of = |part: fn(&Function) -> String| -> String {
        let parts: Vec<_> = tests.iter().map(|i| part(&all[*i])).collect();
        parts.join("\n")
    };
    let named = of(|f| f.name.clone()) + "\n" + command;
    let candidate = |i: &usize| !is_test(all[*i].path) && !tests.contains(i);
    let mut found: Vec<usize> = match ran.is_empty() {
        true => (0..all.len()).filter(candidate).collect(),
        false => (ran.union(&around).copied()).filter(candidate).collect(),
    };
    // The error, the test and its name count the same, however many words each has. Otherwise a
    // long test hides the few words that say what it is about.
    let mut scores = vec![0.0; all.len()];
    for text in [wrong, of(|f| f.text.to_owned()), named] {
        let one = self::scores(all, &words(&text).into_iter().collect());
        let best = found.iter().map(|i| one[*i]).fold(0.0, f64::max);
        for i in found.iter().filter(|_| best > 0.0) {
            scores[*i] += one[*i] / best;
        }
    }
    if ran.is_empty() {
        found.retain(|i| scores[*i] > 0.0);
    }
    found.sort_by(|a, b| {
        let later = |i| !ran.is_empty() && !ran.contains(i);
        (later(a).cmp(&later(b)))
            .then(scores[*b].total_cmp(&scores[*a]))
            .then(a.cmp(b))
    });
    out += "\n";
    let total = found.len();
    if ran.is_empty() {
        let why = record
            .trouble
            .as_deref()
            .map_or(String::new(), |t| format!(" ({t})"));
        let hint = match record.ending {
            ".py" if record.trouble.is_none() => "The test may import a copy installed elsewhere. ",
            _ => "",
        };
        let _ = writeln!(
            out,
            "Nothing of this repository was recorded{why}. {hint}These functions only share words with the test and its error. They may not have run:"
        );
    } else {
        let inside = found.iter().filter(|i| ran.contains(i)).count();
        let before = match total - inside {
            0 => String::new(),
            n => format!(", and {n} more only around it, listed last"),
        };
        let _ = writeln!(
            out,
            "The test ran {} of this repository{before}. First those that share the most words with the test and its error:",
            count(inside, "function"),
        );
    }
    for i in found.iter().take(options.limit) {
        let f = &all[*i];
        let line = f.text.lines().next().unwrap_or_default().trim();
        let _ = writeln!(
            out,
            "  {}:{}-{}  {}",
            f.path,
            f.lines.0,
            f.lines.1,
            &line[..line.floor_char_boundary(120)]
        );
    }
    if total > options.limit {
        let _ = writeln!(out, "{} more, --limit N shows them", total - options.limit);
    }
    out
}

/// The functions at the places that a recorder names.
fn known(hits: &Hits, all: &[Function], by_path: &HashMap<&str, Vec<usize>>) -> HashSet<usize> {
    let mut found = HashSet::new();
    for (path, hits) in hits {
        for (line, name) in hits {
            let inside = by_path.get(path.as_str()).into_iter().flatten();
            let inside = inside.filter(|i| (all[**i].lines.0..=all[**i].lines.1).contains(line));
            // A recorder writes names in its own way, so the line decides, and then the name.
            let last = name.rsplit(['.', ':']).next().unwrap_or(name);
            let best = inside.min_by_key(|i| {
                let f = &all[**i];
                (f.name != last, f.lines.1 - f.lines.0)
            });
            found.extend(best);
        }
    }
    found
}

/// The names in a text, without splitting them.
fn names(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
}
