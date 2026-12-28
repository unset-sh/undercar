//! Existing tools that Undercar offers to agents: which fit a repository, what an agent is told
//! about each. It runs none of them, and `undercar install tools` gets some of their programs.
use crate::{
    codes::Config,
    links::Source,
    snapshot::Snapshot,
    written::{self, Kind, Written},
};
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
    /// What a person should do once it is set up.
    pub advice: fn(&Snapshot) -> Vec<String>,
    /// The entry for a tool that only a person can choose, because nothing here has to name it.
    pub asked: Option<&'static str>,
}

pub struct Need {
    /// One of these is enough.
    pub programs: &'static [&'static str],
    pub install: &'static str,
}

pub const TOOLS: [Tool; 7] = [
    Tool {
        name: "checks",
        what: "Compiler errors, lints and tests, once before an agent finishes",
        fits: |files| whole(files).into_iter().map(|c| c.command).collect(),
        line: |all| {
            let all: Vec<_> = all.iter().map(|c| format!("`{c}`")).collect();
            let capitals = all
                .iter()
                .any(|c| c.contains("PACKAGE") || c.contains("FILES"));
            let names = match capitals {
                true => " Put what you changed in place of the capitals.",
                false => "",
            };
            format!(
                "- **When the change is complete,** run {} once, unless this repository names other commands.{names}",
                all.join(", ")
            )
        },
        needs: |command| {
            let (programs, install): (&[&str], _) = match command {
                c if c.contains("cargo clippy") => {
                    (&["cargo-clippy"], "rustup component add clippy")
                }
                c if c.contains("cargo nextest") => {
                    (&["cargo-nextest"], "cargo install --locked cargo-nextest")
                }
                _ => return None,
            };
            Some(Need { programs, install })
        },
        advice: |files| {
            let mut all = Vec::new();
            let guesses = whole(files).into_iter().filter(|c| c.path.is_none());
            let guesses: Vec<_> = guesses.map(|c| c.command).collect();
            if !guesses.is_empty() {
                all.push(format!(
                    "No file here gives these commands, so they are guesses: {}.",
                    guesses.join(", ")
                ));
            }
            all.push("Run each command once now. If one fails or prints old warnings, change it in .undercar.toml and run undercar upgrade. An agent could not tell those from its own mistakes.".into());
            let fit = PLUGINS.iter().filter(|p| nearest(files, p.1).is_some());
            all.extend(fit.map(|(plugin, _)| {
                format!("Claude Code can also show compiler errors after each edit, except in the cloud: claude plugin install {plugin}@claude-plugins-official --scope project")
            }));
            all
        },
        asked: None,
    },
    Tool {
        name: "ast-grep",
        what: "Finds and rewrites code by its shape, also where it spans lines",
        fits: main_shape,
        line: |languages| {
            let main = languages.first().map_or("", String::as_str);
            let pattern = match main {
                // By itself, Go could read the pattern as a conversion.
                "go" => "-l go --selector call_expression -p 'func _() { $X.Save($$$) }'",
                "php" => "-p '$X->save($$$)'",
                _ => "-p '$X.save($$$)'",
            };
            let macros = match main {
                "rust" => " It does not see into macros such as `println!`.",
                _ => "",
            };
            format!(
                "- **To find or change code by its shape,** such as calls or error handlers that span lines, run `ast-grep run {pattern}`. `$X` is one part and `$$$` any number. Add `--files-with-matches` for a short answer, `-r 'NEW CODE'` to see a rewrite, and `-U` to apply it. Text search is better for names and comments. No match can also mean a wrong pattern, so try it on code that must match.{macros}"
            )
        },
        needs: |_| {
            Some(Need {
                programs: &["ast-grep"],
                install: "undercar install tools",
            })
        },
        advice: |_| Vec::new(),
        asked: None,
    },
    Tool {
        name: "jscpd",
        what: "Finds code that a change repeats instead of using what is there",
        fits: |files| {
            let own = files.files.keys().find(|p| p.ends_with(".jscpd.json"));
            own.cloned().into_iter().collect()
        },
        line: |entries| {
            // Its own settings say what to leave out, and an option would replace them.
            let leaves = match entries.iter().any(|e| e.ends_with(".json")) {
                true => "",
                false => " --ignore '**/*.md,**/tests/**'",
            };
            format!(
                "- **Before you finish a change that adds functions,** run `jscpd --similarity=0.8 --baseline-from-ref BRANCH --new-only{leaves} .` with the main branch in place of the capitals. It lists code that you repeat. Use what is there where both have to change together, and leave the others as they are."
            )
        },
        needs: |_| {
            Some(Need {
                programs: &["jscpd"],
                install: "npm install -g jscpd@5",
            })
        },
        advice: |_| Vec::new(),
        asked: Some("jscpd"),
    },
    Tool {
        name: "context7",
        what: "Gives the documentation of a library in the version that you use",
        fits: |files| connected(files, "context7"),
        line: |_| {
            "- **Before you write code against a library that you are not sure of,** ask Context7 for its documentation, in the version that the lock file here names. Ask it also before you write by hand what a library here may already do. The question goes to its server, so put nothing private into it.".into()
        },
        needs: |_| None,
        advice: |files| server(files, "context7", "npx ctx7 setup"),
        asked: Some("asked"),
    },
    Tool {
        name: "serena",
        what: "Finds each use of a function with the language's own server",
        fits: |files| connected(files, "serena"),
        line: |_| {
            "- **Before you rename, move or delete a function,** ask Serena who uses it. Then search the text for its name too, because its use in templates, settings and other languages stays unseen.".into()
        },
        needs: |_| None,
        advice: |files| {
            server(
                files,
                "serena",
                "uv tool install -p 3.13 serena-agent, then serena init",
            )
        },
        asked: Some("asked"),
    },
    Tool {
        name: "graphify",
        what: "A map of the code and its documents that agents can ask",
        fits: |files| connected(files, "graphify"),
        line: |_| {
            "- **To see how parts of the code are connected,** run `graphify query \"QUESTION\"` or `graphify path \"A\" \"B\"`, after `graphify update .` if the code changed. A link that it does not know proves nothing, so never delete code because Graphify names no user.".into()
        },
        needs: |_| {
            Some(Need {
                programs: &["graphify"],
                install: "uv tool install graphifyy, then graphify install",
            })
        },
        advice: |_| {
            vec!["Graphify writes to graphify-out/, which belongs in .gitignore. It sends documents and pictures to a model, unless you build the map with graphify extract . --code-only.".into()]
        },
        asked: Some("asked"),
    },
    Tool {
        name: "codegraph",
        what: "A map of functions and calls",
        fits: |files| connected(files, "codegraph"),
        line: |_| {
            "- **To see what a change of a function reaches,** run `codegraph sync` and then `codegraph impact NAME`, or `codegraph callers NAME` for the direct ones. A link that it does not know proves nothing, so never delete code because CodeGraph names no user.".into()
        },
        needs: |_| {
            Some(Need {
                programs: &["codegraph"],
                install: "npm install -g @colbymchenry/codegraph, then codegraph init",
            })
        },
        advice: |_| {
            vec!["CodeGraph reports how it is used, until you run codegraph telemetry off.".into()]
        },
        asked: Some("asked"),
    },
];

/// Files in which a project names the servers that its agents ask.
const SERVERS: [&str; 6] = [
    ".mcp.json",
    ".cursor/mcp.json",
    ".vscode/mcp.json",
    ".codex/config.toml",
    ".gemini/settings.json",
    "opencode.json",
];

/// JSON as editors read it, with comments and with a comma after the last item.
fn loose_json(text: &str) -> Option<serde_json::Value> {
    let without = |pattern: &str, text: &str| {
        let words = r#""(?:\\.|[^"\\])*""#;
        let pattern = regex::Regex::new(&format!("({words})|{pattern}")).ok()?;
        Some(pattern.replace_all(text, "$1$tail").into_owned())
    };
    let text = without(
        r"//[^\n]*(?P<tail>)|/\*[\s\S]*?\*/",
        text.trim_start_matches('\u{feff}'),
    )?;
    serde_json::from_str(&without(r",(?P<tail>\s*[}\]])", &text)?).ok()
}

/// The files here that set up a server with this word in its name or its command.
fn connected(files: &Snapshot, name: &str) -> Vec<String> {
    let names = |path: &&&str| {
        let text = files.text(path).unwrap_or_default();
        if path.ends_with(".toml") {
            let doc = text.parse::<toml_edit::DocumentMut>().ok();
            let all = doc
                .as_ref()
                .and_then(|d| d.get("mcp_servers")?.as_table_like());
            return all.is_some_and(|all| {
                all.iter().any(|(key, item)| {
                    let off = item.get("enabled").and_then(|e| e.as_bool()) == Some(false);
                    key.to_ascii_lowercase().contains(name) && !off
                })
            });
        }
        let doc = loose_json(text).unwrap_or_default();
        let lists = ["mcpServers", "servers", "mcp"].map(|key| doc.get(key));
        let all = lists.into_iter().flatten().filter_map(|l| l.as_object());
        all.flatten().any(|(key, server)| {
            let is =
                |key: &str, value: bool| server.get(key).and_then(|v| v.as_bool()) == Some(value);
            let runs = ["command", "url"].map(|k| server.get(k));
            let args = server.get("args").and_then(|a| a.as_array());
            // A path among them is a folder that the server looks at.
            let args = args.into_iter().flatten();
            let args = args.filter(|a| {
                a.as_str()
                    .is_some_and(|a| !a.starts_with(['/', '~', '.', '$']))
            });
            let runs = runs.into_iter().flatten().chain(args);
            let named = std::iter::once(key.clone()).chain(runs.map(|v| v.to_string()));
            let named = named
                .map(|n| n.to_ascii_lowercase())
                .any(|n| n.contains(name));
            named && !is("disabled", true) && !is("enabled", false)
        })
    };
    let all = SERVERS.iter().filter(names);
    all.map(|p| (*p).to_owned()).collect()
}

/// What a person has to do if no file here names a server.
fn server(files: &Snapshot, name: &str, install: &str) -> Vec<String> {
    match connected(files, name).is_empty() {
        true => vec![format!(
            "No file here names {name}, so each person sets it up: {install}"
        )],
        false => Vec::new(),
    }
}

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

/// Claude Code's own language plugins.
const PLUGINS: [(&str, &[&str]); 4] = [
    ("rust-analyzer-lsp", &["Cargo.toml"]),
    ("typescript-lsp", &["tsconfig.json"]),
    ("pyright-lsp", PYTHON),
    ("gopls-lsp", &["go.mod"]),
];
const PYTHON: &[&str] = &["pyproject.toml", "setup.py", "requirements.txt"];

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

/// Whether a manifest of npm names a package.
pub(crate) fn uses(manifest: &str, name: &str) -> bool {
    let manifest: serde_json::Value = serde_json::from_str(manifest).unwrap_or_default();
    let lists = ["dependencies", "devDependencies"];
    lists.iter().any(|list| manifest[list].get(name).is_some())
}

/// What a script in a manifest of npm does.
pub(crate) fn script_in(manifest: &str, name: &str) -> Option<String> {
    let manifest: serde_json::Value = serde_json::from_str(manifest).ok()?;
    Some(manifest["scripts"][name].as_str()?.to_owned())
}

/// Whether a script only says that there is nothing to run here, as the one that `npm init` writes.
fn always_fails(does: &str) -> bool {
    let ends = does.trim_end().ends_with("exit 1");
    does.contains("no test specified") || does.trim_start().starts_with("echo ") && ends
}

/// The part of a script that runs a program in the folder of its manifest, with the words after
/// the program's name.
pub(crate) struct Run<'a> {
    pub words: Vec<&'a str>,
    /// Nothing runs before or after it, so more words at the end of the script reach it.
    pub alone: bool,
    /// The script sets variables for it.
    pub sets: bool,
}

pub(crate) fn run<'a>(does: &'a str, program: &[&str]) -> Option<Run<'a>> {
    let parts: Vec<_> = does.split(['&', '|', ';']).map(str::trim).collect();
    for part in &parts {
        let mut words: Vec<_> = part.split_whitespace().collect();
        if words.first() == Some(&"cd") {
            return None;
        }
        let before = |w: &&&str| w.contains('=') || ["cross-env", "npx", "bunx"].contains(*w);
        let count = words.iter().take_while(before).count();
        let sets = words[..count].iter().any(|w| w.contains('='));
        words.drain(..count);
        // Bun also takes options before the word `test`.
        if words.first() == program.first() {
            let end = words.iter().skip(1).position(|w| !w.starts_with('-'));
            if let (Some(end), Some(name)) = (end, program.get(1))
                && words[end + 1] == *name
            {
                words.remove(end + 1);
            } else if program.len() > 1 {
                continue;
            }
            words.remove(0);
            let here = !words.iter().any(|w| w.split('=').next() == Some("--cwd"));
            let alone = parts.len() == 1;
            return here.then_some(Run { words, alone, sets });
        }
    }
    None
}

/// Whether a script starts something with a program in its own folder, such as a file that then
/// runs the tests.
pub(crate) fn starts_here(does: &str, program: &str) -> bool {
    let mut words = does.split([' ', '&', '|', ';']);
    let leaves = |w: &str| w == "cd" || w.starts_with("--cwd") || w == "vitest";
    does.split([' ', '&', '|', ';']).any(|w| w == program) && !words.any(leaves)
}

/// The command for one of the scripts in the manifest at the root, and what the script does.
fn script(files: &Snapshot, name: &str) -> Option<(String, String)> {
    let does = script_in(files.text("package.json")?, name)?;
    let has = |name: &str| files.files.contains_key(name);
    let program = match () {
        () if has("pnpm-lock.yaml") => "pnpm",
        () if has("yarn.lock") => "yarn",
        () if has("bun.lock") || has("bun.lockb") => "bun",
        () => "npm",
    };
    Some((format!("{program} run {name}"), does))
}

/// What a person runs once after Undercar wrote files, so that the repository's own check of the
/// format accepts them.
pub fn format(files: &Snapshot) -> Option<String> {
    let (command, _) = script(files, "format").or_else(|| script(files, "fmt"))?;
    Some(format!(
        "Run {command} once, because a check of the format may cover these files too."
    ))
}

/// Whether a script starts a program that runs tests. A folder can be called `tests` too, and a
/// script such as `test:types` may only check types, so `script` gives what another one does.
fn runs_tests(does: &str, script: &dyn Fn(&str) -> Option<String>, deep: usize) -> bool {
    does.split(['&', '|', ';']).any(|part| {
        // Variables can stand before a program.
        let mut words = part
            .split_whitespace()
            .skip_while(|w| w.contains('=') || *w == "cross-env");
        let mut first = words.next();
        if matches!(first, Some("npx" | "bunx")) {
            first = words.find(|w| !w.starts_with('-'));
        }
        let first = first.unwrap_or_default();
        match first {
            "vitest" | "jest" => return true,
            "node" => return words.any(|w| w == "--test"),
            "turbo" | "nx" => return words.any(|w| w == "test"),
            "bun" | "npm" | "pnpm" | "yarn" | "deno" => {}
            _ => return false,
        }
        // The name of the script comes after options, some of which have a value.
        while let Some(word) = words.next() {
            match word {
                "--filter" | "-F" | "--cwd" | "-C" | "--dir" | "--workspace" => {
                    words.next();
                }
                "run" | "exec" => {}
                _ if word.starts_with('-') => {}
                "test" | "vitest" | "jest" => return true,
                _ => {
                    let other = script(word).filter(|_| deep > 0);
                    return other.is_some_and(|does| runs_tests(&does, script, deep - 1));
                }
            }
        }
        false
    })
}

/// A command for agents, and the file that gives it. Without one it is a guess.
pub(crate) struct Check {
    pub command: String,
    pub path: Option<String>,
}

/// The commands for a complete change: as this repository writes them, or else a guess. If
/// JavaScript has a script for all of that here, it replaces the guesses about JavaScript.
pub(crate) fn whole(files: &Snapshot) -> Vec<Check> {
    let other = |name: &str| script_in(files.text("package.json")?, name);
    let script = script(files, "check").filter(|(_, does)| runs_tests(does, &other, 5));
    guesses(
        files,
        script.map(|(command, _)| command),
        &written::commands(files),
    )
}

/// The commands that check a change, as far as the manifests give them away.
pub(crate) fn checks(files: &Snapshot) -> Vec<String> {
    let all = guesses(files, None, &[]).into_iter();
    all.map(|c| c.command).collect()
}

/// The same command for the packages that an agent changed.
fn of_package(command: &str) -> String {
    let mut words: Vec<_> = command.split(' ').collect();
    // Not every package knows a feature.
    let picks = |w: &&str| ["--features", "-F"].contains(&w.split('=').next().unwrap_or_default());
    if words.iter().any(picks) {
        return command.to_owned();
    }
    while let Some(at) = words.iter().position(|w| *w == "--exclude") {
        words.drain(at..words.len().min(at + 2));
    }
    words.retain(|w| !["--workspace", "--all"].contains(w) && !w.starts_with("--exclude="));
    let end = words.iter().position(|w| *w == "--").unwrap_or(words.len());
    words.splice(end..end, ["-p", "PACKAGE"]);
    words.join(" ")
}

fn guesses(files: &Snapshot, javascript: Option<String>, written: &[Written]) -> Vec<Check> {
    let mut all = Vec::new();
    let mut put = |folder: &str, command: String, path: Option<String>| {
        let command = match folder {
            "" => command,
            _ => format!("(cd {folder} && {command})"),
        };
        all.push(Check { command, path });
    };
    let known = |folder: &str, kind: Kind| {
        let found = written::best(written, kind, folder)?;
        Some((found.command.clone(), Some(found.path.clone())))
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
        if let Some((command, path)) = known(folder, Kind::RustFormat) {
            put(folder, command, path);
        }
        // Where nobody runs Clippy, it reports hundreds of old warnings. Benchmarks may need a
        // nightly compiler, so a plain check leaves them out.
        let (lint, targets) = match runs(files, "clippy") {
            true => ("clippy", "--all-targets"),
            false => ("check", "--tests"),
        };
        let guess = (format!("cargo {lint}{all} {targets}"), None);
        // A plain check is not the lint that this repository runs somewhere else.
        let own = known(folder, Kind::RustLint).filter(|(c, _)| {
            // Without any option it says less than the guess.
            c.starts_with(&format!("cargo {lint} --"))
        });
        let (command, path) = own.unwrap_or(guess);
        put(folder, command, path);
        let guess = ("cargo test".to_owned(), None);
        let (command, path) = known(folder, Kind::RustTest).unwrap_or(guess);
        let nextest = command.contains("nextest");
        let command = if many { of_package(&command) } else { command };
        put(folder, command, path);
        if let Some((command, path)) = known(folder, Kind::RustDoc).filter(|_| nextest) {
            put(folder, command, path);
        }
    }
    if let Some(command) = javascript {
        put("", command, Some("package.json".to_owned()));
    } else if let Some((folder, manifest)) = nearest(files, &["package.json"]) {
        let has = |name: &str| there(folder, name);
        let run = match () {
            () if has("pnpm-lock.yaml") => "pnpm exec",
            () if has("yarn.lock") => "yarn",
            () if has("bun.lock") || has("bun.lockb") => "bunx --no-install",
            () => "npx --no-install",
        };
        let uses = |name: &str| uses(manifest, name);
        let manifest: serde_json::Value = serde_json::from_str(manifest).unwrap_or_default();
        if let Some((command, path)) = known(folder, Kind::ScriptLint) {
            put(folder, command, path);
        }
        if let Some((command, path)) = known(folder, Kind::ScriptTypes) {
            put(folder, command, path);
        } else if has("tsconfig.json") && uses("typescript") {
            put(folder, format!("{run} tsc --noEmit"), None);
        }
        if uses("vitest") {
            put(folder, format!("{run} vitest related --run FILES"), None);
        } else if uses("jest") {
            put(folder, format!("{run} jest --findRelatedTests FILES"), None);
        } else if let Some(test) = manifest["scripts"]["test"].as_str()
            && !always_fails(test)
            && mainly_javascript(files)
        {
            // `bun test` would start Bun's own tests instead of the script.
            let bun = has("bun.lock") || has("bun.lockb");
            let command = if bun { "bun run test" } else { "npm test" };
            put(folder, command.into(), None);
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
        if let Some((command, path)) = known(folder, Kind::PythonFormat) {
            put(folder, command, path);
        }
        if let Some((command, path)) = known(folder, Kind::PythonLint) {
            put(folder, command, path);
        } else if uses("ruff", "ruff.toml") {
            put(folder, format!("{run}ruff check"), None);
        }
        if let Some((command, path)) = known(folder, Kind::PythonTypes) {
            put(folder, command, path);
        } else if uses("mypy", "mypy.ini") {
            // It takes its files from the settings, if they name any.
            let named = settings.lines().any(|l| l.starts_with("files"));
            let all = if named { "" } else { " ." };
            put(folder, format!("{run}mypy{all}"), None);
        } else if uses("pyright", "pyrightconfig.json") {
            put(folder, format!("{run}pyright"), None);
        }
        if let Some((command, path)) = known(folder, Kind::PythonTest) {
            put(folder, command, path);
        } else if uses("pytest", "pytest.ini") {
            put(folder, format!("{run}pytest -q"), None);
        }
    }
    if let Some((folder, _)) = nearest(files, &["go.mod"]) {
        let guess = |command: &str| (command.to_owned(), None);
        // This one also runs `go vet`, unless its settings say otherwise.
        let lint = known(folder, Kind::GoLint).or_else(|| known(folder, Kind::GoVet));
        let (command, path) = lint.unwrap_or_else(|| guess("go vet ./..."));
        put(folder, command, path);
        // Go itself skips the packages that a change does not reach.
        let test = known(folder, Kind::GoTest).unwrap_or_else(|| guess("go test ./..."));
        put(folder, test.0, test.1);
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
}

pub fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

/// The lines for `AGENTS.md`, one per tool that is set up.
pub fn lines(config: &Config) -> String {
    let set = TOOLS.iter().filter_map(|t| Some((t, t.chosen(config)?)));
    set.map(|(t, entries)| (t.line)(entries) + "\n").collect()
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
        "# What agents are told about existing tools. Change it, then run `undercar upgrade`.\n[tools]\n",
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
            (None, true) if tool.asked.is_some() => "only if you name it",
            (None, true) => "does not fit",
            (None, false) => {
                open.push(tool.name);
                "fits"
            }
        };
        let _ = writeln!(out, "{} ({state}): {}", tool.name, tool.what);
        // Which file gives a command, so that a person can compare them.
        let places = match tool.name {
            "checks" if chosen.is_none() => whole(files),
            _ => Vec::new(),
        };
        for entry in entries {
            let place = places.iter().find(|c| c.command == *entry);
            let place = place.and_then(|c| c.path.as_deref());
            let place = place.map_or(String::new(), |p| format!("   [as in {p}]"));
            let _ = writeln!(out, "  {entry}{place}");
        }
        for line in tool.missing(entries) {
            let _ = writeln!(out, "  {line}");
        }
    }
    if !open.is_empty() {
        let _ = writeln!(
            out,
            "\nundercar tools {} sets that up, after showing the changes",
            open.join(" ")
        );
    }
    out
}
