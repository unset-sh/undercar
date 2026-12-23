//! Existing tools that Undercar offers to agents: which fit a repository, what an agent is told
//! about each, and the files that some need. It runs only the recorders behind `undercar
//! trace`, and `undercar install tools` gets some of their programs.
use crate::{codes::Config, links::Source, snapshot::Snapshot};
use std::{collections::BTreeMap, fmt::Write, path::Path};

pub struct Tool {
    pub name: &'static str,
    /// What it is, for a person who chooses.
    pub what: &'static str,
    /// What fits this repository. `.undercar.toml` keeps it, and a person can change it there.
    fits: fn(&Snapshot) -> Vec<String>,
    /// What `AGENTS.md` says about it.
    line: fn(&[String]) -> String,
    /// A program that one of those entries needs.
    needs: fn(&str) -> Option<Need>,
    /// Whether `undercar install tools` sets it up without being given its name.
    pub usual: bool,
    /// What a person should do once it is set up.
    pub advice: fn(&Snapshot) -> Vec<String>,
    /// The instructions of an agent that uses it apart from the main one.
    agent: Option<Agent>,
}

pub struct Need {
    /// One of these is enough.
    pub programs: &'static [&'static str],
    pub install: &'static str,
}

struct Agent {
    description: &'static str,
    body: fn(&[String]) -> String,
}

/// Shows that Undercar wrote a file.
const MARK: &str = "Written by Undercar.";

pub const TOOLS: [Tool; 4] = [
    Tool {
        name: "checks",
        usual: false,
        what: "The commands that check this repository, for a hook before each push and for running single tests",
        fits: checks,
        // Told to run these at the end, agents ran every test of a package and found nothing.
        line: |_| String::new(),
        needs: |command| {
            let (programs, install): (&[&str], _) = match command {
                c if c.contains("cargo clippy") => {
                    (&["cargo-clippy"], "rustup component add clippy")
                }
                _ => return None,
            };
            Some(Need { programs, install })
        },
        advice: |files| {
            let mut all = vec!["Run each command once now. If one fails or prints old warnings, change it in .undercar.toml and try again".into()];
            let fit = PLUGINS.iter().filter(|p| nearest(files, p.1).is_some());
            all.extend(fit.map(|(plugin, _)| {
                format!("Claude Code can also show compiler errors after each edit, except in the cloud: claude plugin install {plugin}@claude-plugins-official --scope project")
            }));
            all
        },
        agent: None,
    },
    Tool {
        name: "ast-grep",
        usual: true,
        what: "Finds and rewrites code by its shape, also where it spans lines",
        fits: main_shape,
        line: |_| {
            "- **To find or change many places of the same shape,** use `ast-grep`. `undercar show ast-grep` explains how.".into()
        },
        needs: |_| {
            Some(Need {
                programs: &["ast-grep"],
                install: "undercar install tools",
            })
        },
        advice: |_| Vec::new(),
        agent: None,
    },
    Tool {
        name: "trace",
        usual: false,
        what: "Which functions a failing test really ran, the likeliest first",
        fits: |files| {
            let found = |(name, manifests): &(&str, &[&str])| {
                nearest(files, manifests).map(|_| (*name).to_owned())
            };
            let known = |l: &&(&str, &[&str])| matches!(l.0, "rust" | "python");
            LANGUAGES.iter().filter(known).filter_map(found).collect()
        },
        line: |languages| {
            let test = match languages {
                [one] if one == "python" => "pytest PATH::NAME",
                _ => "cargo test NAME",
            };
            format!(
                "- **If a test fails and its error does not show where the cause is,** run `undercar trace -- TEST COMMAND`, such as `undercar trace -- {test}`. It runs that test once and lists the functions that ran, the likeliest first."
            )
        },
        needs: |language| {
            (language == "rust").then_some(Need {
                programs: &["cargo-llvm-cov"],
                install: "rustup component add llvm-tools && undercar install tools",
            })
        },
        advice: |files| {
            let mut all = Vec::new();
            if nearest(files, &["Cargo.toml"]).is_some() {
                all.push("The first trace of a Rust test takes as long as a full build, and a second set of build files stays in target/undercar.".into());
            }
            if nearest(files, PYTHON).is_some() {
                all.push(
                    "Python tests need coverage 7.13 or newer in their own environment.".into(),
                );
            }
            all
        },
        agent: None,
    },
    Tool {
        name: "debugger",
        usual: false,
        what: "A separate agent that runs a failing test to a line and reads the values there",
        fits: |files| {
            let found = |(name, manifests): &(&str, &[&str])| {
                nearest(files, manifests).map(|_| (*name).to_owned())
            };
            LANGUAGES.iter().filter_map(found).collect()
        },
        line: |_| {
            "- **If a test fails and reading the code does not explain it,** ask the `debugger` agent why. Give it the command that fails and one question.".into()
        },
        needs: |language| {
            let (programs, install): (&[&str], _) = match language {
                "rust" => (
                    &["gdb", "lldb"],
                    "your system's package manager, package gdb or lldb",
                ),
                "go" => (
                    &["dlv"],
                    "go install github.com/go-delve/delve/cmd/dlv@latest",
                ),
                "python" => (&["python3", "python"], "python.org"),
                _ => return None,
            };
            Some(Need { programs, install })
        },
        advice: |_| Vec::new(),
        agent: Some(Agent {
            description: "Finds out why a test fails or a value is wrong, by running the program to a line and reading the values there. Use it when reading the code did not explain a failure. Give it the command that fails and one question.",
            body: |languages| {
                let mut text = include_str!("templates/debugger.txt").to_owned();
                for language in languages {
                    if let Some((_, how)) = RECIPES.iter().find(|r| r.0 == language) {
                        let _ = write!(text, "\n{how}");
                    }
                }
                text
            },
        }),
    },
];

/// Names of languages in ast-grep, and the endings of their files. Each was tried with the
/// pattern that agents are shown.
const SHAPES: [(&str, &[&str]); 15] = [
    ("python", &["py"]),
    ("rust", &["rs"]),
    ("ts", &["ts", "mts", "cts"]),
    ("tsx", &["tsx"]),
    ("js", &["js", "mjs", "cjs", "jsx"]),
    ("go", &["go"]),
    ("java", &["java"]),
    ("kotlin", &["kt"]),
    ("ruby", &["rb"]),
    ("php", &["php"]),
    ("cs", &["cs"]),
    ("swift", &["swift"]),
    ("scala", &["scala"]),
    ("c", &["c"]),
    ("cpp", &["cc", "cpp", "cxx"]),
];

/// The language of most files, if ast-grep knows it.
fn main_shape(files: &Snapshot) -> Vec<String> {
    let counts = SHAPES.map(|(name, endings)| {
        let ending = |path: &&String| {
            path.rsplit_once('.')
                .is_some_and(|p| endings.contains(&p.1))
        };
        (files.files.keys().filter(ending).count(), name)
    });
    let most = counts.iter().rev().max_by_key(|(count, _)| *count);
    let most = most.filter(|(count, _)| *count > 0);
    most.map(|(_, name)| (*name).to_owned())
        .into_iter()
        .collect()
}

/// Languages with a debugger that can run to a line and print values in one command.
const LANGUAGES: [(&str, &[&str]); 3] = [
    ("rust", &["Cargo.toml"]),
    ("python", PYTHON),
    ("go", &["go.mod"]),
];
/// Claude Code's own language plugins.
const PLUGINS: [(&str, &[&str]); 4] = [
    ("rust-analyzer-lsp", &["Cargo.toml"]),
    ("typescript-lsp", &["tsconfig.json"]),
    ("pyright-lsp", PYTHON),
    ("gopls-lsp", &["go.mod"]),
];
const PYTHON: &[&str] = &["pyproject.toml", "setup.py", "requirements.txt"];

const RECIPES: [(&str, &str); 3] = [
    (
        "rust",
        r#"## Rust

`cargo test --no-run` builds the tests and prints the path of each test program. Use whichever debugger is installed:

```sh
rust-gdb --batch -ex 'break FILE.rs:LINE' -ex 'run TEST_NAME --test-threads=1' -ex 'info args' -ex 'info locals' -ex 'bt 5' TEST_PROGRAM 2>&1 | tail -40
rust-lldb --batch -o 'breakpoint set --file FILE.rs --line LINE' -o 'run TEST_NAME --test-threads=1' -o 'frame variable' -o 'bt 5' -- TEST_PROGRAM 2>&1 | tail -40
```
"#,
    ),
    (
        "python",
        r#"## Python

```sh
printf 'a\np NAME, NAME\nc\n' | python3 -m pdb -c 'b PATH.py:LINE' -c c -m pytest -q TEST_FILE.py::TEST_NAME -s 2>&1 | head -60
```

Without pytest, put the script in place of `-m pytest ...`.
"#,
    ),
    (
        "go",
        r#"## Go

```sh
printf 'break FILE.go:LINE\ncontinue\nargs\nlocals\nstack 5\nexit\n' > /tmp/dlv.txt
dlv test ./PACKAGE --allow-non-terminal-interactive --init /tmp/dlv.txt -- -test.run '^TEST_NAME$' < /dev/null 2>&1 | tail -40
```
"#,
    ),
];

/// How to use ast-grep. Too long for `AGENTS.md`, and rarely needed.
fn shapes(languages: &[String]) -> String {
    let main = languages.first().map_or("", String::as_str);
    let pattern = match main {
        // By itself, Go could read the pattern as a conversion.
        "go" => "-l go --selector call_expression -p 'func _() { $X.Save($$$) }'",
        "php" => "-p '$X->save($$$)'",
        _ => "-p '$X.save($$$)'",
    };
    let macros = match main {
        "rust" => "It does not see into macros such as println!.\n",
        _ => "",
    };
    format!(
        "ast-grep run {pattern}\n\n\
         This finds every call of save, also where it spans lines. $X is one part and $$$ any number.\n\
         --files-with-matches gives a short answer, -r 'NEW CODE' shows a rewrite, and -U applies it.\n\
         Text search is better for names and comments. No match can also mean a wrong pattern, so try it on code that must match.\n{macros}"
    )
}

/// How an agent uses a tool. `None` if there is no such tool.
pub fn usage(files: &Snapshot, name: &str) -> Option<String> {
    let tool = find(name)?;
    let chosen = files.config.as_ref().and_then(|c| tool.chosen(c));
    let fits = tool.fits(files);
    let entries = chosen.unwrap_or(&fits);
    let mut out = format!("{name}: {}\n", tool.what);
    for line in tool.missing(entries) {
        let _ = writeln!(out, "{line}");
    }
    out += "\n";
    if name == "ast-grep" {
        return Some(out + &shapes(entries));
    }
    let _ = writeln!(out, "{}", (tool.line)(entries));
    for entry in entries {
        let _ = writeln!(out, "  {entry}");
    }
    Some(out)
}

/// The highest folder with one of these files, and that file's text.
fn nearest<'a>(files: &'a Snapshot, names: &[&str]) -> Option<(&'a str, &'a str)> {
    let paths = files.files.keys().filter_map(|path| {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        names.contains(&name).then_some((folder, path))
    });
    let depth = |folder: &str| folder.split('/').filter(|p| !p.is_empty()).count();
    let (folder, path) = paths.min_by_key(|(folder, _)| depth(folder))?;
    Some((folder, files.text(path)?))
}

/// Whether the repository already runs a program, in CI or in a file of commands.
fn runs(files: &Snapshot, program: &str) -> bool {
    const NAMES: [&str; 5] = [
        "makefile",
        "justfile",
        ".gitlab-ci.yml",
        "agents.md",
        "contributing.md",
    ];
    let named = |path: &&String| {
        let name = path.rsplit('/').next().unwrap_or(path);
        path.starts_with(".github/workflows/")
            || NAMES.contains(&name.to_ascii_lowercase().as_str())
    };
    let mut paths = files.files.keys().filter(named);
    paths.any(|path| files.text(path).is_some_and(|t| t.contains(program)))
}

/// Whether most of the code is JavaScript or TypeScript. Elsewhere `npm test` covers a side part,
/// and an agent would take it for the test of its change.
fn mainly_javascript(files: &Snapshot) -> bool {
    let (mut own, mut other) = (0, 0);
    for path in files.files.keys() {
        match path.rsplit_once('.').map_or("", |p| p.1) {
            "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "cts" | "vue" | "svelte" => {
                own += 1;
            }
            "rs" | "py" | "go" | "java" | "kt" | "rb" | "php" | "cs" | "c" | "cc" | "cpp"
            | "swift" | "ex" | "scala" => other += 1,
            _ => {}
        }
    }
    own >= other
}

/// The commands that check a change, as far as the manifests give them away.
pub(crate) fn checks(files: &Snapshot) -> Vec<String> {
    let mut all = Vec::new();
    let mut add = |folder: &str, command: String| {
        all.push(match folder {
            "" => command,
            _ => format!("(cd {folder} && {command})"),
        });
    };
    let path = |folder: &str, name: &str| match folder {
        "" => name.to_owned(),
        _ => format!("{folder}/{name}"),
    };
    let there = |folder: &str, name: &str| files.files.contains_key(&path(folder, name));
    if let Some((folder, manifest)) = nearest(files, &["Cargo.toml"]) {
        let many =
            manifest.lines().any(|l| l.trim() == "[workspace]") && manifest.contains("members");
        let all = if many { " --workspace" } else { "" };
        // Where nobody runs Clippy, it reports hundreds of old warnings. Benchmarks may need a
        // nightly compiler, so a plain check leaves them out.
        let (lint, targets) = match runs(files, "clippy") {
            true => ("clippy", "--all-targets"),
            false => ("check", "--tests"),
        };
        let test = if many { " -p PACKAGE" } else { "" };
        add(folder, format!("cargo {lint}{all} {targets}"));
        add(folder, format!("cargo test{test}"));
    }
    if let Some((folder, manifest)) = nearest(files, &["package.json"]) {
        let has = |name: &str| there(folder, name);
        let run = match () {
            () if has("pnpm-lock.yaml") => "pnpm exec",
            () if has("yarn.lock") => "yarn",
            () if has("bun.lock") => "bunx --no-install",
            () => "npx --no-install",
        };
        let manifest: serde_json::Value = serde_json::from_str(manifest).unwrap_or_default();
        let uses = |name: &str| {
            let lists = ["dependencies", "devDependencies"];
            lists.iter().any(|list| manifest[list].get(name).is_some())
        };
        if has("tsconfig.json") && uses("typescript") {
            add(folder, format!("{run} tsc --noEmit"));
        }
        if uses("vitest") {
            add(folder, format!("{run} vitest related --run FILES"));
        } else if uses("jest") {
            add(folder, format!("{run} jest --findRelatedTests FILES"));
        } else if let Some(test) = manifest["scripts"]["test"].as_str()
            // What `npm init` writes always fails.
            && !test.contains("no test specified")
            && mainly_javascript(files)
        {
            add(folder, "npm test".into());
        }
    }
    if let Some((folder, _)) = nearest(files, PYTHON) {
        let run = match () {
            () if there(folder, "uv.lock") => "uv run ",
            () if there(folder, "poetry.lock") => "poetry run ",
            () => "",
        };
        let settings = [
            "pyproject.toml",
            "requirements.txt",
            "requirements-dev.txt",
            "setup.cfg",
            "tox.ini",
        ];
        let settings = settings
            .iter()
            .filter_map(|name| files.text(&path(folder, name)));
        let settings: String = settings.collect::<Vec<_>>().join("\n");
        let uses = |word: &str, own: &str| settings.contains(word) || there(folder, own);
        if uses("ruff", "ruff.toml") {
            add(folder, format!("{run}ruff check"));
        }
        if uses("mypy", "mypy.ini") {
            // It takes its files from the settings, if they name any.
            let named = settings.lines().any(|l| l.starts_with("files"));
            add(
                folder,
                format!("{run}mypy{}", if named { "" } else { " ." }),
            );
        } else if uses("pyright", "pyrightconfig.json") {
            add(folder, format!("{run}pyright"));
        }
        if uses("pytest", "pytest.ini") {
            add(folder, format!("{run}pytest -q"));
        }
    }
    if let Some((folder, _)) = nearest(files, &["go.mod"]) {
        add(folder, "go vet ./...".into());
        // Go itself skips the packages that a change does not reach.
        add(folder, "go test ./...".into());
    }
    all
}

impl Tool {
    /// What a repository uses of this tool, if it is set up.
    pub fn chosen<'a>(&self, config: &'a Config) -> Option<&'a [String]> {
        config.tools.get(self.name).map(Vec::as_slice)
    }

    pub fn fits(&self, files: &Snapshot) -> Vec<String> {
        (self.fits)(files)
    }

    /// The programs that are not on this machine, each with how to install it.
    pub fn missing(&self, entries: &[String]) -> Vec<String> {
        let needs = entries.iter().filter_map(|e| (self.needs)(e));
        let absent = needs.filter(|n| !n.programs.iter().any(|p| on_path(p)));
        absent
            .map(|n| {
                format!(
                    "{} is not installed. Get it with: {}",
                    n.programs.join(" or "),
                    n.install
                )
            })
            .collect()
    }

    /// The path and text of each file that a client needs for this tool.
    pub fn files(&self, entries: &[String]) -> Vec<(&'static str, String, String)> {
        let Some(agent) = &self.agent else {
            return Vec::new();
        };
        let (name, about) = (self.name, agent.description);
        let body = (agent.body)(entries);
        // The body is a literal string in TOML, so it must not hold three single quotes.
        vec![
            (
                "claude",
                format!(".claude/agents/{name}.md"),
                format!(
                    "---\nname: {name}\ndescription: {about}\ntools: Bash, Read, Grep, Glob\n---\n<!-- {MARK} -->\n\n{body}"
                ),
            ),
            (
                "codex",
                format!(".codex/agents/{name}.toml"),
                format!(
                    "# {MARK}\nname = \"{name}\"\ndescription = \"{about}\"\ndeveloper_instructions = '''\n{body}'''\n"
                ),
            ),
        ]
    }
}

pub fn is_ours(text: &str) -> bool {
    text.contains(MARK)
}

pub fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

/// The lines for `AGENTS.md`, one per tool that is set up.
pub fn lines(config: &Config) -> String {
    let set = TOOLS.iter().filter_map(|t| Some((t, t.chosen(config)?)));
    let all = set.map(|(t, entries)| (t.line)(entries));
    all.filter(|l| !l.is_empty()).map(|l| l + "\n").collect()
}

pub fn on_path(program: &str) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|p| is_program(&p.join(program)))
}

fn is_program(path: &Path) -> bool {
    path.is_file() || path.with_extension("exe").is_file()
}

/// Puts the chosen tools into the text of `.undercar.toml`, and leaves the rest of it alone.
pub fn write(raw: &str, tools: &BTreeMap<String, Vec<String>>) -> String {
    // Valid JSON strings are valid TOML strings.
    let line = |(name, entries)| format!("{name} = {}\n", serde_json::json!(entries));
    section(
        raw,
        "# Existing tools that agents use here. Change it, then run `undercar upgrade`.\n[tools]\n",
        &tools.iter().map(line).collect::<String>(),
    )
}

/// Replaces one section of `.undercar.toml`, or takes it out if the body is empty. The head is
/// a line of comment and the name.
pub fn section(raw: &str, head: &str, body: &str) -> String {
    let mut lines = head.lines();
    let (about, name) = (lines.next(), lines.next().unwrap_or_default());
    let mut kept = Vec::new();
    let mut inside = false;
    for line in raw.lines() {
        if line.trim_start().starts_with('[') {
            inside = line.trim() == name;
        }
        if !inside && Some(line) != about {
            kept.push(line);
        }
    }
    let mut text = kept.join("\n").trim_end().to_owned() + "\n";
    if !body.is_empty() {
        let _ = write!(text, "\n{head}{body}");
    }
    text
}

/// Lists what fits, what is set up, and what is missing on this machine.
pub fn list(files: &Snapshot, config: &Config) -> String {
    let mut out = String::new();
    let mut open = Vec::new();
    for tool in &TOOLS {
        let chosen = tool.chosen(config);
        let fits = tool.fits(files);
        let entries = chosen.unwrap_or(&fits);
        let state = match (chosen, fits.is_empty()) {
            (Some(_), _) => "set up",
            (None, true) => "does not fit",
            (None, false) => {
                open.push(tool.name);
                "fits"
            }
        };
        let _ = writeln!(out, "{} ({state}): {}", tool.name, tool.what);
        for entry in entries {
            let _ = writeln!(out, "  {entry}");
        }
        for line in tool.missing(entries) {
            let _ = writeln!(out, "  {line}");
        }
    }
    if !open.is_empty() {
        let _ = writeln!(
            out,
            "undercar install tools NAME sets one up, such as {}",
            open[0]
        );
    }
    out
}
