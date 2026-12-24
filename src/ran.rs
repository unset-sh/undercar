//! Whether a command that should run tests ran any. Many test programs end well when a filter fits
//! no test or when all tests are skipped, and an agent then takes its change for tested. An agent
//! stops reading warnings that are often wrong, so in doubt nothing is said.

use crate::shell::commands;
use anstream::adapter::strip_str;
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// Programs that only run tests. The summary at their end counts all of them.
const RUNNERS: [&str; 14] = [
    "vitest",
    "jest",
    "mocha",
    "ava",
    "tape",
    "jasmine",
    "pytest",
    "py.test",
    "rspec",
    "phpunit",
    "pest",
    "ctest",
    "cargo-nextest",
    "playwright",
];
/// Programs that run tests with one of these words after them, and whether one summary at the end
/// counts all tests.
const WITH_WORD: [(&str, &[&str], bool); 13] = [
    ("mvn", &["test", "verify", "integration-test"], false),
    ("mvnw", &["test", "verify", "integration-test"], false),
    ("rails", &["test"], true),
    ("manage.py", &["test"], true),
    ("cargo", &["nextest"], true),
    ("cargo", &["test", "t"], false),
    ("go", &["test"], false),
    ("bun", &["test"], true),
    ("deno", &["test"], true),
    ("node", &["--test"], true),
    ("dotnet", &["test"], false),
    ("swift", &["test"], false),
    ("mix", &["test"], false),
];
/// Programs that start a script of a project, and print the command in it first.
const STARTERS: [&str; 5] = ["npm", "pnpm", "yarn", "bun", "deno"];
/// Other commands that may stand beside the tests. Any other one could run tests too, and say so in
/// words that are not known here.
const BESIDE: [&str; 36] = [
    "cd", "pushd", "popd", "export", "unset", "set", "echo", "printf", "cat", "tee", "true", ":",
    "exit", "sleep", "pwd", "date", "which", "ls", "mkdir", "rm", "cp", "mv", "touch", "chmod",
    "tsc", "eslint", "prettier", "jq", "wc", "diff", "[", "[[", "ruff", "mypy", "gofmt", "rustfmt",
];
/// Words with which Cargo and Go only prepare or check something.
const PREPARE: [&str; 8] = [
    "build", "check", "clippy", "fmt", "vet", "install", "add", "clean",
];
/// Words before the program that is meant, and options of these that have a value.
const BEFORE: [&str; 22] = [
    "npx",
    "bunx",
    "pnpx",
    "exec",
    "dlx",
    "uv",
    "poetry",
    "pipenv",
    "pdm",
    "bundle",
    "run",
    "env",
    "cross-env",
    "time",
    "timeout",
    "nice",
    "nohup",
    "xvfb-run",
    "command",
    "dotenv",
    "x",
    "sudo",
];
/// Programs that pass on only a part of what they read.
const PARTS: [&str; 11] = [
    "tail", "head", "grep", "egrep", "rg", "sed", "awk", "cut", "sort", "uniq", "less",
];
/// Options with which a program lists its tests, or does something else than running them.
const OTHER: [&str; 36] = [
    // The program itself found nothing that a change can affect.
    "affected",
    "related",
    "--affected",
    "--changed",
    "--changedSince",
    "--onlyChanged",
    "--lastCommit",
    "--findRelatedTests",
    "--list",
    "--listTests",
    "--list-tests",
    "--list-suites",
    "--collect-only",
    "--collectonly",
    "--setup-only",
    "--testmon",
    "-count=0",
    "--co",
    "--setup-plan",
    "--fixtures",
    "--fixtures-per-test",
    "--markers",
    "--cache-show",
    "--no-run",
    "--dry-run",
    "--showConfig",
    "--clearCache",
    "--init",
    "--help",
    "-h",
    "--version",
    "--trace-config",
    "-DskipTests",
    "-Dmaven.test.skip",
    "-Dmaven.test.skip=true",
    "-DskipTests=true",
];
/// A longer line is no summary.
const LINE: usize = 500;
/// Characters of the line that is shown as the reason.
const QUOTE: usize = 100;

impl Tests {
    fn all(&self) -> usize {
        self.alone + self.several + self.scripts
    }
}

/// How much of the output of a command there is to read.
#[derive(Clone, Copy, PartialEq)]
enum Seen {
    Whole,
    /// Only one end of it, so every line from the first or to the last one is there.
    End,
    /// Single lines.
    Lines,
}

#[derive(Default)]
struct Tests {
    /// The program counts all tests at its end, so a part of the output is enough.
    alone: usize,
    several: usize,
    /// Scripts of a project.
    scripts: usize,
}

/// One command in a line of shell.
struct Part {
    words: Vec<String>,
    /// It can run several times.
    inside: bool,
}

/// The commands in a line of shell, each as its words, without where its output goes. None if
/// something can't be read.
fn parts(command: &str) -> Vec<Part> {
    // Their `&` ends no command, as in `2>&1`.
    static JOINED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d*>&[\d-]+|&>").unwrap());
    static GOES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d*[<>]+(.?)").unwrap());
    let command = JOINED.replace_all(command, |c: &Captures| match &c[0] {
        "&>" => ">",
        _ => " ",
    });
    let mut all = Vec::new();
    let mut loops = 0_usize;
    static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"'[^']*'").unwrap());
    for text in commands(&command) {
        // A command in backticks is not told apart.
        if QUOTED.replace_all(&text, "").contains('`') {
            return Vec::new();
        }
        let Some(split) = shlex::split(&text) else {
            return Vec::new();
        };
        let mut words = Vec::new();
        let mut target = false;
        for word in split {
            if std::mem::take(&mut target) {
                continue;
            }
            match GOES.captures(&word) {
                // The name of the file can be the next word.
                Some(goes) => target = goes[1].is_empty(),
                None => words.push(word),
            }
        }
        let mut before = 0;
        for word in &words {
            match word.as_str() {
                "while" | "until" => loops += 1,
                "do" | "if" | "then" | "else" | "elif" | "fi" | "{" | "}" | "!" => {}
                "for" | "select" => {
                    loops += 1;
                    before = words.len();
                    break;
                }
                "done" => {
                    loops = loops.saturating_sub(1);
                    before = words.len();
                    break;
                }
                _ => break,
            }
            before += 1;
        }
        words.drain(..before);
        if !words.is_empty() {
            let inside = loops > 0;
            all.push(Part { words, inside });
        }
    }
    all
}

/// The name of a program without its folder and version.
fn base(word: &str) -> &str {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    name.split('@').next().unwrap_or(name)
}

/// The words of a part from the program that is meant, without variables and programs that only
/// start another one, such as in `A=1 timeout 60 npx vitest`.
fn meant(words: &[String]) -> &[String] {
    let mut rest = words;
    let mut started = false;
    while let Some(word) = rest.first() {
        let start = BEFORE.contains(&base(word));
        let value = word.starts_with('-') || word.starts_with(|c: char| c.is_ascii_digit());
        let next = rest.get(1).is_some_and(|w| BEFORE.contains(&w.as_str()));
        let manager = ["pnpm", "yarn", "npm", "bun"].contains(&word.as_str()) && next;
        // `npm run` starts a script, and only `npm exec` a program.
        let manager = manager && rest[1] != "run";
        if !(word.contains('=') || start || manager || started && value) {
            break;
        }
        started |= start || manager;
        rest = &rest[1..];
    }
    rest
}

/// Whether a script or task is for tests by its name, as `test:unit` or `test-e2e`.
fn about(name: &str) -> bool {
    let names = ["test", "tests", "spec", "specs", "e2e"];
    let mut words = base(name).split(|c: char| !c.is_ascii_alphanumeric());
    words.any(|w| names.contains(&w))
}

/// Adds what one part of a command runs.
fn add(tests: &mut Tests, words: &[String], one_crate: bool) {
    let words = meant(words);
    let Some((first, rest)) = words.split_first() else {
        return;
    };
    let first = base(first);
    let has = |name: &str| rest.iter().any(|w| w == name);
    // Neither an option nor a package, as in `--filter @acme/test-utils`.
    let words = rest
        .windows(2)
        .filter(|w| !["-F", "--filter", "-C", "--dir"].contains(&w[0].as_str()));
    let words = rest.first().into_iter().chain(words.map(|w| &w[1]));
    let mut words = words.filter(|w| !w.starts_with('-') && !w.contains('@'));
    // Options can stand between a program and its word.
    let python = first.starts_with("python");
    let module = rest.iter().position(|w| w == "-m").map(|i| i + 1);
    let module = module.and_then(|i| rest.get(i)).map(String::as_str);
    if RUNNERS.contains(&first) || python && matches!(module, Some("pytest" | "unittest")) {
        tests.alone += 1;
        return;
    }
    let manage = rest.first().is_some_and(|w| base(w) == "manage.py");
    let first = if python && manage { "manage.py" } else { first };
    // What follows a script is for the script.
    let script = |w: &String| {
        [".js", ".mjs", ".cjs", ".ts"]
            .iter()
            .any(|e| w.ends_with(e))
    };
    if first == "node" && rest.iter().take_while(|w| *w != "--test").any(script) {
        return;
    }
    let known = WITH_WORD.iter();
    // For most, another word before it makes it a name, as in `bun run test`.
    let loose = ["cargo", "node", "mvn", "mvnw", "manage.py"].contains(&first);
    let next = rest.iter().find(|w| !w.starts_with('-'));
    let fits = |word: &&str| match loose {
        true => has(word),
        false => next.is_some_and(|w| w == word),
    };
    let known = known.filter(|(name, words, _)| *name == first && words.iter().any(fits));
    if let Some((_, _, alone)) = known.into_iter().next() {
        // Cargo writes one summary for each program that it builds.
        let one = |w: &&String| {
            let name = w.split('=').next().unwrap_or(w);
            ["--test", "--lib", "--bin", "--doc", "--example"].contains(&name)
        };
        let glob = rest.iter().any(|w| w.contains('*'));
        let more = ["--workspace", "--all", "-p", "--package", "--manifest-path"];
        let more = rest
            .iter()
            .any(|w| more.contains(&w.split('=').next().unwrap_or(w)));
        let single =
            first == "cargo" && one_crate && !glob && !more && rest.iter().filter(one).count() == 1;
        let paths = rest.windows(2).filter(|w| {
            let valued = [
                "-run",
                "-skip",
                "-count",
                "-timeout",
                "-tags",
                "-bench",
                "-cpu",
                "-parallel",
            ];
            !w[1].starts_with('-') && !valued.contains(&w[0].as_str())
        });
        let several = rest.iter().any(|w| w.contains("..."));
        let one_package = first == "go" && !several && paths.count() <= 1;
        match *alone || single || one_package {
            true => tests.alone += 1,
            false => tests.several += 1,
        }
        return;
    }
    if STARTERS.contains(&first) && words.any(|w| about(w)) {
        tests.scripts += 1;
    }
}

/// How much `tail`, `head`, `grep` and the like leave of the output that has `lines` lines.
fn seen(all: &[Part], lines: usize) -> Seen {
    let parts = all.iter().filter_map(|part| {
        let words = meant(&part.words);
        Some(words).filter(|w| w.first().is_some_and(|w| PARTS.contains(&base(w))))
    });
    let parts: Vec<_> = parts.collect();
    let [words] = parts[..] else {
        return match parts.is_empty() {
            true => Seen::Whole,
            false => Seen::Lines,
        };
    };
    if !["tail", "head"].contains(&base(&words[0])) {
        // All summaries of Cargo, which is all that counts.
        let sums = |w: &String| w.trim_matches(['^', ':']) == "test result";
        let first = words.iter().any(|w| {
            w.starts_with('-') && !w.starts_with("--") && w.contains('m')
                || w.starts_with("--max-count")
        });
        return match base(&words[0]) == "grep" && !first && words.iter().any(sums) {
            true => Seen::Whole,
            false => Seen::Lines,
        };
    }
    // Fewer lines than it lets through means that it left out none.
    let mut most = Some(10);
    let mut before = "";
    for word in &words[1..] {
        // Counted from the other end, as in `tail -n +5` and `head -n -5`.
        let value = word.strip_prefix("--lines=").or(word.strip_prefix("-n"));
        let value = value.filter(|v| !v.is_empty());
        let value = value.or((before == "-n").then_some(word));
        if value.is_some_and(|v| v.starts_with(['+', '-'])) || word.starts_with('+') {
            return Seen::Lines;
        }
        let digits = word.trim_start_matches("--lines=").trim_start_matches("-n");
        let digits = digits.strip_prefix('-').unwrap_or(digits);
        if word.starts_with('-') || before == "-n" {
            most = match digits.parse::<usize>() {
                Ok(n) => Some(n),
                Err(_) if word == "-n" => most,
                Err(_) => None,
            };
        }
        before = word;
    }
    match most {
        Some(most) if lines < most => Seen::Whole,
        _ if base(&words[0]) == "tail" => Seen::End,
        _ => Seen::Lines,
    }
}

/// The numbers in a line, each with the word after it, such as `0 passed`.
fn counts(line: &str) -> Vec<(u64, String)> {
    static COUNT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:^|[\s(\[])(\d+)\)? ([A-Za-z]+)").unwrap());
    let all = COUNT.captures_iter(line);
    all.filter_map(|c| Some((c[1].parse().ok()?, c[2].to_ascii_lowercase())))
        .collect()
}

fn of(counts: &[(u64, String)], names: &[&str]) -> Option<u64> {
    let mut all = counts.iter().filter(|(_, w)| names.contains(&w.as_str()));
    let first = all.next()?.0;
    Some(all.fold(first, |sum: u64, (n, _)| sum.saturating_add(*n)))
}

/// The number after a label, such as `Skipped: 3`.
fn labelled(line: &str, label: &str) -> Option<u64> {
    let rest = &line[line.find(label)? + label.len()..];
    let digits = rest.trim_start().split(|c: char| !c.is_ascii_digit());
    digits.into_iter().next()?.parse().ok()
}

/// What one line says about tests.
#[derive(Debug, PartialEq)]
enum Says {
    /// Some ran, or something else is wrong that the program reports itself.
    Ran,
    /// None ran. This line alone is enough to know it.
    None,
    /// All that it counts were skipped.
    Skipped,
    /// None passed, but other lines count the rest.
    Zero,
    Nothing,
}

/// `all` counts everything that did not run too.
fn left(all: u64, skipped: u64) -> Says {
    match (all, skipped) {
        (0, _) => Says::None,
        (all, skipped) if skipped >= all => Says::Skipped,
        _ => Says::Ran,
    }
}

/// Sentences with which a program says that there was nothing to run, by their beginning.
const NONE: [&str; 26] = [
    "error: no test files found",
    "error: no tests found",
    "error: no test target named",
    "× couldn’t find any files to test",
    "× couldn’t find any matching tests",
    "the following filters did not match any test files",
    "no affected test files found, exiting with code",
    "no test files found, exiting with code",
    "no tests found, exiting with code",
    "no tests found related to files changed",
    "no tests were found!!!",
    "no tests executed!",
    "no tests ran",
    "no tests were executed",
    "no tests were run",
    "no tests to run",
    "[info] no tests to run",
    "error: no tests to run",
    "no examples found",
    "all examples were filtered out",
    "all tests have been excluded",
    "there are no tests to run",
    "no test matches the given testcase filter",
    "no test is available in",
    "testing: warning: no tests to run",
    "incomplete: no specs found",
];
/// The same from pnpm, which then started nothing at all.
const NO_PROJECT: &str = "no projects matched the filters";

/// Other ways to say that some ran.
static RAN: LazyLock<Regex> = LazyLock::new(|| {
    let all = [
        r"^\s*ok [1-9]",
        r"^\s*OK \([1-9]",
        r"\b(passed|succeeded|successful|total tests):?\s+[1-9]",
        r"\b[1-9]\d* ([a-z]+ )?(tests?|specs?|examples?|cases?|scenarios?|assertions?|checks?) (passed|ok|succeeded|completed|successful)\b",
        r"\b[1-9]\d* (tests?|specs?|examples?|runs?)\b.*\b0 failures",
        r"\b[1-9]\d*% tests passed",
        r"\ball tests (passed|successful)",
    ];
    Regex::new(&format!("(?i){}", all.join("|"))).unwrap()
});
/// Cargo writes one before each program that it runs, with its own summary or without one.
static STARTED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(Running .*\(.*\)|Doc-tests \S+)$").unwrap());

fn says(line: &str) -> Says {
    let low = line.trim_start_matches('=').trim().to_ascii_lowercase();
    let all = counts(line);
    let first = line.split_whitespace().next().unwrap_or_default();
    // Go
    if let Some(rest) = line.strip_prefix("ok  \t") {
        return match rest.contains("[no tests to run]") {
            true => Says::None,
            false => Says::Ran,
        };
    }
    if line.starts_with("?   \t") && line.contains("[no test files]") {
        return Says::None;
    }
    if first == "FAIL" || first == "FAILED" || line.trim_start().starts_with("--- ") {
        return Says::Ran;
    }
    // RSpec then runs all of them.
    if low.starts_with("all examples were filtered out; ignoring") {
        return Says::Nothing;
    }
    // Bun, for a path and for a name
    let bun = low.starts_with("test filter \"") && low.contains("\" had no matches")
        || low.starts_with("error: regex \"") && low.contains("\" matched 0 tests");
    // Further in, it is the error of a test.
    let error = low.starts_with("error:") && line.starts_with(char::is_whitespace);
    if !error && (bun || NONE.iter().any(|s| low.starts_with(s))) {
        return Says::None;
    }
    // Rust, by its own harness
    if low.starts_with("test result:") {
        let ran = of(&all, &["passed", "failed", "measured"]);
        return match (ran, of(&all, &["ignored"])) {
            (Some(0), Some(0)) => Says::None,
            (Some(0), Some(_)) => Says::Skipped,
            _ => Says::Ran,
        };
    }
    // PHPUnit and Maven, which count skipped tests among the others
    if let Some(n) = labelled(line, "Tests: ").filter(|_| line.contains("Assertions:")) {
        let out = ["Skipped:", "Incomplete:"].iter();
        return left(n, out.filter_map(|l| labelled(line, l)).sum());
    }
    if let Some(n) = labelled(line, "Tests run:") {
        return left(n, labelled(line, "Skipped:").unwrap_or(0));
    }
    // .NET
    if line.contains("Passed:") && line.contains("Total:") {
        let n = labelled(line, "Total:").unwrap_or(1);
        return left(n, labelled(line, "Skipped:").unwrap_or(0));
    }
    // Vitest, Jest and Pest
    if first == "Tests" || first == "Tests:" {
        let out = of(&all, &["skipped", "todo"]).unwrap_or(0);
        let ran = all.iter().any(|(n, w)| {
            let quiet = ["skipped", "todo", "total", "assertions"].contains(&w.as_str());
            *n > 0 && !quiet
        });
        return match (ran, out) {
            (true, _) => Says::Ran,
            (false, 0) if RAN.is_match(line) => Says::Ran,
            (false, 0) => Says::Nothing,
            _ => Says::Skipped,
        };
    }
    // Node and others that write TAP
    if first == "#" || first == "ℹ" {
        let mut words = line.split_whitespace().skip(1);
        let (name, n) = (words.next().unwrap_or_default(), words.next());
        let n = n.and_then(|n| n.parse::<u64>().ok());
        return match (name, n, words.next()) {
            ("tests", Some(0), None) => Says::None,
            ("pass", Some(0), None) => Says::Zero,
            ("pass" | "fail" | "cancelled" | "todo", Some(1..), None) => Says::Ran,
            _ => Says::Nothing,
        };
    }
    let Some(((n, what), rest)) = all.split_first() else {
        return match RAN.is_match(line) {
            true => Says::Ran,
            false => Says::Nothing,
        };
    };
    let starts = low.starts_with(|c: char| c.is_ascii_digit());
    let or = |names: &[&str]| of(rest, names).unwrap_or(0);
    match what.as_str() {
        // RSpec, Minitest, test-unit, Jasmine and ExUnit
        "examples" | "example" | "specs" | "spec" | "runs" | "run" | "tests" | "test"
            if starts && of(rest, &["failures", "failure"]).is_some() =>
        {
            let out = ["skips", "skip", "skipped", "excluded", "omissions"];
            return left(*n, or(&out));
        }
        // Mocha
        "passing" if starts && *n == 0 => return Says::Zero,
        // Bun
        "pass" if starts && *n == 0 && rest.is_empty() => return Says::Zero,
        _ => {}
    }
    if low.starts_with("ran 0 tests ") {
        return Says::None;
    }
    // Nextest
    if first == "Summary" && low.contains(" run: ") {
        let n = of(&all, &["test", "tests"]);
        return match n {
            Some(0) => Says::None,
            _ => Says::Ran,
        };
    }
    // Pytest and Deno
    let timed = low.contains(" in ") && low.trim_end_matches('=').trim_end().ends_with('s');
    if timed && starts && all.iter().any(|(_, w)| w == "deselected" || w == "skipped") {
        let quiet = ["skipped", "deselected", "warning", "warnings", "in"];
        if all
            .iter()
            .all(|(n, w)| *n == 0 || quiet.contains(&w.as_str()))
        {
            return match of(&all, &["skipped"]) {
                Some(1..) => Says::Skipped,
                _ => Says::None,
            };
        }
        return Says::Ran;
    }
    if low.starts_with("ok | 0 passed") && of(&all, &["failed"]) == Some(0) {
        return Says::Zero;
    }
    // Any other program that counts what passed or failed
    let ran = [
        "passed", "failed", "passing", "failing", "pass", "fail", "error", "errors",
    ];
    if all.iter().any(|(n, w)| *n > 0 && ran.contains(&w.as_str())) || RAN.is_match(line) {
        return Says::Ran;
    }
    Says::Nothing
}

/// Whether a filter fits no test on purpose, as `go test -run '^$'` to only build them.
fn on_purpose(words: &[String]) -> bool {
    let value = words.windows(2).find(|w| w[0] == "-run").map(|w| &w[1]);
    let value = value.map(String::as_str);
    let value = value.or_else(|| words.iter().find_map(|w| w.strip_prefix("-run=")));
    value.is_some_and(|v| {
        let v = v.trim_matches(['^', '$']).to_ascii_lowercase();
        let name = ["none", "nothing", "no", "notest", "notests", "noop"];
        v.chars().all(|c| c == 'x' || !c.is_ascii_alphabetic()) || name.contains(&v.as_str())
    })
}

/// Whether a command surely runs no tests.
fn beside(words: &[String]) -> bool {
    let words = meant(words);
    let Some((first, rest)) = words.split_first() else {
        return true;
    };
    let first = base(first);
    let has = |names: &[&str]| rest.iter().any(|w| names.contains(&w.as_str()));
    // These start other commands, and a script can do anything.
    match first {
        "git" => return !has(&["bisect", "rebase", "submodule"]),
        "source" | "." => {
            let file = rest.first().map(|w| base(w)).unwrap_or_default();
            return file.starts_with("activate") || file.starts_with(".env");
        }
        "cargo" | "go" => {
            let word = rest.iter().find(|w| !w.starts_with(['-', '+']));
            return word.is_some_and(|w| PREPARE.contains(&w.as_str()));
        }
        _ if STARTERS.contains(&first) => {
            let word = rest.first().map(String::as_str);
            return matches!(word, Some("install" | "ci" | "i" | "add"));
        }
        _ => {}
    }
    // An agent often changes a file with a short script before it runs the tests.
    let short = first.starts_with("python") && rest.iter().all(|w| w == "-");
    BESIDE.contains(&first) || PARTS.contains(&first) || short
}

/// Whether the script that a package manager printed runs tests with one known program and nothing
/// else. Several scripts can have run, and any of them could have tests of its own.
fn one_script(output: &str) -> bool {
    let shown = output.lines().filter_map(|l| {
        let rest = l.strip_prefix("> ").or_else(|| l.strip_prefix("$ "))?;
        // The name of the package and the script, as in `> x@1.0.0 test`.
        let name = rest.split_whitespace().next()?;
        let title = l.starts_with("> ") && name.trim_start_matches('@').contains('@');
        (!title).then_some(rest)
    });
    let shown: Vec<_> = shown.collect();
    let [script] = shown[..] else {
        return false;
    };
    let mut tests = Tests::default();
    let safe = parts(script).iter().all(|p| {
        let before = tests.all();
        add(&mut tests, &p.words, false);
        !p.inside && (tests.all() > before || beside(&p.words))
    });
    safe && tests.all() == 1 && tests.scripts == 0
}

/// Whether a command does more with a file than to name, move or remove it.
pub(crate) fn uses(command: &str, path: &str) -> bool {
    let others = [
        "git", "ls", "rm", "mv", "cp", "touch", "echo", "find", "stat", "wc", "du", "test",
    ];
    parts(command).iter().any(|p| {
        let first = meant(&p.words).first();
        first.is_some_and(|w| !others.contains(&base(w)))
            && p.words.iter().any(|w| w.contains(base(path)))
    })
}

/// What an agent should hear about a command that ran no test, from what the command printed.
/// `whole` says whether the client gave all of it, and `one_crate` whether Cargo finds a single
/// package where the command ran.
pub(crate) fn nothing(command: &str, output: &str, whole: bool, one_crate: bool) -> Option<String> {
    let all = parts(command);
    let mut tests = Tests::default();
    // Another folder can be another package.
    let moves = |p: &Part| ["cd", "pushd"].contains(&p.words[0].as_str());
    let one_crate = one_crate && !all.iter().any(moves);
    for Part { words, inside } in &all {
        let other = |w: &String| {
            let name = w.split('=').next().unwrap_or(w);
            OTHER.contains(&w.as_str()) || OTHER.contains(&name)
        };
        if words.iter().any(other) || on_purpose(words) {
            return None;
        }
        let before = tests.all();
        add(&mut tests, words, one_crate);
        let ran = tests.all() > before;
        if ran && *inside || !ran && !beside(words) {
            return None;
        }
    }
    if tests.all() != 1 {
        return None;
    }
    // Each line begins anew after a code without an end.
    let lines = output.lines().map(|l| strip_str(l).to_string());
    let output = lines.collect::<Vec<_>>().join("\n");
    let seen = match (seen(&all, output.lines().count()), whole) {
        // The client keeps the end of what is too long.
        (Seen::Whole, false) => Seen::End,
        (seen, _) => seen,
    };
    if seen != Seen::Whole && tests.alone == 0 {
        return None;
    }
    // Codex hands over what a command has printed so far.
    if output.contains("Process running with session ID") {
        return None;
    }
    let known = tests.scripts == 0 || one_script(&output);
    let (mut started, mut summed) = (0, 0);
    let (mut none, mut skipped, mut zero, mut nowhere) = (None, None, None, None);
    // Unittest writes in the next lines how many of its tests were skipped.
    let mut waiting = 0;
    for line in output.lines().filter(|l| l.len() <= LINE) {
        started += usize::from(STARTED.is_match(line));
        summed += usize::from(line.trim_start().starts_with("test result:"));
        let low = line.trim().to_ascii_lowercase();
        if low.starts_with("ran ") && !low.contains(" across ") {
            let n = counts(line);
            waiting = n
                .first()
                .filter(|(_, w)| w.starts_with("test"))
                .map_or(0, |(n, _)| *n);
            if waiting > 0 {
                continue;
            }
        } else if waiting > 0 && !low.is_empty() {
            let out = labelled(line, "skipped=").unwrap_or(0);
            if !low.starts_with("ok") || out < waiting {
                return None;
            }
            waiting = 0;
            skipped = Some(line);
            continue;
        }
        // Go leaves the mark out of the last line if it was given no package.
        let warned = none.is_some_and(|l: &str| l.starts_with("testing: warning"));
        match says(line) {
            Says::Ran if warned && line.starts_with("ok  \t") => none = Some(line),
            Says::Ran => return None,
            Says::None => none = Some(line),
            Says::Skipped => skipped = Some(line),
            Says::Zero => zero = Some(line),
            Says::Nothing if low.contains(NO_PROJECT) => nowhere = Some(line),
            Says::Nothing => {}
        }
    }
    // A test with a program of its own writes no summary that is known here.
    let silent = summed > 0 && started != summed && !(one_crate && started == 0);
    if waiting > 0 || silent {
        return None;
    }
    // Of single lines, the one that counts failures may be missing.
    let zero = zero.filter(|_| seen != Seen::Lines);
    let line = skipped.or(none).or(zero).filter(|_| known).or(nowhere)?;
    let what = match skipped {
        Some(_) => "skipped every test",
        None => "ran no test",
    };
    let line: String = line.trim().chars().take(QUOTE).collect();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(format!(
        "This command {what}, so it says nothing about your change: \"{line}\". Check its filter, its paths and the folder.\n"
    ))
}

#[cfg(test)]
mod tests {
    use super::nothing;

    fn said(command: &str, output: &str) -> Option<String> {
        nothing(command, output, true, true)
    }

    #[test]
    fn every_program_that_ran_nothing_is_noticed() {
        for (command, output) in [
            (
                "cargo test pump",
                "     Running unittests src/lib.rs (target/debug/deps/x-1)\n\nrunning 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.00s",
            ),
            (
                "go test -run Pump ./...",
                "ok  \tx/a\t0.01s [no tests to run]\n?   \tx/b\t[no test files]",
            ),
            (
                "npx vitest run -t pump",
                " Test Files  2 skipped (2)\n      Tests  8 skipped (8)",
            ),
            (
                "npx jest -t pump",
                "Test Suites: 1 skipped, 0 of 1 total\nTests:       4 skipped, 4 total",
            ),
            (
                "npx jest --passWithNoTests x",
                "No tests found, exiting with code 0",
            ),
            ("npx mocha -g pump", "\n  0 passing (2ms)\n"),
            (
                "python -m pytest -k pump",
                "==== 12 deselected in 0.10s ====",
            ),
            ("uv run pytest", "==== 3 skipped in 0.10s ===="),
            ("python -m unittest", "Ran 0 tests in 0.000s\n\nOK"),
            (
                "python -m unittest a",
                "Ran 2 tests in 0.000s\n\nOK (skipped=2)",
            ),
            ("bundle exec rspec -e pump", "0 examples, 0 failures"),
            ("vendor/bin/phpunit", "No tests executed!"),
            (
                "mvn test",
                "Tests run: 2, Failures: 0, Errors: 0, Skipped: 2",
            ),
            (
                "npm test -- -g pump",
                "\n> a@1.0.0 test\n> tsc && mocha -g pump\n\n  0 passing (2ms)",
            ),
            (
                "python3 - <<'X'\nprint(1)\nX\nnpx mocha",
                "1\n  0 passing (2ms)",
            ),
            (
                "(cd web && FORCE_COLOR=0 npx mocha 'a b' > a.log 2>&1); cat < a.log",
                "\u{1b}[32m  0 passing\u{1b}[0m (2ms)",
            ),
            (
                "for f in a b; do cat $f; done; if true; then npx mocha &> x; fi",
                "  0 passing (2ms)",
            ),
            ("bun run test", "$ mocha\n\n  0 passing (2ms)"),
            (
                ". .venv/bin/activate && npm ci && pytest -k 'z`'",
                "2 deselected in 0.00s",
            ),
            // The first program behind a pipe can fail without anybody noticing.
            (
                "bun test ./src/add 2>&1 | tail -4",
                "bun test v1.4.5 (a7733435c)\nTest filter \"./src/add\" had no matches in --cwd=\"/x\"",
            ),
            (
                "bun test src/a | tail",
                "The following filters did not match any test files in --cwd=\"/x\":\n src/a\n3 files were searched [2.00ms]",
            ),
            (
                "bun test -t zzz | tail",
                "error: regex \"zzz\" matched 0 tests. Searched 1 file (skipping 1 test) [21.00ms]",
            ),
            (
                "npx mocha nope/ | tail",
                "\u{1b}[31mError: No test files found: \"nope/\"\u{1b}[39m",
            ),
            (
                "npx playwright test nope | tail",
                "Error: No tests found.\nMake sure that arguments are regular expressions matching test files.",
            ),
            (
                "npx ava nope.js | tail",
                "\n  × Couldn’t find any files to test\n",
            ),
            (
                "cargo test --test nope 2>&1 | head -3",
                "error: no test target named `nope` in default-run packages\n\nhelp: available test targets:",
            ),
            ("yarn test", "$ mocha\n\n  0 passing (2ms)"),
            (
                "npx tsc --noEmit && git status -s; npx mocha",
                "  0 passing (2ms)",
            ),
            ("ctest -R pump", "No tests were found!!!"),
            ("node --test", "# tests 0\n# pass 0\n# fail 0"),
            (
                "pnpm --filter pump test",
                "No projects matched the filters in \"/x\"",
            ),
            (
                "cat > a.js <<'EOF'\nlet a = 1 | 2\nEOF\nnpx vitest run a",
                "No test files found, exiting with code 0",
            ),
            (
                "timeout 60 npx vitest run -t pump 2>&1 | tail -5",
                " Test Files  2 skipped (2)\n      Tests  8 skipped (8)\n   Start at  1\n   Duration  1s\nx",
            ),
        ] {
            assert!(said(command, output).is_some(), "{command}");
        }
        let text = said("npx mocha", "  0 passing (2ms)").unwrap();
        assert_eq!(
            text,
            "This command ran no test, so it says nothing about your change: \"0 passing (2ms)\". Check its filter, its paths and the folder.\n"
        );
    }

    #[test]
    fn a_run_that_says_so_in_other_words_or_beside_another_one_counts() {
        let cargo = "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out";
        let own = format!(
            "     Running tests/ui.rs (target/debug/deps/ui-1)\n3 cases ok\n   Doc-tests x\n\n{cargo}"
        );
        let bats = format!("{cargo}\nok 1 - starts");
        for (command, output) in [
            ("cargo test", own.as_str()),
            ("make test", bats.as_str()),
            (
                "mix test",
                "There are no tests to run\n1 doctest, 5 tests, 0 failures",
            ),
            (
                "composer test && vendor/bin/phpunit",
                "OK (5 tests, 10 assertions)\nNo tests executed!",
            ),
            (
                "make check",
                "OK (5 tests, 10 assertions)\nNo tests executed!",
            ),
            (
                "dotnet test",
                "No test matches the given testcase filter `x` in a.dll\nTotal tests: 5\n     Passed: 5",
            ),
            (
                "make test",
                "No tests were found!!!\n100% tests passed, 0 tests failed out of 5",
            ),
            (
                "npm test --workspaces",
                "No test files found, exiting with code 0\n  5 tests passed",
            ),
            (
                "mvn test",
                "No tests to run.\nTests: succeeded 12, failed 0",
            ),
            (
                "pytest -q > a.log; pytest -q -k zzz",
                "2 deselected in 0.00s",
            ),
            (
                "for k in a b; do pytest -q -k $k; done | tail -1",
                "2 deselected in 0.00s",
            ),
            // Another command could have run tests without saying so.
            ("./run.sh && pytest -q -k zzz", "2 deselected in 0.00s"),
            (
                "./gradlew test && npx mocha",
                "BUILD SUCCESSFUL in 3s\n  0 passing (2ms)",
            ),
            (
                "npm test --workspaces",
                "\n> a@1.0.0 test\n> node --test\n\n# tests 0\n\n> b@1.0.0 test\n> node check.js\n\nall good",
            ),
            (
                "npm test",
                "\n> a@1.0.0 test\n> mocha && node check.js\n\n  0 passing (2ms)\nall good",
            ),
            ("cargo test | grep -m1 'test result'", cargo),
            (
                "npx vitest run --changed=main",
                "No test files found, exiting with code 0",
            ),
            (
                "bun run test",
                "$ node --test && node check.js\n# tests 0\nall good",
            ),
            (
                "npm run ci > /dev/null && pytest -k z",
                "2 deselected in 0.00s",
            ),
            ("source ./all.sh; pytest -k z", "2 deselected in 0.00s"),
            (
                "git bisect run pytest; pytest -k z",
                "2 deselected in 0.00s",
            ),
            (
                "echo `pytest -q > /dev/null`; pytest -k z",
                "2 deselected in 0.00s",
            ),
            ("go test ./... | tail -n +6", "?   \tx/b\t[no test files]"),
            ("cargo test | grep -Em1 'test result'", cargo),
            (
                "bun test ./a ./b",
                "Test filter \"./b\" had no matches in --cwd=\"/x\"\n 1 pass\n 0 fail",
            ),
            ("node build.js --test", "# tests 0"),
            (
                "bun test a 2>&1 | head -5",
                "Could not find 'en.json', using defaults\nx\ny\nz\nz",
            ),
            (
                "npx playwright test pw 2>&1 | head -4",
                "Running 2 tests\n  1) a\n    Error: No tests found\n    at x",
            ),
            // An example that is pending did run, and had to fail.
            ("rspec", "1 example, 0 failures, 1 pending"),
            (
                "ls tests | xargs pytest; pytest -k zzz",
                "2 deselected in 0.00s",
            ),
            (
                "rspec 2>&1 | head -20",
                "All examples were filtered out; ignoring {:focus=>true}",
            ),
            ("node --test", "# tests 1\n# pass 0\n# fail 0\n# todo 1"),
            // Only to build them.
            ("go test -run=^# ./...", "ok  \tx\t0.002s [no tests to run]"),
            (
                "go test -run NoTests ./...",
                "ok  \tx\t0.002s [no tests to run]",
            ),
            (
                "go test -count=0 ./...",
                "ok  \tx\t0.002s [no tests to run]",
            ),
            ("pytest --collectonly -q", "2 deselected in 0.00s"),
            // No test was asked for.
            ("mvn package", "[INFO] No tests to run."),
            (
                "pnpm --filter latest-news build",
                "No projects matched the filters",
            ),
            (
                "pnpm --filter test build",
                "No projects matched the filters",
            ),
            (
                "npx turbo run build --filter=@acme/test-utils",
                "No tasks were executed as part of this run.",
            ),
            (
                "npx jest",
                "Tests: 18446744073709551615 skipped, 5 skipped, 1 passed",
            ),
        ] {
            assert_eq!(said(command, output), None, "{command}");
        }
        // The last package stands for all.
        for command in [
            "cargo test --workspace --lib a | tail -1",
            "go test net/http errors | tail -1",
        ] {
            let last = if command.starts_with("go") {
                "ok  \terrors\t0.1s [no tests to run]"
            } else {
                cargo
            };
            assert_eq!(said(command, last), None, "{command}");
        }
    }

    #[test]
    fn one_test_that_ran_or_any_doubt_keeps_it_silent() {
        let none = "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out";
        let some = "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out";
        let both = format!("{some}\n{none}");
        for (command, output) in [
            // Documentation tests of Cargo are often empty.
            ("cargo test", both.as_str()),
            // The first line may be cut away.
            ("cargo test | tail -1", none),
            ("cargo test --no-run", none),
            (
                "go test -run '^$' ./...",
                "ok  \tx\t0.01s [no tests to run]",
            ),
            (
                "go test ./...",
                "ok  \tx/a\t0.01s\n?   \tx/b\t[no test files]",
            ),
            ("npx jest", "Tests:       4 skipped, 1 passed, 5 total"),
            (
                "npx jest --listTests",
                "No tests found, exiting with code 0",
            ),
            ("pytest", "==== 1 passed, 3 skipped in 0.10s ===="),
            (
                "python -m unittest",
                "Ran 2 tests in 0.000s\n\nOK (skipped=1)",
            ),
            ("python -m unittest", "Ran 2 tests in 0.000s\n\nOK"),
            ("npx mocha", "  0 passing (2ms)\n  1 failing"),
            // A command that only shows such a text.
            ("cat log.txt", "No tests found, exiting with code 0"),
            ("grep -rn 'test result' docs", none),
            ("git log", "0 passing"),
            // Nothing that is known.
            ("npm test", "done"),
        ] {
            assert_eq!(said(command, output), None, "{command}");
        }
        // In a workspace, the end of the output does not count every package.
        let command = "cargo test --lib pump | tail -1";
        assert!(nothing(command, none, true, true).is_some());
        assert_eq!(nothing(command, none, true, false), None);
        // The client left out the beginning.
        assert_eq!(nothing("cargo test pump", none, false, true), None);
    }
}
