//! The tests that belong to a file or function, the closest first: tests that a note names with it,
//! tests that ran it, tests that changed with it, and tests that import and use it.
use crate::{
    codes::Code,
    graph::{Parsed, family, imports, is_from, read},
    header::Header,
    history,
    links::{Index, Link, Origin, Source},
    others,
    report::{Role, count, role},
    reports::{self, Place, some},
    snapshot::Snapshot,
    symbols::{Symbol, is_test, names},
    tools,
    written::PYTEST,
};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const SHOWN: usize = 3;

/// Why a test file belongs to a place. Each reason is a link of its own.
#[derive(Default)]
pub struct Reasons {
    /// Names of the tests that ran it, and whether the code is still the same.
    pub ran: BTreeSet<String>,
    pub outdated: bool,
    /// Notes that name both.
    pub notes: BTreeSet<String>,
    /// How many of them name so few tests that they say which one is close.
    close: usize,
    /// How often it uses something from there. `None` if it does not import it.
    pub uses: Option<usize>,
    /// How often both changed in one commit.
    pub changed: usize,
    named: bool,
    /// It has the name of the file and lies in the same folder, such as `a.test.ts` next to `a.ts`.
    pub beside: bool,
    /// A note about this place says that it guards it.
    guards: bool,
}

/// The test files of a place, the closest first. `into` are the links that lead there.
pub fn tests(
    files: &Snapshot,
    index: &Index,
    place: &Place,
    into: &[&Link],
) -> Vec<(String, Reasons)> {
    let mut all: BTreeMap<String, Reasons> = BTreeMap::new();
    let text = files.text(place.path).unwrap_or_default();
    if is_test(place.path) {
        return Vec::new();
    }
    // It says nothing about one function in the file.
    if place.lines.is_none() && place.name.is_none() {
        for test in beside(files, place.path) {
            all.entry(test.to_owned()).or_default().beside = true;
        }
    }
    if names(place.path, "").is_none() {
        return all.into_iter().collect();
    }
    if files.worktree {
        for (test, path, line, current) in reports::tests(files) {
            // Loading a file runs the line with `def`, which is no call.
            let first = place.name.and(place.lines).map(|(a, _)| a);
            if path == place.path && place.holds(line) && Some(line) != first {
                let (file, name) = test.split_once('#').unwrap_or((&test, ""));
                let reasons = all.entry(file.to_owned()).or_default();
                reasons.ran.insert(name.to_owned());
                reasons.outdated |= !current;
            }
        }
    }
    // A history that cannot be read is reported with the facts.
    for (path, times) in history::tests(files, place.path, place.name).unwrap_or_default() {
        all.entry(path).or_default().changed = times;
    }
    for link in into {
        let note = files.text(&link.from).and_then(|t| Header::parse(t).ok());
        let Some((note, _)) = note else { continue };
        let named = || index.from(&link.from).filter(|l| is_test(&l.to));
        // A rule about the whole repository names many files and many tests.
        let few = named().map(|l| &l.to).collect::<BTreeSet<_>>().len() <= SHOWN;
        for other in named() {
            let reasons = all.entry(other.to.clone()).or_default();
            let new = reasons.notes.insert(note.code.clone());
            reasons.close += usize::from(few && new);
            reasons.guards |= few && link.origin == Origin::Files && other.origin == Origin::Checks;
        }
    }
    let found = names(place.path, text).and_then(Result::ok);
    let found = found.map(|(found, _)| found).unwrap_or_default();
    let own: BTreeSet<_> = match place.name {
        Some(name) => BTreeSet::from([name]),
        None => {
            let public = |s: &&Symbol| s.kind != "module" && place.holds(s.lines.0);
            found
                .iter()
                .filter(public)
                .map(|s| s.name.as_str())
                .collect()
        }
    };
    let tests = files
        .texts()
        .filter(|(p, _)| is_test(p) && names(p, "").is_some());
    let tests = tests.filter(|(p, _)| family(p) == family(place.path));
    let tests = tests.filter(|(p, text)| is_from(&imports(text), p, place.path, &own));
    for Parsed { path, uses, .. } in read(tests.collect()) {
        let uses = uses
            .iter()
            .filter(|u| own.contains(u.name.as_str()))
            .count();
        // A test that only imports the file says nothing about one function in it.
        if uses > 0 || place.lines.is_none() {
            all.entry(path.to_owned()).or_default().uses = Some(uses);
        }
    }
    all.retain(|path, _| !helps(files, path));
    let stem = place
        .path
        .rsplit('/')
        .next()
        .and_then(|f| f.split('.').next());
    for (path, reasons) in &mut all {
        let name = path.rsplit('/').next().unwrap_or(path);
        reasons.named = stem.is_some_and(|s| s.len() > 2 && name.contains(s));
    }
    let mut rest: Vec<_> = all.into_iter().collect();
    rest.sort_by_key(|(_, r)| Reverse((r.uses.map(|n| n.min(1)), r.uses, r.changed)));
    let mut out = Vec::new();
    let mut take = |most: usize, rank: &dyn Fn(&Reasons) -> usize| {
        rest.sort_by_key(|(_, r)| Reverse(rank(r)));
        let good = rest.iter().take_while(|(_, r)| rank(r) > 0).count();
        out.extend(rest.drain(..good.min(most)));
    };
    take(SHOWN, &|r| usize::from(r.beside));
    // Two from history and one by its name found the right test most often.
    take(SHOWN, &|r| usize::from(r.guards));
    take(SHOWN, &|r| r.close);
    take(SHOWN, &|r| if r.outdated { 0 } else { r.ran.len() });
    take(2, &|r| r.changed);
    take(1, &|r| usize::from(r.named));
    out.extend(rest);
    out
}

/// Whether a program gets this path as one argument, and never as an option. An agent may run the
/// command that it reads, and a file can have any name.
fn argument(path: &str) -> bool {
    others::plain(path) && !path.contains(' ') && !path.starts_with('-')
}

/// The tests with the name of a file in the same folder, such as `a.test.ts` and `a.web.test.ts` for
/// `a.ts`, or `test_a.py` for `a.py`. With an `a.web.ts` there, `a.web.test.ts` belongs to that.
fn beside<'a>(files: &'a Snapshot, path: &str) -> Vec<&'a str> {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let (stem, end) = name.rsplit_once('.').unwrap_or((name, ""));
    let start = within(folder, "");
    let near = files.files.range(start.clone()..);
    let near = near.map_while(|(p, _)| Some((p.as_str(), p.strip_prefix(&start)?)));
    let near: Vec<_> = near.filter(|(_, n)| !n.contains('/')).collect();
    let of_other = |own: &str| {
        let named = |n: &str| n == own || n.rsplit_once('.').is_some_and(|(s, _)| s == own);
        let other = |n: &str| !is_test(n) && named(n);
        own != name && own != stem && near.iter().any(|(_, n)| other(n))
    };
    let belongs = |n: &str| {
        let own = [".test.", ".spec."].iter().find_map(|m| n.split_once(m));
        match own {
            Some((own, _)) => {
                // SvelteKit keeps names with a plus for itself, so some tests go without it.
                let short = stem.strip_prefix('+').filter(|s| own.starts_with(s));
                let full = short.map_or(own.to_owned(), |_| format!("+{own}"));
                let rest = full.strip_prefix(stem);
                let fits = rest.is_some_and(|r| r.is_empty() || r.starts_with('.'));
                fits && !of_other(own) && !of_other(&full)
            }
            None => n == format!("test_{stem}.{end}") || n == format!("{stem}_test.{end}"),
        }
    };
    let tests = near
        .iter()
        .filter(|(p, n)| belongs(n) && names(p, "").is_some());
    tests.map(|(p, _)| *p).collect()
}

/// The closest folder above a file for which `good` holds. The root is an empty one.
fn above(path: &str, good: impl Fn(&str) -> bool) -> Option<&str> {
    let mut folder = path;
    while !folder.is_empty() {
        folder = folder.rsplit_once('/').map_or("", |(f, _)| f);
        if good(folder) {
            return Some(folder);
        }
    }
    None
}

/// A path in a folder. The top of the repository is an empty one.
pub(crate) fn within(folder: &str, name: &str) -> String {
    match folder {
        "" => name.to_owned(),
        _ => format!("{folder}/{name}"),
    }
}

/// How sure it is that a file of Rust holds tests, from 0 to 2. An attribute such as
/// `#[tokio::test]` says so. Another one, or a macro outside a function, can also write tests.
fn has_tests(text: &str) -> usize {
    const PLAIN: [&str; 24] = [
        "allow",
        "async_trait",
        "cfg",
        "clippy",
        "cold",
        "default",
        "deprecated",
        "derive",
        "doc",
        "error",
        "expect",
        "global_allocator",
        "inline",
        "macro_export",
        "macro_use",
        "must_use",
        "no_mangle",
        "non_exhaustive",
        "path",
        "repr",
        "rustfmt",
        "serde",
        "track_caller",
        "warn",
    ];
    const OTHER: [&str; 5] = [
        "bitflags",
        "compile_error",
        "lazy_static",
        "macro_rules",
        "thread_local",
    ];
    let name = |text: &str| {
        let end = text.find(|c: char| !c.is_alphanumeric() && c != '_');
        text[..end.unwrap_or(text.len())].to_owned()
    };
    let sure = |line: &str| {
        let code = line.trim_start();
        if code.starts_with("#[") {
            // Several can stand in one line.
            let all = code.split("#[").skip(1).map(|a| match name(a).as_str() {
                "cfg_attr" => {
                    2 * usize::from(a.split_once(',').is_some_and(|a| a.1.contains("test")))
                }
                name if PLAIN.contains(&name) => 0,
                "quickcheck" | "rstest" => 2,
                _ => {
                    1 + usize::from(
                        a.split(['(', ']'])
                            .next()
                            .is_some_and(|a| a.contains("test")),
                    )
                }
            });
            return all.max().unwrap_or(0);
        }
        let called = code.split_once('!').map_or("", |(path, _)| path);
        let path = called
            .chars()
            .all(|c| c.is_alphanumeric() || "_:".contains(c));
        match called {
            "" => 0,
            _ if !path || OTHER.contains(&called) => 0,
            _ if called.contains("test") => 2,
            _ => usize::from(code == line),
        }
    };
    text.lines().map(sure).max().unwrap_or(0)
}

/// Whether code imports a package. Its name can also be in a comment.
fn imports_from(text: &str, name: &str) -> bool {
    text.lines().map(str::trim).any(|line| {
        let quoted = line.split_once(&format!("'{name}'"));
        let quoted = quoted.or_else(|| line.split_once(&format!("\"{name}\"")));
        quoted.is_some_and(|(before, _)| {
            let ends = ["from", "import", "require(", "import("];
            !line.starts_with(['/', '*']) && ends.iter().any(|e| before.trim_end().ends_with(e))
        })
    })
}

/// Whether a file among the tests is none itself: data, or code that only helps others.
fn helps(files: &Snapshot, path: &str) -> bool {
    const DATA: [&str; 24] = [
        "bin", "cbor", "crt", "csv", "der", "golden", "hex", "html", "json", "key", "lock", "log",
        "md", "out", "pem", "png", "snap", "stderr", "stdout", "svg", "toml", "txt", "xml", "yml",
    ];
    let name = path.rsplit('/').next().unwrap_or(path);
    // What has no text is data too.
    let text = files.text(path);
    if text.is_none() && files.exists(path) {
        return true;
    }
    match name.rsplit_once('.') {
        // Without a manifest nothing says what Cargo would run.
        Some((_, "rs")) => {
            let runs = |p: Package| p.target(files, path).is_some();
            Package::of(files, path).is_some_and(|p| !runs(p)) && has_tests(text.unwrap_or("")) == 0
        }
        Some((start, end)) => start.is_empty() || end == "yaml" || DATA.contains(&end),
        // A script can go without an ending.
        None => !text.is_some_and(|t| t.starts_with("#!")),
    }
}

/// A package of Cargo: its folder, empty at the root, and its manifest.
struct Package<'a> {
    folder: &'a str,
    manifest: toml_edit::DocumentMut,
}

impl<'a> Package<'a> {
    /// The one that a file belongs to. A manifest can also hold only a workspace.
    fn of(files: &Snapshot, path: &'a str) -> Option<Self> {
        let mut folder = path;
        while !folder.is_empty() {
            folder = folder.rsplit_once('/').map_or("", |(above, _)| above);
            let manifest = files.text(&within(folder, "Cargo.toml"));
            let manifest = manifest.and_then(|m| m.parse::<toml_edit::DocumentMut>().ok());
            if let Some(manifest) = manifest.filter(|m| m.contains_key("package")) {
                return Some(Self { folder, manifest });
            }
        }
        None
    }

    fn inside<'p>(&self, path: &'p str) -> Option<&'p str> {
        match self.folder {
            "" => Some(path),
            folder => path.strip_prefix(folder)?.strip_prefix('/'),
        }
    }

    /// What the manifest lists under `[[test]]` or `[[bin]]`: name, path and the features it needs.
    fn listed(&self, kind: &str) -> Vec<(String, Option<String>, Vec<String>)> {
        let Some(all) = self.manifest.get(kind) else {
            return Vec::new();
        };
        let tables = all.as_array_of_tables().into_iter().flatten();
        let tables = tables.map(|t| t as &dyn toml_edit::TableLike);
        let inline = all.as_array().into_iter().flatten();
        let inline = inline.filter_map(|v| Some(v.as_inline_table()? as &dyn toml_edit::TableLike));
        let read = |t: &dyn toml_edit::TableLike| {
            let text = |key| Some(t.get(key)?.as_str()?.to_owned());
            let needs = t.get("required-features").and_then(|f| f.as_array());
            let needs = needs.into_iter().flatten().filter_map(|f| f.as_str());
            let path = text("path").map(|p| p.trim_start_matches("./").to_owned());
            Some((text("name")?, path, needs.map(str::to_owned).collect()))
        };
        tables.chain(inline).filter_map(read).collect()
    }

    /// The name under which Cargo runs a file with tests, and the features that it needs. The file
    /// can also be a module of such a program, but one without tests only helps others.
    fn target(&self, files: &Snapshot, path: &str) -> Option<(String, Vec<String>)> {
        let path = self.inside(path)?;
        if let Some(found) = self.program(path) {
            return Some(found);
        }
        let text = |path: &str| files.text(&within(self.folder, path));
        text(path).filter(|t| has_tests(t) > 0)?;
        // As in `tests/it/main.rs` for `tests/it/a/b.rs`.
        let mut above = Path::new(path).ancestors().skip(1);
        let main = above.find_map(|f| {
            let main = f.join("main.rs").to_string_lossy().replace('\\', "/");
            text(&main).and_then(|_| self.program(&main))
        });
        if main.is_some() {
            return main;
        }
        // As in `tests/all.rs` for `tests/a.rs` and `tests/a/b.rs`.
        let near = |main: &String| {
            let folder = main.rsplit_once('/').map_or("", |(f, _)| f);
            let rest = path.strip_prefix(folder)?.strip_prefix('/')?;
            let first = rest.split('/').next()?;
            let name = first.strip_suffix(".rs").unwrap_or(first);
            Some(format!(" mod {name};"))
        };
        let tests = within(self.folder, "tests/");
        let usual = files.texts().filter_map(|(p, _)| {
            let name = p.strip_prefix(&tests)?;
            (name.ends_with(".rs") && !name.contains('/')).then(|| format!("tests/{name}"))
        });
        let listed = self.listed("test");
        let listed = listed.into_iter().filter_map(|(_, path, _)| path);
        listed.chain(usual).find_map(|main| {
            let module = near(&main)?;
            let line = |l: &str| {
                let code = l.split("//").next().unwrap_or_default();
                format!(" {}", code.trim()).ends_with(&module)
            };
            text(&main).filter(|t| t.lines().any(line))?;
            self.program(&main)
        })
    }

    fn program(&self, path: &str) -> Option<(String, Vec<String>)> {
        let usual = path.strip_prefix("tests/").and_then(|p| {
            let name = p.strip_suffix(".rs")?;
            let name = name.strip_suffix("/main").unwrap_or(name);
            (!name.contains('/')).then_some(name)
        });
        let own = self
            .listed("test")
            .into_iter()
            .find(|(name, at, _)| match at {
                Some(at) => at == path,
                None => usual == Some(name),
            });
        if let Some((name, _, needs)) = own {
            return Some((name, needs));
        }
        let finds = self.manifest["package"].get("autotests");
        let finds = finds.and_then(|a| a.as_bool()) != Some(false);
        Some((usual.filter(|_| finds)?.to_owned(), Vec::new()))
    }

    /// Whether Cargo can run this file as a test of this package, and of none inside it.
    fn runs(&self, files: &Snapshot, path: &str) -> bool {
        self.target(files, path)
            .is_some_and(|(name, _)| argument(&name))
            && Package::of(files, path).is_some_and(|p| p.folder == self.folder)
    }
}

/// How Cargo runs these tests. They have to be in one package: that of `place` if it has some, or
/// else that of the first. `units` adds the tests inside `place`.
fn cargo(files: &Snapshot, place: &Place, tests: &[&str], units: bool) -> Option<String> {
    let own = Package::of(files, place.path);
    let package = match own {
        Some(own) if units || tests.iter().any(|t| own.runs(files, t)) => own,
        _ => tests.iter().find_map(|t| {
            let package = Package::of(files, t)?;
            package.runs(files, t).then_some(package)
        })?,
    };
    let mut out = String::new();
    let mut features = BTreeSet::new();
    if units {
        // Cargo fails if it shall test a library that is not there.
        let lib = package.manifest.get("lib").and_then(|l| l.get("path"));
        let lib = files.exists(&within(package.folder, "src/lib.rs")) || lib.is_some();
        out += if lib { " --lib --bins" } else { " --bins" };
        // Cargo skips a program without them, and says nothing.
        let inside = package.inside(place.path);
        for (name, path, needs) in package.listed("bin") {
            let usual = [
                "src/main.rs".to_owned(),
                format!("src/bin/{name}.rs"),
                format!("src/bin/{name}/main.rs"),
            ];
            let own = path.map_or(usual.to_vec(), |p| vec![p]);
            if own.iter().any(|p| Some(p.as_str()) == inside) {
                features.extend(needs);
            }
        }
    }
    let mut names = BTreeSet::new();
    for test in tests.iter().filter(|t| package.runs(files, t)) {
        let (name, needs) = package.target(files, test)?;
        // Several can be modules of one program.
        if names.insert(name.clone()) {
            out += &format!(" --test {name}");
        }
        features.extend(needs);
    }
    for feature in features.iter().filter(|f| argument(f)) {
        out += &format!(" --features {feature}");
    }
    // With the manifest it works from the root, also for a package outside the workspace there.
    let at = match package.folder {
        "" => String::new(),
        folder => format!(" --manifest-path {folder}/Cargo.toml"),
    };
    (!out.is_empty() && argument(package.folder)).then(|| format!("cargo test{at}{out}"))
}

/// Options of `bun test` without which a test can fail. All of them take a value.
const BUN_NEEDS: [&str; 11] = [
    "--preload",
    "-r",
    "--require",
    "--import",
    "--env-file",
    "--conditions",
    "--define",
    "-d",
    "--config",
    "-c",
    "--timeout",
];
const VITEST_NEEDS: [&str; 7] = [
    "--config",
    "-c",
    "--root",
    "-r",
    "--dir",
    "--environment",
    "--testTimeout",
];

/// Whether a script gives a program something that a shorter command would leave out.
fn needs(run: &tools::Run, options: &[&str]) -> bool {
    let option = |w: &&str| w.split('=').next().is_some_and(|w| options.contains(&w));
    run.sets || run.words.iter().any(option)
}

/// Whether a script already says which tests to run, so that one more path would add to them.
fn names_files(words: &[&str]) -> bool {
    let before = std::iter::once("").chain(words.iter().copied());
    let mut pairs = before.zip(words);
    pairs.any(|(before, word)| !word.starts_with('-') && !BUN_NEEDS.contains(&before))
}

/// How Bun runs a test, as the words before its path, and the path. The test itself says which
/// program it is for, so this holds also where a repository uses several.
fn bun(files: &Snapshot, test: &str) -> Option<(String, String)> {
    let text = files.text(test).filter(|_| family(test) == "javascript")?;
    let has = |folder: &str, name: &str| files.files.contains_key(&within(folder, name));
    let at = |folder: &str| match folder {
        "" => String::new(),
        _ => format!(" --cwd {folder}"),
    };
    let script = |folder: &str| {
        let manifest = files.text(&within(folder, "package.json"))?;
        tools::script_in(manifest, "test")
    };
    let runs = |folder: &str, program: &[&str]| {
        script(folder).is_some_and(|s| tools::run(&s, program).is_some())
    };
    let (folder, words) = if imports_from(text, "bun:test") {
        // Bun reads its settings only in the folder where it runs, and tests can need the folder
        // in which the script of their package runs them.
        let good = |f: &str| {
            has(f, "bunfig.toml")
                || runs(f, &["bun", "test"])
                || script(f).is_some_and(|s| tools::starts_here(&s, "bun"))
        };
        let folder = above(test, good).unwrap_or("");
        let script = script(folder).unwrap_or_default();
        let run = tools::run(&script, &["bun", "test"]);
        if run.as_ref().is_some_and(|r| needs(r, &BUN_NEEDS)) {
            run.filter(|r| r.alone && !names_files(&r.words))?;
            (folder, format!("bun run{} test", at(folder)))
        } else {
            (folder, format!("bun test{}", at(folder)))
        }
    } else if imports_from(text, "vitest") {
        above(test, |f| has(f, "bun.lock") || has(f, "bun.lockb"))?;
        let any = |f: &str, name: &str| {
            let ends = ["ts", "js", "mts", "mjs", "cts", "cjs", "json"];
            let mut all = ends.iter().map(|e| within(f, &format!("{name}.{e}")));
            all.find_map(|path| files.text(&path))
        };
        // The settings can be further up than a package that names Vitest. Those of Vite may only
        // say how to build a package.
        let settings = |f: &str| {
            any(f, "vitest.config").is_some()
                || any(f, "vitest.workspace").is_some()
                || any(f, "vite.config").is_some_and(|t| t.contains("test:"))
                || runs(f, &["vitest"])
        };
        let uses = |f: &str| {
            let manifest = files.text(&within(f, "package.json"));
            manifest.is_some_and(|m| tools::uses(m, "vitest"))
        };
        let named = above(test, uses)?;
        let vite = |f: &str| f.len() >= named.len() && any(f, "vite.config").is_some();
        let folder = above(test, settings).or_else(|| above(test, vite));
        let folder = folder.unwrap_or(named);
        // Bun finds a program in the folder where it runs or further up, never further down.
        above(&within(folder, "package.json"), uses)?;
        let script = script(folder).unwrap_or_default();
        let run = tools::run(&script, &["vitest"]);
        // At the root, the command that the settings or manifests give covers more.
        if folder.is_empty() || run.is_some_and(|r| needs(&r, &VITEST_NEEDS)) {
            return None;
        }
        (folder, format!("bun run{} vitest run", at(folder)))
    } else {
        return None;
    };
    let path = test[folder.len()..].trim_start_matches('/');
    argument(folder).then(|| (words, format!("./{path}")))
}

/// The commands with which this repository checks its code, first those in its settings.
fn checks(files: &Snapshot) -> Vec<String> {
    let own = files.config.as_ref().and_then(|c| c.tools.get("checks"));
    let own = own.into_iter().flatten().cloned();
    own.chain(tools::checks(files)).collect()
}

/// The command that runs these tests, if one of `checks` shows how this repository runs tests. It
/// leaves out those that its program can't run. `units` adds the tests inside a file of Rust.
fn command(
    files: &Snapshot,
    checks: &[String],
    place: &Place,
    tests: &[&str],
    units: bool,
) -> Option<String> {
    let tests: Vec<_> = tests.iter().copied().filter(|t| argument(t)).collect();
    if family(place.path) == "rust" {
        return cargo(files, place, &tests, units);
    }
    let own = files.config.as_ref().and_then(|c| c.tools.get("checks"));
    // A person's own command for single files knows better than the import in a test. The settings
    // can also hold what `undercar tools` guessed.
    let single = |c: &&String| c.contains(" FILES") && !c.starts_with("(cd");
    let chosen = |c: &String| !tools::checks(files).contains(c);
    let own = own.is_some_and(|all| all.iter().filter(single).any(chosen));
    if family(place.path) == "javascript" && !own {
        // One command can't run tests of two programs, so those of the closest one stay.
        let mut known = tests.iter().filter_map(|t| bun(files, t));
        if let Some((words, first)) = known.next() {
            let same = known.filter(|(w, _)| *w == words).map(|(_, path)| path);
            let paths: Vec<_> = std::iter::once(first).chain(same).collect();
            return Some(format!("{words} {}", paths.join(" ")));
        }
    }
    // A command in another folder needs other paths.
    checks.iter().find_map(|c| {
        if c.starts_with("(cd") {
            None
        } else if c.contains("pytest") && family(place.path) == "python" {
            let tests = tests.iter().filter(|t| family(t) == "python").copied();
            let tests: Vec<_> = tests.collect();
            // Paths that a person's command names would bring back every test. A word after an
            // option can be its value.
            let folder = |w: &str| {
                let path = w.trim_start_matches("./").trim_end_matches('/');
                let folder = within(path, "");
                files
                    .files
                    .keys()
                    .any(|p| p == path || p.starts_with(&folder))
            };
            let program = |w: &&str| *w == "pytest" || w.ends_with("/pytest");
            let mut command: Vec<&str> = Vec::new();
            let mut last = "";
            for word in c.split(' ') {
                let value = last.starts_with('-') && !last.contains('=') && !PYTEST.contains(&last);
                last = word;
                if value || !command.iter().any(program) || !folder(word) {
                    command.push(word);
                }
            }
            (!tests.is_empty()).then(|| format!("{} {}", command.join(" "), tests.join(" ")))
        } else if c.contains(" FILES") && family(place.path) == "javascript" {
            argument(place.path).then(|| c.replace("FILES", place.path))
        } else {
            None
        }
    })
}

/// The tests to show. A helper of tests, or a test in another language, takes no place from one
/// that can run.
fn first<T>(
    files: &Snapshot,
    checks: &[String],
    place: &Place,
    all: Vec<T>,
    path: impl Fn(&T) -> &String,
) -> Vec<T> {
    let runs = |t: &T| command(files, checks, place, &[path(t)], false).is_some();
    let sure = |t: &T| {
        let (path, of) = (path(t), Package::of(files, path(t)));
        let program = of.is_some_and(|p| p.inside(path).and_then(|i| p.program(i)).is_some());
        let text = files.text(path).unwrap_or_default();
        family(path) != "rust" || program || has_tests(text) == 2
    };
    let (good, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(runs);
    let all = if good.is_empty() { rest } else { good };
    // One that may only help others comes last.
    let (mut good, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(sure);
    good.extend(rest);
    good.truncate(SHOWN);
    good
}

/// The tests that a command for Rust leaves out, because they are in another package.
pub(crate) fn left<'t>(files: &Snapshot, command: &str, tests: &[&'t str]) -> Vec<&'t str> {
    if !command.starts_with("cargo test") {
        return Vec::new();
    }
    let mut words = command.split(' ').skip_while(|w| *w != "--manifest-path");
    let at = words.nth(1).and_then(|m| m.strip_suffix("/Cargo.toml"));
    let there = |t: &str| Package::of(files, t).is_some_and(|p| p.folder == at.unwrap_or(""));
    tests.iter().copied().filter(|t| !there(t)).collect()
}

/// Whether a command for single tests of JavaScript has no place for this one.
fn bun_leaves(command: &str, test: &str) -> bool {
    let mut words = command.split(' ').skip_while(|w| *w != "--cwd").skip(1);
    let folder = words.next().unwrap_or("");
    let mut paths = command.split(' ').filter_map(|w| w.strip_prefix("./"));
    command.starts_with("bun ") && !paths.any(|p| within(folder, p) == test)
}

/// The closest tests of a file and the command that runs only them.
pub(crate) fn to_run(files: &Snapshot, index: &Index, path: &str) -> (Vec<String>, Option<String>) {
    let place = Place {
        path,
        lines: None,
        name: None,
    };
    let checks = checks(files);
    let into: Vec<_> = index.to(path).collect();
    let all = tests(files, index, &place, &into);
    let near = all.iter().filter(|(_, r)| r.beside);
    let near: Vec<_> = near.map(|(test, _)| test.clone()).collect();
    let runs = |t: &String| command(files, &checks, &place, &[t], false).is_some();
    // Without a command for the file's own test, one for others would only lead away from it.
    if family(path) == "javascript" && !near.is_empty() && !near.iter().any(runs) {
        return (near, None);
    }
    let all: Vec<_> = all.into_iter().map(|(test, _)| test).collect();
    let all = first(files, &checks, &place, all, |t| t);
    let words: Vec<_> = all.iter().map(String::as_str).collect();
    let text = files.text(path).unwrap_or_default();
    let source = Package::of(files, path)
        .is_some_and(|p| p.inside(path).is_some_and(|p| p.starts_with("src/")));
    let own = source && text.contains("#[cfg(test)]");
    let command = command(files, &checks, &place, &words, own);
    (all, command)
}

const RUST: [&str; 2] = ["cargo test", "cargo nextest"];
const PYTHON: [&str; 3] = ["pytest", "runtests.py", "manage.py test"];
const SCRIPT: [&str; 6] = [
    "vitest",
    "jest",
    "npm test",
    "pnpm test",
    "yarn test",
    "bun test",
];

/// Whether a block of code in this text names one of these programs.
fn runs(text: &str, programs: &[&str]) -> bool {
    let mut code = false;
    text.lines().any(|line| {
        let fence = line.trim_start().starts_with("```");
        code ^= fence;
        code && !fence && programs.iter().any(|p| line.contains(p))
    })
}

/// Whether a runbook with this text can come up at code that it does not name.
pub(crate) fn runs_tests(text: &str) -> bool {
    let mut all = [&RUST[..], &PYTHON, &SCRIPT].into_iter();
    all.any(|programs| runs(text, programs))
}

/// The first current runbook with a command that runs tests of this language. Nobody has to name
/// all files of code in its header.
pub(crate) fn runbook<'a>(
    files: &'a Snapshot,
    path: &str,
    good: impl Fn(&str, &str, &Header) -> bool,
) -> Option<(&'a str, &'a str, Header)> {
    let _code = names(path, "")?;
    let programs: &[&str] = match family(path) {
        "rust" => &RUST,
        "python" => &PYTHON,
        _ => &SCRIPT,
    };
    files.texts().find_map(|(note, text)| {
        let kind = Code::of_file(note).is_some_and(|c| c.kind == "110");
        if !kind || role(files, note) != Role::Note || !runs(text, programs) {
            return None;
        }
        let (header, _) = Header::parse(text).ok()?;
        let on = header.status == "current" && good(note, text, &header);
        on.then_some((note, text, header))
    })
}

/// The part of an answer that names the tests of a place. Empty if none is known.
pub fn section(files: &Snapshot, index: &Index, place: &Place, into: &[&Link]) -> String {
    let all = tests(files, index, place, into);
    if all.is_empty() {
        return String::new();
    }
    let (checks, total) = (checks(files), all.len());
    // Here every close test of JavaScript has its place, and the end says which the command leaves.
    let shown = match family(place.path) {
        "javascript" => all.into_iter().take(SHOWN).collect(),
        _ => first(files, &checks, place, all, |(path, _)| path),
    };
    let mut out = match total > shown.len() {
        true => format!("TESTS (the closest {} of {total})\n", shown.len()),
        false => format!("TESTS ({total})\n"),
    };
    for (path, r) in &shown {
        let mut why = Vec::new();
        if r.beside {
            why.push("next to it, with its name".to_owned());
        }
        if !r.ran.is_empty() {
            let old = if r.outdated {
                ", before the last edit"
            } else {
                ""
            };
            why.push(format!(
                "{} ran it{old} [test-run]",
                some(r.ran.iter().map(String::as_str))
            ));
        }
        if !r.notes.is_empty() {
            why.push(format!(
                "named by {} [note]",
                some(r.notes.iter().map(String::as_str))
            ));
        }
        if r.changed > 0 {
            why.push(format!(
                "changed with it {} [git]",
                count(r.changed, "time")
            ));
        }
        match r.uses {
            Some(0) => why.push("imports it [code]".to_owned()),
            Some(n) => why.push(format!(
                "imports it and uses its names {} [code]",
                count(n, "time")
            )),
            None => {}
        }
        out += &format!("  {path}: {}\n", why.join("; "));
    }
    let paths: Vec<_> = shown.iter().map(|(p, _)| p.as_str()).collect();
    if let Some(command) = command(files, &checks, place, &paths, false) {
        out += &format!("  to run them: {command}\n");
        for path in left(files, &command, &paths) {
            out += &format!("  not in that command, but in another package: {path}\n");
        }
        let left: Vec<_> = paths.iter().filter(|p| bun_leaves(&command, p)).collect();
        for path in left {
            out += &format!("  not in that command: {path}\n");
        }
    }
    out
}
