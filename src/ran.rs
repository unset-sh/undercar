//! Whether a command that should run tests ran any. Many test programs end well when a filter fits
//! no test or when all tests are skipped, and an agent then takes its change for tested. An agent
//! stops reading warnings that are often wrong, so in doubt nothing is said.

use regex::Regex;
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
const WITH_WORD: [(&str, &[&str], bool); 9] = [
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
/// Programs that start what a project names. What they print can come from several others.
const STARTERS: [&str; 18] = [
    "npm", "pnpm", "yarn", "bun", "deno", "make", "gmake", "just", "task", "rake", "rails", "tox",
    "nox", "hatch", "turbo", "nx", "mvn", "mvnw",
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
const OTHER: [&str; 24] = [
    "--list",
    "--listTests",
    "--list-tests",
    "--list-suites",
    "--collect-only",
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
/// Characters of the line that is shown as the reason.
const QUOTE: usize = 100;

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
    /// Others that run or start tests.
    several: usize,
}

/// The commands in a line of shell, each as its words, without variables before it, where output
/// goes, and data after `<<`. Agents often change a file with such data and run the tests after it.
fn parts(command: &str) -> Vec<Vec<String>> {
    let mut parser = tree_sitter::Parser::new();
    if parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .is_err()
    {
        return Vec::new();
    }
    let Some(tree) = parser.parse(command, None) else {
        return Vec::new();
    };
    let mut all = Vec::new();
    let mut open = vec![tree.root_node()];
    while let Some(node) = open.pop() {
        let mut walk = node.walk();
        let inside: Vec<_> = node.named_children(&mut walk).collect();
        if node.kind() == "command" {
            let words = inside.iter().filter(|n| {
                let kind = n.kind();
                kind != "variable_assignment" && !kind.contains("redirect")
            });
            let text = |n: &tree_sitter::Node| command.get(n.byte_range());
            let words = words.filter_map(text).map(|w| w.replace(['\'', '"'], ""));
            all.push(words.collect());
        }
        // In the order of the text.
        open.extend(inside.into_iter().rev());
    }
    all.retain(|words: &Vec<String>| !words.is_empty());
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

/// Adds what one part of a command runs.
fn add(tests: &mut Tests, words: &[String], one_crate: bool) {
    let words = meant(words);
    let Some((first, rest)) = words.split_first() else {
        return;
    };
    let first = base(first);
    let has = |name: &str| rest.iter().any(|w| w == name);
    let about = |w: &String| w.contains("test") || w.contains("spec") || w.contains("check");
    // Options can stand between a program and its word.
    let python = first.starts_with("python");
    let module = rest.iter().position(|w| w == "-m").map(|i| i + 1);
    let module = module.and_then(|i| rest.get(i)).map(String::as_str);
    if RUNNERS.contains(&first) || python && matches!(module, Some("pytest" | "unittest")) {
        tests.alone += 1;
        return;
    }
    let known = WITH_WORD.iter();
    let known = known.filter(|(name, words, _)| *name == first && words.iter().any(|w| has(w)));
    if let Some((_, _, alone)) = known.into_iter().next() {
        // Cargo writes one summary for each program that it builds.
        let one = |w: &&String| {
            let name = w.split('=').next().unwrap_or(w);
            ["--test", "--lib", "--bin", "--doc", "--example"].contains(&name)
        };
        let glob = rest.iter().any(|w| w.contains('*'));
        let single = first == "cargo" && one_crate && !glob && rest.iter().filter(one).count() == 1;
        let paths = rest
            .iter()
            .filter(|w| w.starts_with('.') || w.contains('/'));
        let one_package =
            first == "go" && !rest.iter().any(|w| w.contains("...")) && paths.count() <= 1;
        match *alone || single || one_package {
            true => tests.alone += 1,
            false => tests.several += 1,
        }
        return;
    }
    let script = |w: &str| base(w).ends_with(".sh") || w.starts_with("./") || w.contains("/bin/");
    let shell = ["sh", "bash", "zsh"].contains(&first) && rest.first().is_some_and(about);
    let file = python || first == "ruby" || script(first);
    let own = about(&first.to_owned()) || !script(first) && rest.iter().any(about);
    if STARTERS.contains(&first) || shell || file && own {
        tests.several += 1;
    }
}

/// How much `tail`, `head`, `grep` and the like leave of the output that has `lines` lines.
fn seen(all: &[Vec<String>], lines: usize) -> Seen {
    let parts = all.iter().filter_map(|words| {
        let words = meant(words);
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
        return match base(&words[0]) == "grep" && words.iter().any(sums) {
            true => Seen::Whole,
            false => Seen::Lines,
        };
    }
    // Fewer lines than it lets through means that it left out none.
    let mut most = Some(10);
    let mut before = "";
    for word in &words[1..] {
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
    Some(all.fold(first, |sum, (n, _)| sum + n))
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
const NONE: [&str; 20] = [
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
/// The same from programs that also run other things than tests.
const NO_PROJECT: [&str; 3] = [
    "no projects matched the filters",
    "no tasks were executed as part of this run",
    "no tasks were run",
];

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
    if NONE.iter().any(|s| low.starts_with(s)) {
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
            ("pass" | "fail" | "cancelled", Some(1..), None) => Says::Ran,
            _ => Says::Nothing,
        };
    }
    let Some(((n, what), rest)) = all.split_first() else {
        return Says::Nothing;
    };
    let starts = low.starts_with(|c: char| c.is_ascii_digit());
    let or = |names: &[&str]| of(rest, names).unwrap_or(0);
    match what.as_str() {
        // RSpec, Minitest, test-unit, Jasmine and ExUnit
        "examples" | "example" | "specs" | "spec" | "runs" | "run" | "tests" | "test"
            if starts && of(rest, &["failures", "failure"]).is_some() =>
        {
            let out = [
                "pending",
                "pendings",
                "skips",
                "skip",
                "skipped",
                "excluded",
                "omissions",
            ];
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
    if all.iter().any(|(n, w)| *n > 0 && ran.contains(&w.as_str())) {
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
        v.chars().all(|c| c == 'x') || v == "none"
    })
}

/// What an agent should hear about a command that ran no test, from what the command printed.
/// `whole` says whether the client gave all of it, and `one_crate` whether Cargo finds a single
/// package where the command ran.
pub(crate) fn nothing(command: &str, output: &str, whole: bool, one_crate: bool) -> Option<String> {
    let all = parts(command);
    if all
        .iter()
        .any(|words| words.iter().any(|w| OTHER.contains(&w.as_str())) || on_purpose(words))
    {
        return None;
    }
    let mut tests = Tests::default();
    // Another folder can be another package.
    let one_crate = one_crate && !all.iter().any(|w| w[0] == "cd");
    for words in &all {
        add(&mut tests, words, one_crate);
    }
    if tests.alone + tests.several == 0 {
        return None;
    }
    let output = crate::named::plain(output);
    let seen = match (seen(&all, output.lines().count()), whole) {
        // The client keeps the end of what is too long.
        (Seen::Whole, false) => Seen::End,
        (seen, _) => seen,
    };
    if seen != Seen::Whole && (tests.several > 0 || tests.alone > 1) {
        return None;
    }
    let project = command.contains("test");
    let (mut none, mut skipped, mut zero) = (None, None, None);
    // Unittest writes in the next lines how many of its tests were skipped.
    let mut waiting = 0;
    for line in output.lines() {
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
            Says::Nothing if project && NO_PROJECT.iter().any(|s| low.contains(s)) => {
                none = Some(line);
            }
            Says::Nothing => {}
        }
    }
    if waiting > 0 {
        return None;
    }
    // Of single lines, the one that counts failures may be missing.
    let zero = zero.filter(|_| seen != Seen::Lines);
    let line = skipped.or(none).or(zero)?;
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
                "running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.00s",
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
