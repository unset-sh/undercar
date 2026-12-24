//! The commands with which a repository already checks itself, as its CI, its instructions and its
//! files of commands write them. A guess from a manifest leaves out what only they say, such as
//! the features to build with, or that a warning is an error.
use crate::{links::Source, snapshot::Snapshot, tools::script_in};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use serde_json::Value;

/// What a command checks. Its order is the one in which an agent should run them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    RustFormat,
    RustLint,
    RustTest,
    /// Nextest leaves out the tests in comments.
    RustDoc,
    ScriptTypes,
    ScriptLint,
    PythonFormat,
    PythonLint,
    PythonTypes,
    PythonTest,
    GoVet,
    GoLint,
    GoTest,
}

pub(crate) struct Written {
    pub kind: Kind,
    /// Where it runs, from the root.
    pub folder: String,
    pub command: String,
    /// The file that says so.
    pub path: String,
    /// How much it covers, compared with others of its kind.
    covers: i32,
}

/// The one of a kind that covers most, in this folder. CI comes first, because it surely runs.
pub(crate) fn best<'a>(all: &'a [Written], kind: Kind, folder: &str) -> Option<&'a Written> {
    let fits = all.iter().filter(|w| w.kind == kind && w.folder == folder);
    fits.rev().max_by_key(|w| w.covers)
}

/// Every command that checks this repository and can run anywhere as it is written.
pub(crate) fn commands(files: &Snapshot) -> Vec<Written> {
    let mut out = Vec::new();
    for (path, text) in sources(files) {
        for script in scripts(files, path, text) {
            read(files, path, &script, &mut out);
        }
    }
    out
}

/// The files that can say it, CI first and then what people and agents are told.
fn sources(files: &Snapshot) -> Vec<(&str, &str)> {
    let rank = |path: &str| {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let name = name.to_ascii_lowercase();
        let yaml = name.ends_with(".yml") || name.ends_with(".yaml");
        match folder {
            ".github/workflows" if yaml => Some(0),
            "" if name == ".gitlab-ci.yml" => Some(0),
            "" | ".github" | "docs" => match name.as_str() {
                "agents.md" | "claude.md" => Some(1),
                "contributing.md" | "development.md" => Some(2),
                "makefile" | "justfile" if folder.is_empty() => Some(3),
                _ => None,
            },
            _ => None,
        }
    };
    let all = files.texts().filter_map(|(p, t)| Some((rank(p)?, p, t)));
    let mut all: Vec<_> = all.collect();
    all.sort_by_key(|(rank, path, _)| (*rank, *path));
    all.into_iter().map(|(_, p, t)| (p, t)).collect()
}

struct Script {
    /// Where it starts.
    folder: String,
    text: String,
    /// Whether its variables could decide what a test does. A linter or a compiler reads none.
    set: bool,
}

/// The shell texts in a file.
fn scripts(files: &Snapshot, path: &str, text: &str) -> Vec<Script> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let at_top = |text: String| Script {
        folder: String::new(),
        text,
        set: false,
    };
    if path.starts_with(".github/workflows/") {
        return workflow(files, path, text);
    }
    if name == ".gitlab-ci.yml" {
        let all: Value = serde_saphyr::from_str(text).unwrap_or_default();
        // What stands here holds for each job.
        let shared = |v: &Value| {
            let more = ["variables", "services", "before_script"];
            more.iter().any(|m| v.get(m).is_some())
        };
        if shared(&all) || shared(&all["default"]) {
            return Vec::new();
        }
        let jobs = all.as_object().into_iter().flatten().map(|(_, job)| job);
        // Only some changes start such a job, or it needs more than the code.
        let more = [
            "only",
            "except",
            "rules",
            "when",
            "services",
            "variables",
            "before_script",
            "extends",
            "allow_failure",
        ];
        let jobs = jobs.filter(|j| !more.iter().any(|m| j.get(m).is_some()));
        let script = |job: &Value| match &job["script"] {
            Value::String(one) => Some(one.clone()),
            Value::Array(many) => {
                let lines = many.iter().filter_map(Value::as_str);
                Some(lines.collect::<Vec<_>>().join("\n"))
            }
            _ => None,
        };
        return jobs.filter_map(script).map(at_top).collect();
    }
    if name.to_ascii_lowercase().ends_with(".md") {
        // Who follows the text stays in the folder that an earlier block went to.
        let moves = |block: &String| {
            let mut to = block
                .lines()
                .filter_map(|l| l.trim_start_matches("$ ").strip_prefix("cd "));
            to.any(|f| {
                let folder = f.trim().trim_start_matches("./").trim_end_matches('/');
                files
                    .files
                    .keys()
                    .any(|p| p.starts_with(&format!("{folder}/")))
            })
        };
        let all = blocks(text);
        let end = all.iter().position(moves).map_or(all.len(), |at| at + 1);
        return all.into_iter().take(end).map(at_top).collect();
    }
    // Make starts a shell for each line, and Just does so too.
    let text = text.replace("\\\n", " ");
    let lines = text.lines().filter(|l| l.starts_with([' ', '\t']));
    let lines = lines.map(|l| l.trim_start().trim_start_matches(['@', '-']));
    lines.map(|l| at_top(l.to_owned())).collect()
}

/// Whether a workflow of GitHub runs for each change, and not only for a release or by hand.
fn for_changes(all: &Value) -> bool {
    let on = |event: &str| match &all["on"] {
        Value::String(one) => one == event,
        Value::Array(many) => many.iter().any(|e| e == event),
        Value::Object(many) => many.contains_key(event),
        _ => false,
    };
    let tags = all["on"]["push"].as_object();
    let tags = tags.is_some_and(|p| p.contains_key("tags") && !p.contains_key("branches"));
    on("pull_request") || on("merge_group") || on("push") && !tags
}

/// The steps of a workflow that need nothing but the code.
fn workflow(files: &Snapshot, path: &str, text: &str) -> Vec<Script> {
    let all: Value = serde_saphyr::from_str(text).unwrap_or_default();
    // Another workflow can start this one.
    let calls = |(p, t): (&str, &str)| {
        p.starts_with(".github/workflows/")
            && t.contains(&format!("uses: ./{path}"))
            && for_changes(&serde_saphyr::from_str(t).unwrap_or_default())
    };
    if !for_changes(&all) && !files.texts().any(calls) {
        return Vec::new();
    }
    let place = |v: &Value| {
        Some(
            v["defaults"]["run"]["working-directory"]
                .as_str()?
                .to_owned(),
        )
    };
    // Colors and the compiler's own settings don't change what a test needs.
    let plain = |name: &String| {
        let known = [
            "CARGO_",
            "RUST",
            "CI",
            "FORCE_COLOR",
            "NO_COLOR",
            "PY_COLORS",
            "TERM",
        ];
        known.iter().any(|k| name.starts_with(k))
    };
    let set = |v: &Value| {
        let mut names = v["env"].as_object().into_iter().flatten();
        names.any(|(name, _)| !plain(name))
    };
    let free = |v: &Value| {
        let mut values = v["env"].as_object().into_iter().flatten();
        // A secret, a matrix or a server, which a compiler can ask too.
        let other = |v: &Value| {
            v.as_str()
                .is_some_and(|v| v.contains("${{") || v.contains("://"))
        };
        let more = ["if", "services", "container", "continue-on-error"];
        !values.any(|(_, v)| other(v)) && !more.iter().any(|m| v.get(m).is_some())
    };
    let mut out = Vec::new();
    if !free(&all) {
        return out;
    }
    for (_, job) in all["jobs"].as_object().into_iter().flatten() {
        let system = job["runs-on"].as_str().unwrap_or_default();
        if !free(job) || system.starts_with("windows") || system.starts_with("macos") {
            continue;
        }
        let usual = place(job).or_else(|| place(&all)).unwrap_or_default();
        for step in job["steps"].as_array().into_iter().flatten() {
            if let Some(run) = step["run"].as_str().filter(|_| free(step)) {
                let own = step["working-directory"].as_str();
                out.push(Script {
                    folder: own.unwrap_or(&usual).to_owned(),
                    text: run.to_owned(),
                    set: set(&all) || set(job) || set(step),
                });
            }
        }
    }
    out
}

/// The commands that a text shows on their own: blocks of code, and list items that begin with a
/// command. One in the middle of a sentence can be one to avoid, and so can one below such a
/// sentence. Undercar's own part is no source.
fn blocks(text: &str) -> Vec<String> {
    let bad = |said: &str| {
        let no = [
            "not",
            "never",
            "don't",
            "don’t",
            "avoid",
            "instead",
            "wrong",
            "bad",
            "no",
            "cannot",
            "can't",
            "deprecated",
            "old",
            "without",
        ];
        let said = said.to_lowercase();
        let mut words = said.split(|c: char| c.is_whitespace() || ",.:;!()*".contains(c));
        words.any(|w| no.contains(&w))
    };
    let (before, rest) = text
        .split_once("<!-- undercar:start -->")
        .unwrap_or((text, ""));
    let after = rest.split_once("<!-- undercar:end -->").map_or("", |p| p.1);
    let mut out = Vec::new();
    for text in [before, after] {
        let mut block: Option<String> = None;
        let mut item: Option<String> = None;
        // What stands above a list, and what was said last.
        let mut above: Vec<String> = Vec::new();
        let mut said = String::new();
        for event in Parser::new(text) {
            match event {
                Event::Start(Tag::CodeBlock(_)) => block = Some(String::new()),
                Event::End(TagEnd::CodeBlock) => {
                    let good = !bad(&said) && !above.iter().any(|a| bad(a));
                    out.extend(block.take().filter(|_| good));
                }
                Event::Start(Tag::List(_)) => above.push(said.clone()),
                Event::End(TagEnd::List(_)) => {
                    above.pop();
                    said.clear();
                }
                Event::End(TagEnd::Item) => {
                    let good = !bad(&said) && !above.iter().any(|a| bad(a));
                    out.extend(item.take().filter(|_| good));
                }
                Event::Start(Tag::Item) => {
                    item = None;
                    said.clear();
                }
                Event::Start(Tag::Paragraph | Tag::Heading { .. }) => said.clear(),
                // One word only names a program.
                Event::Code(code) => {
                    if said.trim().is_empty() && !above.is_empty() && code.contains(' ') {
                        item = Some(code.to_string());
                    }
                    said.push('`');
                }
                Event::Text(part) => match &mut block {
                    Some(block) => *block += &part,
                    None => said += &part,
                },
                Event::SoftBreak => said.push(' '),
                _ => {}
            }
        }
    }
    out
}

/// Reads the commands of one shell text. It stops where only a shell knows what runs, and passes
/// over what has quotes or joins that can hide a failure, so it needs no reader for them.
fn read(files: &Snapshot, path: &str, script: &Script, out: &mut Vec<Written>) {
    let Script { folder, text, set } = script;
    let start = folder.trim_start_matches("./").trim_end_matches('/');
    let mut folder = if start == "." { "" } else { start }.to_owned();
    // Text after << is data.
    if folder.contains('$') || text.contains("<<") {
        return;
    }
    let text = text.replace("\\\n", " ");
    for line in text.lines().map(str::trim) {
        let line = line.trim_start_matches("$ ");
        let line = line.split(" #").next().unwrap_or_default();
        if line.starts_with('#') {
            continue;
        }
        let first = line.split_whitespace().next().unwrap_or_default();
        let opens = [
            "if", "for", "while", "until", "case", "function", "exit", "exec", "export", "source",
            ".", "pushd",
        ];
        let quotes = |q: char| line.matches(q).count() % 2 == 1;
        if opens.contains(&first) || quotes('\'') || quotes('"') {
            return;
        }
        if line.contains(['\'', '"']) {
            if line.contains("cd ") {
                return;
            }
            continue;
        }
        for command in line.split("&&") {
            let command = command.split_whitespace().collect::<Vec<_>>().join(" ");
            if command.contains(|c: char| "$`{}|;<>*?()[]&\\!".contains(c) || c.is_control())
                || command.len() > 200
            {
                // The folder can change in it, and a function or a group can go on below.
                if command.contains("cd ") || command.contains(['(', '{']) {
                    return;
                }
                break;
            }
            if let Some(to) = command.strip_prefix("cd ") {
                if to.starts_with(['/', '~', '-']) || to.contains("..") {
                    return;
                }
                let to = to.trim_start_matches("./").trim_end_matches('/');
                folder = within(&folder, to);
                continue;
            }
            let words: Vec<_> = command.split(' ').collect();
            let here = Here {
                files,
                folder: &folder,
            };
            let found = here.checks(&words, 3);
            let tests = [
                Kind::RustTest,
                Kind::RustDoc,
                Kind::PythonTest,
                Kind::GoTest,
            ];
            if let Some((kind, covers)) = found.filter(|(k, _)| !(*set && tests.contains(k))) {
                out.push(Written {
                    kind,
                    folder: folder.clone(),
                    command,
                    path: path.to_owned(),
                    covers,
                });
            }
        }
    }
}

fn within(folder: &str, path: &str) -> String {
    match folder {
        "" => path.to_owned(),
        _ => format!("{folder}/{path}"),
    }
}

/// Goes through the words of a command. `None` if one is no known option: an unknown one could
/// check less, change files or need something. `alone` stand alone and `valued` have a value, after
/// a space or `=`. Gives back the rest, such as folders.
fn known<'a>(words: &[&'a str], alone: &[&str], valued: &[&str]) -> Option<Vec<&'a str>> {
    let mut rest = Vec::new();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let name = word.split('=').next().unwrap_or_default();
        if !word.starts_with('-') {
            rest.push(*word);
        } else if valued.contains(&name) {
            if name == *word {
                words.next().filter(|v| !v.starts_with('-'))?;
            }
        } else if !alone.contains(word) {
            return None;
        }
    }
    Some(rest)
}

/// The folder in which a command runs.
struct Here<'a> {
    files: &'a Snapshot,
    folder: &'a str,
}

impl Here<'_> {
    /// Whether these folders hold most of the files with such a name.
    fn most(&self, folders: &[&str], file: impl Fn(&str) -> bool) -> bool {
        if folders.is_empty() || folders.contains(&".") {
            return true;
        }
        let start = match self.folder {
            "" => String::new(),
            folder => format!("{folder}/"),
        };
        let inside = |path: &str| {
            folders.iter().any(|f| {
                let folder = f.trim_start_matches("./").trim_end_matches('/');
                path.strip_prefix(folder)
                    .is_some_and(|p| p.starts_with('/'))
            })
        };
        let all = self.files.files.keys();
        let all = all.filter_map(|p| p.strip_prefix(&start));
        let all: Vec<_> = all.filter(|p| file(p)).collect();
        let named = all.iter().filter(|p| inside(p)).count();
        named * 2 > all.len()
    }

    /// What a command checks, and how much it covers. `None` if it checks only a part, changes
    /// files or leaves some behind, or if that can't be told.
    fn checks(&self, words: &[&str], deep: usize) -> Option<(Kind, i32)> {
        let mut words = words;
        // A program that only finds another one.
        while let [first, second, rest @ ..] = words {
            words = match (*first, *second) {
                ("uv", "run") => {
                    let alone = [
                        "--frozen",
                        "--locked",
                        "--no-sync",
                        "--all-extras",
                        "--all-groups",
                        "--dev",
                        "--only-dev",
                    ];
                    let valued = ["--group", "--extra", "--only-group"];
                    let mut at = 0;
                    while let Some(word) = rest.get(at).filter(|w| w.starts_with('-')) {
                        let name = word.split('=').next().unwrap_or_default();
                        at += match () {
                            () if alone.contains(word) => 1,
                            () if valued.contains(&name) => 1 + usize::from(name == *word),
                            () => return None,
                        };
                    }
                    rest.get(at..)?
                }
                ("poetry" | "pdm" | "pipenv" | "hatch", "run") => rest,
                ("python" | "python3", "-m") => rest,
                ("npx", "--no-install" | "--no") | ("bunx", "--no-install") => rest,
                // Another program has this name where this one is not installed.
                ("npx" | "bunx", "tsc" | "biome") => return None,
                ("npx" | "bunx", _) => &words[1..],
                ("pnpm" | "yarn", "exec") => rest,
                _ => break,
            };
        }
        let (program, words) = words.split_first()?;
        let python = |p: &str| p.ends_with(".py");
        // Many projects check types in what they ship and not in their tests.
        let ships = |p: &str| python(p) && !p.split('/').any(|f| f.starts_with("test"));
        let scripts = |p: &str| {
            let ends = [
                ".js", ".jsx", ".mjs", ".ts", ".tsx", ".mts", ".vue", ".svelte",
            ];
            ends.iter().any(|e| p.ends_with(e))
        };
        let first = |name: &str| words.split_first().filter(|w| *w.0 == name).map(|w| w.1);
        match *program {
            "cargo" => {
                // Without all packages, this one leaves out those that lack the feature.
                let has = |all: &[&str]| {
                    let same = |w: &&str| all.contains(&w.split('=').next().unwrap_or_default());
                    words.iter().any(same)
                };
                let manifest = self.files.text(&within(self.folder, "Cargo.toml"));
                let many = manifest.is_some_and(|m| m.contains("[workspace]"));
                let part = has(&["--features", "-F"]) && !has(&["--workspace", "--all"]);
                rust(words).filter(|_| !(many && part))
            }
            "npm" | "pnpm" | "yarn" | "bun" => self.script(program, words, deep),
            "tsc" | "vue-tsc" => {
                let valued = ["-p", "--project"];
                let rest = known(words, &["--noEmit", "--pretty", "--skipLibCheck"], &valued)?;
                // Otherwise it writes what it compiles.
                let settings = self.files.text(&within(self.folder, "tsconfig.json"));
                let own = words.len() == rest.len()
                    && settings.is_some_and(|t| t.replace(' ', "").contains("\"noEmit\":true"));
                let good = rest.is_empty() && (own || words.contains(&"--noEmit"));
                good.then_some((Kind::ScriptTypes, 0))
            }
            "svelte-check" => {
                let rest = known(words, &["--fail-on-warnings"], &["--tsconfig"])?;
                rest.is_empty().then_some((Kind::ScriptTypes, 0))
            }
            "eslint" | "oxlint" => {
                let alone = ["--report-unused-disable-directives", "--cache"];
                let folders = known(words, &alone, &["--max-warnings", "--ext"])?;
                let ignored = || {
                    self.files
                        .text(".gitignore")?
                        .contains(".eslintcache")
                        .then_some(())
                };
                if words.contains(&"--cache") {
                    ignored()?;
                }
                self.most(&folders, scripts)
                    .then_some((Kind::ScriptLint, 0))
            }
            "prettier" => {
                let folders = known(words, &["--check", "-c"], &[])?;
                let checks = words.contains(&"--check") || words.contains(&"-c");
                (checks && folders == ["."]).then_some((Kind::ScriptLint, 0))
            }
            "biome" => {
                let rest = first("ci").or_else(|| first("check"))?;
                let folders = known(rest, &["--error-on-warnings"], &[])?;
                self.most(&folders, scripts)
                    .then_some((Kind::ScriptLint, 0))
            }
            "black" => {
                let folders = known(words, &["--check", "--diff", "-q", "--quiet"], &[])?;
                let good = words.contains(&"--check") && !folders.is_empty();
                (good && self.most(&folders, python)).then_some((Kind::PythonFormat, 0))
            }
            "ruff" => {
                let alone = [
                    "--check",
                    "--diff",
                    "--no-fix",
                    "--no-cache",
                    "-q",
                    "--quiet",
                ];
                let format = first("format");
                let rest = format.or_else(|| first("check"))?;
                let folders = known(rest, &alone, &["--output-format"])?;
                let good = format.is_none() || rest.contains(&"--check");
                let kind = match format {
                    Some(_) => Kind::PythonFormat,
                    None => Kind::PythonLint,
                };
                (good && self.most(&folders, python)).then_some((kind, 0))
            }
            "mypy" => {
                let alone = [
                    "--strict",
                    "--ignore-missing-imports",
                    "--show-error-codes",
                    "--pretty",
                    "--warn-unused-ignores",
                    "--warn-unreachable",
                ];
                let folders = known(words, &alone, &["--config-file"])?;
                let strict = i32::from(words.contains(&"--strict"));
                self.most(&folders, ships)
                    .then_some((Kind::PythonTypes, strict))
            }
            "pyright" | "basedpyright" => {
                let folders = known(words, &["--warnings"], &[])?;
                self.most(&folders, ships).then_some((Kind::PythonTypes, 0))
            }
            "pytest" => {
                let valued = [
                    "-n",
                    "-W",
                    "--tb",
                    "--durations",
                    "--color",
                    "--dist",
                    "--maxfail",
                ];
                let folders = known(words, &PYTEST, &valued)?;
                let test = |p: &str| {
                    let name = p.rsplit('/').next().unwrap_or(p);
                    python(name) && (name.starts_with("test_") || name.ends_with("_test.py"))
                };
                // Each option more is likely to need something, such as a plugin.
                let covers = -(words.len() as i32);
                self.most(&folders, test)
                    .then_some((Kind::PythonTest, covers))
            }
            "go" => {
                let vet = first("vet");
                let alone = ["-race", "-v", "-cover", "-failfast"];
                let valued = ["-count", "-timeout", "-shuffle", "-parallel", "-p"];
                let rest = known(vet.or_else(|| first("test"))?, &alone, &valued)?;
                let kind = if vet.is_some() {
                    Kind::GoVet
                } else {
                    Kind::GoTest
                };
                (rest == ["./..."]).then_some((kind, i32::from(words.contains(&"-race"))))
            }
            "golangci-lint" => {
                let rest = known(first("run")?, &["-v", "--verbose"], &["--timeout"])?;
                (rest.is_empty() || rest == ["./..."]).then_some((Kind::GoLint, 0))
            }
            _ => None,
        }
    }

    /// What a script of `package.json` checks. Each of its parts has to be a check.
    fn script(&self, program: &str, words: &[&str], deep: usize) -> Option<(Kind, i32)> {
        let name = match words {
            ["run", name] => name,
            [name] if program != "npm" && program != "bun" => name,
            _ => return None,
        };
        let manifest = self.files.text(&within(self.folder, "package.json"))?;
        let does = script_in(manifest, name)?;
        if deep == 0 || does.contains(|c: char| "$`'\"|;<>\\".contains(c)) {
            return None;
        }
        let mut found = Vec::new();
        for part in does.split("&&") {
            let words: Vec<_> = part.split_whitespace().collect();
            found.push(self.checks(&words, deep - 1)?);
        }
        let lint = found.iter().find(|f| f.0 == Kind::ScriptLint);
        let types = found.iter().find(|f| f.0 == Kind::ScriptTypes);
        lint.or(types).copied()
    }
}

/// Options of pytest that stand alone. None of them leaves a test out.
pub(crate) const PYTEST: [&str; 13] = [
    "-q",
    "-qq",
    "--quiet",
    "-v",
    "-vv",
    "--verbose",
    "-x",
    "-s",
    "-l",
    "-ra",
    "-nauto",
    "--strict-markers",
    "--strict-config",
];

fn rust(words: &[&str]) -> Option<(Kind, i32)> {
    let (name, rest) = words.split_first()?;
    let (name, rest) = match (*name, rest) {
        ("nextest", ["run", rest @ ..]) => ("nextest", rest),
        (name, rest) => (name, rest),
    };
    let split = rest.iter().position(|w| *w == "--").unwrap_or(rest.len());
    let (rest, after) = rest.split_at(split);
    let alone = [
        "--locked",
        "--offline",
        "--frozen",
        "--workspace",
        "--all",
        "--all-features",
        "--all-targets",
        "--tests",
        "--no-fail-fast",
        "--keep-going",
        "--no-deps",
        "--release",
        "--verbose",
        "-v",
        "-vv",
        "--quiet",
        "-q",
        "--check",
        "--doc",
    ];
    let valued = [
        "--features",
        "-F",
        "--exclude",
        "--profile",
        "-P",
        "--jobs",
        "-j",
        "--color",
    ];
    // A name picks some tests.
    if !known(rest, &alone, &valued)?.is_empty() {
        return None;
    }
    let after = after.get(1..).unwrap_or_default();
    let has = |all: &[&str]| {
        let same = |w: &&str| all.contains(&w.split('=').next().unwrap_or_default());
        rest.iter().any(same)
    };
    let mut covers = i32::from(has(&["--features", "-F", "--tests"]));
    for more in [
        &["--workspace", "--all"][..],
        &["--all-features"],
        &["--all-targets"],
    ] {
        covers += 4 * i32::from(has(more));
    }
    let kind = match name {
        "fmt" => {
            let checks = has(&["--check"]) || after.contains(&"--check");
            let good = checks && known(after, &["--check"], &[])?.is_empty();
            return good.then_some((Kind::RustFormat, covers));
        }
        // Clippy finds what a check finds, and more.
        "clippy" | "check" => {
            let lints = [
                "-D", "-W", "-A", "-F", "--deny", "--warn", "--allow", "--forbid",
            ];
            let joined = |w: &&&str| !["-Dwarnings", "-Fwarnings"].contains(*w);
            let after: Vec<_> = after.iter().filter(joined).copied().collect();
            if !known(&after, &[], &lints)?.is_empty() {
                return None;
            }
            covers += 2 * i32::from(words.iter().any(|w| w.contains("warnings")));
            return Some((Kind::RustLint, covers + 100 * i32::from(name == "clippy")));
        }
        "test" if has(&["--doc"]) => Kind::RustDoc,
        "test" | "nextest" => Kind::RustTest,
        _ => return None,
    };
    let after = known(after, &["--nocapture", "--no-capture"], &["--test-threads"])?;
    after.is_empty().then_some((kind, covers))
}
