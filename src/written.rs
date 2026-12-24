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
        for (folder, script) in scripts(path, text) {
            read(files, path, &folder, &script, &mut out);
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

/// The shell texts in a file, each with the folder where it starts.
fn scripts(path: &str, text: &str) -> Vec<(String, String)> {
    let name = path.rsplit('/').next().unwrap_or(path);
    if path.starts_with(".github/workflows/") {
        return workflow(text);
    }
    if name == ".gitlab-ci.yml" {
        let all: Value = serde_saphyr::from_str(text).unwrap_or_default();
        let jobs = all.as_object().into_iter().flatten();
        let scripts = jobs.filter_map(|(_, job)| job["script"].as_array());
        let join = |lines: &Vec<Value>| {
            let lines = lines.iter().filter_map(Value::as_str);
            (String::new(), lines.collect::<Vec<_>>().join("\n"))
        };
        return scripts.map(join).collect();
    }
    if name.to_ascii_lowercase().ends_with(".md") {
        return blocks(text)
            .into_iter()
            .map(|b| (String::new(), b))
            .collect();
    }
    // Make starts a shell for each line, and Just does so too.
    let lines = text.lines().filter(|l| l.starts_with([' ', '\t']));
    let lines = lines.map(|l| l.trim_start().trim_start_matches(['@', '-']));
    lines.map(|l| (String::new(), l.to_owned())).collect()
}

/// The steps of a workflow of GitHub that runs for a change, and not only for a release or by hand.
fn workflow(text: &str) -> Vec<(String, String)> {
    let all: Value = serde_saphyr::from_str(text).unwrap_or_default();
    let on = |event: &str| match &all["on"] {
        Value::String(one) => one == event,
        Value::Array(many) => many.iter().any(|e| e == event),
        Value::Object(many) => many.contains_key(event),
        _ => false,
    };
    let tags = all["on"]["push"].as_object();
    let tags = tags.is_some_and(|p| p.contains_key("tags") && !p.contains_key("branches"));
    if !on("pull_request") && !on("merge_group") && (!on("push") || tags) {
        return Vec::new();
    }
    let place = |v: &Value| {
        Some(
            v["defaults"]["run"]["working-directory"]
                .as_str()?
                .to_owned(),
        )
    };
    let mut out = Vec::new();
    for (_, job) in all["jobs"].as_object().into_iter().flatten() {
        let usual = place(job).or_else(|| place(&all)).unwrap_or_default();
        for step in job["steps"].as_array().into_iter().flatten() {
            // A step with a condition can be for one system only.
            if let Some(run) = step["run"].as_str()
                && step.get("if").is_none()
            {
                let own = step["working-directory"].as_str();
                out.push((own.unwrap_or(&usual).to_owned(), run.to_owned()));
            }
        }
    }
    out
}

/// The blocks of code in a text, and the code in its lines. Undercar's own part is no source.
fn blocks(text: &str) -> Vec<String> {
    let (before, rest) = text
        .split_once("<!-- undercar:start -->")
        .unwrap_or((text, ""));
    let after = rest.split_once("<!-- undercar:end -->").map_or("", |p| p.1);
    let mut out = Vec::new();
    for text in [before, after] {
        let mut block: Option<String> = None;
        for event in Parser::new(text) {
            match event {
                Event::Start(Tag::CodeBlock(_)) => block = Some(String::new()),
                Event::End(TagEnd::CodeBlock) => out.extend(block.take()),
                Event::Text(part) => {
                    if let Some(block) = &mut block {
                        *block += &part;
                    }
                }
                Event::Code(code) => out.push(code.into_string()),
                _ => {}
            }
        }
    }
    out
}

/// Reads the commands of one shell text. It stops where only a shell knows what runs.
fn read(files: &Snapshot, path: &str, folder: &str, script: &str, out: &mut Vec<Written>) {
    let start = folder.trim_start_matches("./").trim_end_matches('/');
    let mut folder = if start == "." { "" } else { start }.to_owned();
    if folder.contains('$') {
        return;
    }
    let script = script.replace("\\\n", " ");
    for line in script.lines().map(str::trim) {
        let line = line.trim_start_matches("$ ");
        let line = line.split(" #").next().unwrap_or_default();
        let first = line.split_whitespace().next().unwrap_or_default();
        if ["if", "for", "while", "until", "case", "function"].contains(&first) {
            return;
        }
        for command in line.split("&&") {
            let command = command.split_whitespace().collect::<Vec<_>>().join(" ");
            if command.contains(|c: char| "$`{}|;<>*?()[]&\\!".contains(c) || c.is_control())
                || command.len() > 200
            {
                // The rest of the line can depend on it.
                break;
            }
            if let Some(to) = command.strip_prefix("cd ") {
                if to.starts_with(['/', '~', '-']) || to.contains("..") {
                    return;
                }
                let to = to.trim_start_matches("./").trim_end_matches('/');
                folder = match folder.as_str() {
                    "" => to.to_owned(),
                    _ => format!("{folder}/{to}"),
                };
                continue;
            }
            let words: Vec<_> = command.split(' ').collect();
            if let Some((kind, covers)) = checks(files, &folder, &words) {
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

/// What a command checks, and how much it covers. `None` if it checks only a part, changes files
/// or leaves some behind.
fn checks(files: &Snapshot, folder: &str, words: &[&str]) -> Option<(Kind, i32)> {
    let leaves = |w: &&str| {
        let parts = [
            "coverprofile",
            "memprofile",
            "cpuprofile",
            "cov-report",
            "junit",
        ];
        ["--fix", "--write", "--watch", "-w", "--version", "--help"].contains(w)
            || parts.iter().any(|p| w.contains(p))
    };
    if words.iter().any(leaves) {
        return None;
    }
    // Variables can stand before a program.
    let given = |w: &&&str| {
        w.split_once('=')
            .is_some_and(|(name, _)| !name.starts_with('-'))
    };
    let mut words = &words[words.iter().take_while(given).count()..];
    // So can a program that only finds another one.
    while let [first, second, rest @ ..] = words {
        words = match (*first, *second) {
            ("uv" | "poetry" | "pdm" | "pipenv" | "hatch", "run") => {
                &rest[rest.iter().take_while(|w| w.starts_with('-')).count()..]
            }
            ("python" | "python3", "-m") => rest,
            ("npx" | "bunx", _) => {
                let words = &words[1..];
                &words[words.iter().take_while(|w| w.starts_with('-')).count()..]
            }
            ("pnpm" | "yarn", "exec") => rest,
            _ => break,
        };
    }
    let (program, words) = words.split_first()?;
    let has = |all: &[&str]| words.iter().any(|w| all.contains(w));
    let given = |all: &[&str]| all.iter().filter(|w| words.contains(w)).count() as i32;
    let every = || has(&["./..."]).then_some(());
    Some(match *program {
        "cargo" => return rust(words),
        "npm" | "pnpm" | "yarn" | "bun" => return script(files, folder, program, words),
        "tsc" | "vue-tsc" | "svelte-check" => (Kind::ScriptTypes, 0),
        "eslint" | "oxlint" => (Kind::ScriptLint, 0),
        "black" if has(&["--check"]) => (Kind::PythonFormat, 0),
        "ruff" if has(&["format"]) => (Kind::PythonFormat, has(&["--check"]).then_some(0)?),
        "ruff" if has(&["check"]) => (Kind::PythonLint, 0),
        "mypy" | "pyright" | "basedpyright" => (Kind::PythonTypes, 0),
        "pytest" => {
            if has(&["-k", "-m", "--ignore", "--lf"]) {
                return None;
            }
            let whole = |w: &&str| w.starts_with('-') || ["test", "tests", "."].contains(w);
            // A word can also be the value of an option before it.
            let part = |w: &&str| !whole(w) && (w.contains(['/', ':']) || w.ends_with(".py"));
            if words.iter().any(|w| part(w) || w.starts_with("--ignore=")) {
                return None;
            }
            // Each option more is likely to need something, such as a plugin or a certain machine.
            (Kind::PythonTest, -(words.len() as i32))
        }
        "go" if words.first() == Some(&"vet") => (Kind::GoVet, every().map(|()| 0)?),
        "go" if words.first() == Some(&"test") => {
            let part = ["-run", "-bench", "-fuzz", "-short"];
            if words.iter().any(|w| part.iter().any(|p| w.starts_with(p))) {
                return None;
            }
            every()?;
            (Kind::GoTest, given(&["-race"]))
        }
        "golangci-lint" if has(&["run"]) => (Kind::GoLint, 0),
        _ => return None,
    })
}

fn rust(words: &[&str]) -> Option<(Kind, i32)> {
    let (name, rest) = words.split_first()?;
    // Another compiler, and the options that only it takes.
    if name.starts_with('+') || rest.iter().any(|w| w.starts_with("-Z")) {
        return None;
    }
    let split = rest.iter().position(|w| *w == "--").unwrap_or(rest.len());
    let (rest, after) = rest.split_at(split);
    let starts = |all: &[&str]| {
        let same = |w: &&str| all.contains(&w.split('=').next().unwrap_or_default());
        rest.iter().any(same)
    };
    let part = ["-p", "--package", "--manifest-path", "--target", "--no-run"];
    let kinds = ["--lib", "--bin", "--bins", "--test", "--example", "--bench"];
    if starts(&part) || starts(&kinds) || starts(&["--benches", "--examples", "--partition"]) {
        return None;
    }
    let mut covers = 0;
    for more in [
        &["--workspace", "--all"][..],
        &["--all-features"],
        &["--all-targets"],
    ] {
        covers += 4 * i32::from(starts(more));
    }
    covers += i32::from(starts(&["--features", "-F", "--tests"]));
    covers -= i32::from(starts(&["--no-default-features"]));
    let strict = after.iter().any(|w| w.contains("warnings"));
    covers += 2 * i32::from(strict);
    let kind = match *name {
        "fmt" => {
            let checks = rest.contains(&"--check") || after.contains(&"--check");
            return checks.then_some((Kind::RustFormat, covers));
        }
        // Clippy finds what a check finds, and more.
        "clippy" => (Kind::RustLint, covers + 100),
        "check" => (Kind::RustLint, covers),
        "test" if starts(&["--doc"]) => (Kind::RustDoc, covers),
        "test" => (Kind::RustTest, covers),
        "nextest" if rest.first() == Some(&"run") => (Kind::RustTest, covers),
        _ => return None,
    };
    // A name picks some tests.
    let values = [
        "--features",
        "-F",
        "--exclude",
        "--profile",
        "-P",
        "-j",
        "--jobs",
        "--config",
    ];
    let start = usize::from(*name == "nextest");
    let mut before = "";
    for word in &rest[start.min(rest.len())..] {
        if !word.starts_with('-') && !values.contains(&before) {
            return None;
        }
        before = word;
    }
    let some = |w: &&str| w.contains("ignored") || !w.starts_with('-') && kind.0 != Kind::RustLint;
    (!after.iter().skip(1).any(some)).then_some(kind)
}

/// What a script of `package.json` checks, by the programs that it starts.
fn script(files: &Snapshot, folder: &str, program: &str, words: &[&str]) -> Option<(Kind, i32)> {
    let name = match words {
        ["run", name] => name,
        [name] if program != "npm" && program != "bun" => name,
        _ => return None,
    };
    let manifest = match folder {
        "" => "package.json".to_owned(),
        _ => format!("{folder}/package.json"),
    };
    let does = script_in(files.text(&manifest)?, name)?;
    let starts = |all: &[&str]| does.split([' ', '&', ';']).any(|w| all.contains(&w));
    if starts(&["--fix", "--write", "--watch", "-w"]) || does.contains(" test") {
        return None;
    }
    // A build also writes files.
    if starts(&["eslint", "oxlint", "biome"]) {
        Some((Kind::ScriptLint, 0))
    } else if starts(&["tsc", "vue-tsc", "svelte-check"]) && !starts(&["vite", "build"]) {
        Some((Kind::ScriptTypes, 0))
    } else {
        None
    }
}
