//! What a note promises about the code under `**Done when:**`, such as a function that has to be
//! gone. Undercar compares it with the files, so that nobody has to believe a tick.
use crate::{
    codes::Code,
    finish::{lists_well, packages},
    header::Header,
    history,
    links::{Pinned, Source, matching},
    named::{self, Away, Said, Test},
    report::{Role, count, role},
    snapshot::Snapshot,
};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use std::{
    collections::BTreeSet,
    fmt::Write,
    time::{Duration, Instant},
};

/// Places that an answer names before it only counts them.
const PLACES: usize = 3;
const FORM: &str = "Write it like: no text `NAME` in `PATH`, or test `NAME` in `PATH`";

const TICK: &str = "once it is so, tick it off with [x]";

/// One line of the list.
pub(crate) struct Line {
    /// As the note has it, without its tick.
    text: String,
    ticked: bool,
    /// `None` if only a person or a test can tell. `Err` if it begins like a promise and is none.
    promise: Option<Result<Promise, ()>>,
}

struct Promise {
    /// Whether it has to be there, or gone.
    there: bool,
    /// Whether a test stands in a sentence. What the sentence says about it takes a tick as well.
    loose: bool,
    what: What,
}

enum What {
    /// A path, a folder or a pattern.
    File(String),
    /// Exact words, and where to look for them. Everywhere but in the notes without a place.
    Text(String, Option<String>),
    /// A package that the project asks for and that its code imports.
    Package(String),
    /// A test by its name, and its file. Only a run tells whether it passes.
    Test(String, String),
}

/// How a promise compares with the files.
#[derive(PartialEq)]
enum State {
    Holds,
    /// Why it does not hold.
    Open(String),
    /// Why nobody can say.
    Unsure(String),
}

/// A path as Git writes it. `None` if it leads out of the repository or is no pattern we know.
fn path(raw: &str) -> Option<String> {
    let parts = raw.trim().split('/');
    let parts: Vec<_> = parts.filter(|p| !p.is_empty() && *p != ".").collect();
    // Nothing here expands braces, so such a pattern would seem to be gone.
    let good = !parts.is_empty() && !parts.contains(&"..") && !raw.contains(['{', '}']);
    good.then(|| parts.join("/"))
}

/// `` no text `a` in `b` ``, `` text `a` ``, `` no file `a` ``, `` package `a` `` or
/// `` test `a` in `b` ``, the last also inside a sentence.
fn promise(line: &str) -> Option<Result<Promise, ()>> {
    let first = line.chars().next()?;
    let line = first.to_lowercase().to_string() + &line[first.len_utf8()..];
    let line = line.trim_end_matches(['.', ',', ';']);
    let (there, rest) = match line.strip_prefix("no ") {
        Some(rest) => (false, rest),
        None => (true, line),
    };
    // The test of a sentence that marks nothing else, so that no second one is missed.
    let sentence = || match line.split('`').collect::<Vec<_>>()[..] {
        [_, name, " in ", place, _] if there && !name.trim().is_empty() => Some(Promise {
            there,
            loose: true,
            what: What::Test(name.to_owned(), path(place)?),
        }),
        _ => None,
    };
    let (kind, rest) = rest.split_once(' ')?;
    if !matches!(kind, "text" | "file" | "package" | "test") {
        // A tick must not stand in for a run of the test.
        let before = line.split('`').next().unwrap_or_default().to_lowercase();
        let mut words = before.split(|c: char| !c.is_alphanumeric());
        let test = words.any(|w| matches!(w, "test" | "tests")) && line.contains("` in `");
        return test.then(|| sentence().ok_or(()));
    }
    let text = kind == "text";
    let Some(rest) = rest.strip_prefix('`') else {
        // Someone forgot the marks around `src/old.rs` or `old in src/**`. All else is a sentence.
        let words: Vec<_> = rest.split_whitespace().collect();
        let forgot = matches!(words[..], [last] | [_, "in", last] if last.contains(['/', '.']));
        return forgot.then_some(Err(()));
    };
    let words = |w: &str| (!w.trim().is_empty() && !w.contains('`')).then(|| w.to_owned());
    let place = |p: &str| path(&words(p)?);
    let what = rest
        .strip_suffix('`')
        .and_then(|rest| match rest.split_once("` in `") {
            Some((a, b)) if text => Some(What::Text(words(a)?, Some(place(b)?))),
            Some((a, b)) if kind == "test" && there => Some(What::Test(words(a)?, place(b)?)),
            Some(_) => None,
            None if text => Some(What::Text(words(rest)?, None)),
            None if kind == "test" => None,
            None if kind == "package" => {
                let name = words(rest)?;
                (!name.contains(char::is_whitespace)).then_some(What::Package(name))
            }
            None => Some(What::File(place(rest)?)),
        });
    let loose = false;
    let exact = what.map(|what| Promise { there, loose, what });
    let found = exact.or_else(|| sentence().filter(|_| kind == "test"));
    Some(found.ok_or(()))
}

/// Which part of a note the reader is in.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Other,
    /// Right after the label, where each item is something to meet.
    List,
    /// Anywhere further down. Only promises and items with a box to tick count there.
    Later,
}

/// What a note lists under `**Done when:**`, also in lists inside lists and in several of them.
fn lines(note: &str) -> Vec<Line> {
    // Most notes have none, and reading Markdown takes time.
    if !note.contains("Done when") {
        return Vec::new();
    }
    let Ok((_, header)) = Header::parse(note) else {
        return Vec::new();
    };
    let body = note[header..].strip_prefix("---").unwrap_or_default();
    let mut part = Part::Other;
    let mut found = Vec::<Option<String>>::new();
    // Each open item with its place in `found`.
    let mut items = Vec::<(usize, String)>::new();
    let mut events = Parser::new(body).peekable();
    while let Some(event) = events.next() {
        match event {
            Event::Start(Tag::Heading { .. }) if items.is_empty() => {
                part = match (events.peek(), part) {
                    (Some(Event::Text(t)), _) if t.trim_end_matches(':') == "Done when" => {
                        Part::List
                    }
                    (_, Part::Other) => Part::Other,
                    _ => Part::Later,
                };
            }
            Event::Start(Tag::Paragraph) if items.is_empty() => {
                let bold = events.next_if_eq(&Event::Start(Tag::Strong)).is_some();
                part = match events.peek() {
                    Some(Event::Text(t)) if bold && t.trim_end_matches(':') == "Done when" => {
                        Part::List
                    }
                    _ if part == Part::Other => Part::Other,
                    _ => Part::Later,
                };
            }
            Event::Start(Tag::Item) if part != Part::Other => {
                items.push((found.len(), String::new()));
                found.push(None);
            }
            Event::End(TagEnd::Item) => {
                let Some((at, text)) = items.pop() else {
                    continue;
                };
                let text = text.trim();
                let own = untick(text).1 != text || promise(text).is_some();
                match items.last_mut() {
                    Some((_, parent)) if !own => {
                        parent.push(' ');
                        parent.push_str(text);
                    }
                    _ if text.is_empty() || part == Part::Later && !own => {}
                    _ => found[at] = Some(text.to_owned()),
                }
            }
            event => {
                let Some((_, text)) = items.last_mut() else {
                    continue;
                };
                match event {
                    Event::Text(t) => text.push_str(&t),
                    Event::Code(t) => {
                        let _ = write!(text, "`{t}`");
                    }
                    Event::Start(Tag::Paragraph) if text.is_empty() => {}
                    Event::Start(Tag::Paragraph) | Event::SoftBreak | Event::HardBreak => {
                        text.push(' ');
                    }
                    _ => {}
                }
            }
        }
    }
    let found = found.into_iter().flatten().map(|all| {
        let (ticked, text) = untick(&all);
        Line {
            text: text.to_owned(),
            ticked,
            promise: promise(text),
        }
    });
    found.collect()
}

/// Whether an item is ticked off, and its text without that.
fn untick(text: &str) -> (bool, &str) {
    let ticked = text
        .strip_prefix("[x]")
        .or_else(|| text.strip_prefix("[X]"));
    let rest = ticked.unwrap_or_else(|| text.strip_prefix("[ ]").unwrap_or(text));
    (ticked.is_some(), rest.trim())
}

/// The lines where words stand alone, so that `old` is not found in `older`.
fn found(text: &str, words: &str) -> Vec<usize> {
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let (first, last) = (words.chars().next(), words.chars().next_back());
    let step = first.map_or(1, char::len_utf8);
    let (mut lines, mut line, mut counted, mut from) = (Vec::new(), 1, 0, 0);
    // One place can begin inside another, as with `a.a` in `xa.a.a`.
    while let Some(at) = text[from..].find(words).map(|at| from + at) {
        from = at + step;
        let before = text[..at].chars().next_back();
        let after = text[at + words.len()..].chars().next();
        if part(first) && part(before) || part(last) && part(after) {
            continue;
        }
        line += text[counted..at].matches('\n').count();
        counted = at;
        if lines.last() != Some(&line) {
            lines.push(line);
        }
    }
    lines
}

/// The files that a path of a plan stands for. Only `*` and `?` are wild, because the names of
/// many frameworks hold brackets, such as `app/[id]/page.tsx`.
fn files_at<'a>(place: &str, all: impl Iterator<Item = &'a str> + Clone) -> Vec<&'a str> {
    let exact = format!("{place}/");
    let found: Vec<_> = all
        .clone()
        .filter(|p| *p == place || p.starts_with(&exact))
        .collect();
    if !found.is_empty() || !wild(place) {
        return found;
    }
    // A pattern can fit a folder too.
    let place = place.replace('[', "\\[");
    let mut found = matching(&place, all.clone());
    found.extend(matching(&format!("{place}/**"), all));
    found.sort_unstable();
    found.dedup();
    found
}

fn wild(place: &str) -> bool {
    place.contains(['*', '?'])
}

/// The text of a file that is too large for the other answers.
fn large(files: &Snapshot, path: &str) -> Option<String> {
    if files.files.get(path)?.uncommitted {
        let bytes = std::fs::read(files.root().join(path)).ok()?;
        return match bytes.iter().take(8000).any(|b| *b == 0) {
            // It has no text, like a small one.
            true => Some(String::new()),
            false => String::from_utf8(bytes).ok(),
        };
    }
    match files.pinned(&files.commit.to_string(), path) {
        Pinned::Text(text) => Some(text.to_string()),
        _ => None,
    }
}

/// A Python package has one name in capitals or not, and with `-`, `_` or `.`.
fn alike(name: &str) -> String {
    name.to_lowercase().replace(['_', '.'], "-")
}

/// Whether a place in a text is in a comment.
fn in_comment(text: &str, at: usize, mark: &str) -> bool {
    let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
    let before = &text[start..at];
    // An address such as `https://` is no comment.
    let mut marks = before.match_indices(mark);
    if marks.any(|(m, _)| !before[..m].ends_with(':')) {
        return true;
    }
    // A block that is still open. In a pattern such as `src/*` it stands right after a name.
    let block = |m: &usize| {
        text[..*m]
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace)
    };
    let mut blocks = text[..at].rmatch_indices("/*").map(|(m, _)| m);
    let open = blocks.find(block).filter(|_| mark == "//");
    open.is_some_and(|m| !text[m..at].contains("*/"))
}

/// The languages whose imports Undercar finds, by the ending of a file.
#[derive(Clone, Copy, PartialEq)]
enum Language {
    Python,
    Rust,
    Go,
    Script,
}

fn language(path: &str) -> Option<Language> {
    Some(match path.rsplit_once('.')?.1 {
        "py" | "pyi" => Language::Python,
        "rs" => Language::Rust,
        "go" => Language::Go,
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "cts" | "svelte" | "vue"
        | "astro" | "mdx" => Language::Script,
        _ => return None,
    })
}

/// The lines where code imports a package by its name.
fn imports(path: &str, text: &str, package: &str) -> Vec<usize> {
    let Some(language) = language(path) else {
        return Vec::new();
    };
    let name = regex::escape(package);
    // `serde-json` is `serde_json` in code.
    let code = regex::escape(&package.replace('-', "_"));
    let fits = |pattern: &str| regex::Regex::new(pattern).ok();
    let (pattern, mark) = match language {
        Language::Python => {
            // `google-cloud-storage` is `google.cloud.storage`, and others have `_`.
            let code: Vec<_> = package.split(['-', '_', '.']).map(regex::escape).collect();
            let code = code.join("[._]");
            let import = r"import[ \t]+(?:[\w. \t]+,[ \t]*)*";
            let from = r"(?mi)(?:^|[;:])[ \t]*(?:from[ \t]+";
            (format!(r"{from}|{import})({code})\b"), "#")
        }
        Language::Rust => {
            // After `mod log;` or `use crate::log;`, `log::write()` is code from here.
            let own = format!(
                r"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?(?:mod\s+|use\s[^;]*(?:::|[{{,]\s*)){code}\s*[;,{{}}]"
            );
            let own = fits(&own).is_some_and(|own| own.is_match(text));
            let sure = format!(r"\b(?:use|extern crate)\s+(?:::)?({code})\b(?:\s*(?:::|;|as\b))");
            let path = format!(r"(?:^|[^\w:]|[^\w:>]::)({code})::");
            let pattern = match own {
                true => format!(r"(?:^|[^\w:>])::({code})::"),
                false => format!("{path}|{sure}"),
            };
            (pattern, "//")
        }
        Language::Go => (format!(r#""({name})["/]"#), "//"),
        Language::Script => (
            format!(r#"\b(?:from|import|require)\s*\(?\s*['"]({name})['"/]"#),
            "//",
        ),
    };
    let Some(pattern) = fits(&pattern) else {
        return Vec::new();
    };
    let found = pattern.captures_iter(text).filter_map(|c| {
        let at = c.iter().skip(1).flatten().next()?.start();
        (!in_comment(text, at, mark)).then(|| text[..at].matches('\n').count() + 1)
    });
    found.collect()
}

/// The first line that names a package in a way that Undercar does not read, such as
/// `jest.mock("name")`, `pip install name` or a list of another tool.
fn mentions(path: &str, text: &str, package: &str) -> Option<usize> {
    let name: Vec<_> = package.split(['-', '_', '.']).map(regex::escape).collect();
    let name = name.join("[-_.]");
    let file = path.rsplit('/').next().unwrap_or(path);
    let lists = matches!(file, "Pipfile" | "setup.cfg" | "setup.py" | "tox.ini")
        || file.starts_with("environment") && file.ends_with("ml");
    let alone = format!(r"(?:^|[^\w.@/-]){name}(?:[^\w./-]|$)");
    let pattern = match lists {
        true => format!("(?mi){alone}"),
        false => format!(
            r#"(?mi)['"]{name}(?:['"/@=<>~^ \[]|$)|\b(?:install|add)\b[^\n]*?{alone}|^[ \t-]*{name}[ \t]*(?:[=<>~]=|@)"#
        ),
    };
    let at = regex::Regex::new(&pattern).ok()?.find(text)?;
    // The match can begin with the end of the line before.
    let at = at.start() + at.as_str().len() - at.as_str().trim_start().len();
    Some(text[..at].matches('\n').count() + 1)
}

/// Whether a file says nothing about what this project asks for: text for people, and lists of
/// all packages that others ask for.
fn is_beside(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ends = [".md", ".lock", ".lockb", ".sum", ".txt"];
    matches!(
        name,
        "package-lock.json" | "pnpm-lock.yaml" | "npm-shrinkwrap.json"
    ) || ends.iter().any(|e| name.ends_with(e))
}

/// Whether a file is data, such as the words of a language model, where every name stands
/// somewhere. Other large files can ask for a package: a page, a notebook, a script.
fn is_data(path: &str, text: &str) -> bool {
    const LARGE: usize = 200_000;
    text.len() > LARGE && path.ends_with(".json") && !matters(path)
}

/// Whether a file could ask for a package or import it, so that not reading it leaves a doubt.
fn matters(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    language(path).is_some()
        || matches!(
            name,
            "Cargo.toml" | "pyproject.toml" | "package.json" | "go.mod" | "Pipfile"
        )
        || name.contains("requirements") && name.ends_with(".txt")
}

/// How the files stand to a package: where they ask for it, and where code imports it.
fn package(files: &Snapshot, name: &str, there: bool) -> State {
    let (mut lists, mut asked, mut used) = (false, Vec::new(), Vec::new());
    let (mut unread, mut named) = (Vec::new(), Vec::new());
    unread.extend(files.withheld.iter().filter(|p| matters(p)).cloned());
    // Most files never say it, and all other searches take longer.
    let parts: Vec<_> = name.split(['-', '_', '.']).map(regex::escape).collect();
    let says = regex::Regex::new(&format!("(?i){}", parts.join("[-_.]"))).ok();
    let says = |text: &str| says.as_ref().is_none_or(|s| s.is_match(text));
    let notes = files.config.as_ref().map(|c| format!("{}/", c.notes));
    for (path, file) in &files.files {
        if notes.as_ref().is_some_and(|n| path.starts_with(n.as_str())) {
            continue;
        }
        let big;
        let text = match &file.text {
            Ok(text) => &**text,
            Err("larger than 1 MiB") => match large(files, path) {
                Some(text) => {
                    big = text;
                    &big
                }
                None => {
                    unread.extend(matters(path).then(|| path.clone()));
                    continue;
                }
            },
            // What a link leads to is read where it is.
            Err("binary" | "symbolic link" | "another repository") => continue,
            Err(_) => {
                unread.extend(matters(path).then(|| path.clone()));
                continue;
            }
        };
        // A broken list, or a template of one, leaves a doubt only about what it names.
        if !lists_well(path, text) && text.contains(name) {
            unread.push(path.clone());
        }
        let all = packages(path, text);
        lists |= !all.is_empty();
        let python = path.ends_with(".txt") || path.ends_with("pyproject.toml");
        if all.contains(name) || python && all.iter().any(|p| alike(p) == alike(name)) {
            asked.push(path.clone());
            continue;
        }
        if !says(text) {
            continue;
        }
        let lines = imports(path, text, name);
        if lines.is_empty() && !is_beside(path) && !is_data(path, text) {
            named.extend(mentions(path, text, name).map(|line| format!("{path}:{line}")));
        }
        used.extend(lines.into_iter().map(|line| format!("{path}:{line}")));
    }
    match (there, asked.is_empty(), used.is_empty()) {
        (_, true, true) if !lists => {
            State::Unsure("no list of packages that Undercar reads is here".into())
        }
        (true, false, false) => State::Holds,
        (false, false, _) => State::Open(format!("still asked for in {}", places(&asked))),
        (false, true, false) => State::Open(format!("still imported in {}", places(&used))),
        (_, true, _) if !unread.is_empty() => {
            State::Unsure(format!("not found, but not read: {}", places(&unread)))
        }
        (false, true, true) if !named.is_empty() => State::Unsure(format!(
            "no list asks for it, but its name is still in {}",
            places(&named)
        )),
        (false, true, true) => State::Holds,
        (true, true, _) => State::Open("no list of packages asks for it".into()),
        (true, false, true) => State::Unsure(format!(
            "{} asks for it, and no import by that name was found",
            places(&asked)
        )),
    }
}

/// The one test with this name in a file.
fn test(files: &Snapshot, name: &str, path: &str) -> Result<Test, String> {
    let text = files.text(path).ok_or("its file is not here")?;
    let mut all = named::tests(path, text);
    all.retain(|t| t.name == name);
    match all.len() {
        0 => Err("its file has no such test".into()),
        1 => Ok(all.remove(0)),
        _ => Err("its file has several tests with this name".into()),
    }
}

/// The first places, and how many more there are.
fn places(all: &[String]) -> String {
    let first = all[..all.len().min(PLACES)].join(", ");
    match all.len() {
        n if n > PLACES => format!("{}, such as {first}", count(n, "place")),
        _ => first,
    }
}

impl Promise {
    /// A path that has to be gone, as far as a commit can tell whether it ever was there.
    fn gone(&self) -> Option<&str> {
        match &self.what {
            What::File(place) if !self.there => Some(place),
            _ => None,
        }
    }

    /// Compares it with the files. Whether a path that is gone ever was there needs the history,
    /// which only `check` reads.
    fn state(&self, files: &Snapshot) -> State {
        // A plan names what has to go, so notes never count as a place where it still is.
        let notes = files.config.as_ref().map(|c| format!("{}/", c.notes));
        let notes = |p: &str| {
            let inside = notes.as_ref().is_some_and(|n| p.starts_with(n.as_str()));
            inside || Code::of_file(p).is_some()
        };
        let all = files.files.keys().map(String::as_str);
        let (words, place) = match &self.what {
            What::Text(words, place) => (words, place.as_deref()),
            What::Package(name) => return package(files, name, self.there),
            What::Test(name, path) => {
                return match test(files, name, path) {
                    Ok(_) => State::Unsure("undercar task done runs it".into()),
                    Err(why) => State::Open(why),
                };
            }
            What::File(place) => {
                let withheld = files.withheld.iter().map(String::as_str);
                let there = files_at(place, all.chain(withheld));
                return match (self.there, there.is_empty()) {
                    (true, false) | (false, true) => State::Holds,
                    (true, true) => State::Open("no such file".into()),
                    (false, false) => {
                        let there: Vec<_> = there.iter().map(|p| (*p).to_owned()).collect();
                        State::Open(format!("still there: {}", places(&there)))
                    }
                };
            }
        };
        let within: Vec<_> = match place {
            Some(place) => files_at(place, all),
            None => all.filter(|p| !notes(p)).collect(),
        };
        // New files whose names suggest a secret are not read.
        let withheld = files.withheld.iter().map(String::as_str);
        let withheld = match place {
            Some(place) => files_at(place, withheld),
            None => withheld.collect(),
        };
        if within.is_empty() && withheld.is_empty() {
            let place = place.unwrap_or("this repository");
            return match self.there {
                true => State::Open(format!("{place} has no file")),
                false => State::Unsure(format!(
                    "{place} has no file, so nothing was searched. Is the path right?"
                )),
            };
        }
        let mut unread: Vec<_> = withheld.into_iter().map(str::to_owned).collect();
        let mut hits = Vec::new();
        for path in within {
            let mut add = |text: &str| {
                let lines = found(text, words).into_iter();
                hits.extend(lines.map(|line| format!("{path}:{line}")));
            };
            match &files.files[path].text {
                Ok(text) => add(text),
                Err("binary") => {}
                // What it leads to is searched where it is, or is no code of this repository. In a
                // named place it can be the part that matters.
                Err("symbolic link" | "another repository") if place.is_none() => {}
                Err("larger than 1 MiB") => match large(files, path) {
                    Some(text) => add(&text),
                    None => unread.push(path.to_owned()),
                },
                Err(_) => unread.push(path.to_owned()),
            }
        }
        match (self.there, hits.is_empty(), unread.is_empty()) {
            (true, false, _) | (false, true, true) => State::Holds,
            (false, false, _) => State::Open(format!("still in {}", places(&hits))),
            (true, true, true) => State::Open("not found".into()),
            (_, true, false) => {
                State::Unsure(format!("not found, but not read: {}", places(&unread)))
            }
        }
    }
}

/// Every note that promises something about the code and still counts.
fn plans(files: &Snapshot) -> impl Iterator<Item = (&str, Header, Vec<Line>)> {
    let notes = files.texts().filter(|(p, _)| Code::of_file(p).is_some());
    notes.filter_map(|(path, text)| {
        let lines = lines(text);
        if !lines.iter().any(|l| l.promise.is_some()) || role(files, path) != Role::Note {
            return None;
        }
        Some((path, Header::parse(text).ok()?.0, lines))
    })
}

/// What `check` says about all of them. With the version where the work began, only what the change since then
/// finished or undid.
pub(crate) fn check(files: &Snapshot, since: Option<&Snapshot>) -> String {
    let mut plans = plans(files).peekable();
    if plans.peek().is_none() {
        return String::new();
    }
    if let Some(then) = since {
        return changed(files, then, plans);
    }
    let plans: Vec<_> = plans.collect();
    let name = files.main();
    let main = name
        .as_ref()
        .and_then(|commit| Some((commit, Snapshot::at_in(files.root(), commit).ok()?)));
    // A plan with a slip of the pen in a path must not look finished.
    let promises = plans.iter().flat_map(|(_, _, lines)| lines);
    let promises = promises.filter_map(|l| l.promise.as_ref()?.as_ref().ok());
    let gone = promises.filter(|p| p.state(files) == State::Holds);
    let gone: BTreeSet<_> = gone.filter_map(Promise::gone).collect();
    let known = history::known(files, main.as_ref().map(|(_, m)| m.commit), gone);
    let shallow = !matches!(files.repository().is_shallow(), Ok(false));
    let mut out = String::from("\nPLANS. What notes promise about the code, compared with it");
    let _ = match &main {
        Some((commit, _)) => writeln!(
            out,
            " here and on the main branch at the last fetch ({commit})"
        ),
        None if name.is_some() => writeln!(out, " here. The main branch could not be read"),
        None => writeln!(out, " here. No main branch was fetched to compare with"),
    };
    for (path, header, lines) in &plans {
        let (mut all, mut here, mut merged, mut people) = (0, 0, 0, 0);
        let mut rest = String::new();
        for line in lines {
            let promise = match &line.promise {
                None => {
                    people += usize::from(!line.ticked);
                    continue;
                }
                Some(Err(())) => {
                    let _ = writeln!(rest, "      not understood: {}. {FORM}", line.text);
                    continue;
                }
                Some(Ok(promise)) => promise,
            };
            all += 1;
            let there = main.as_ref().map(|(_, m)| promise.state(m));
            let on_main = there == Some(State::Holds);
            merged += usize::from(on_main);
            let (label, why) = match (promise.state(files), there) {
                (State::Holds, _) if promise.gone().is_some_and(|p| !known.contains(p)) => {
                    // It holds on the main branch only in the same empty way.
                    merged -= usize::from(on_main);
                    let why = match shallow {
                        true => "it is not here, but this clone lacks older commits",
                        false => "no commit here ever had it. Is the path right?",
                    };
                    ("not sure", why.to_owned())
                }
                (State::Holds, there) => {
                    here += 1;
                    match there {
                        None | Some(State::Holds) => continue,
                        Some(State::Open(_)) => {
                            ("only here, not on the main branch", String::new())
                        }
                        Some(State::Unsure(why)) => ("here, but not sure on the main branch", why),
                    }
                }
                (State::Open(why), _) if on_main => ("only on the main branch", why),
                (State::Open(why), _) if line.ticked => ("ticked off, but not so", why),
                (State::Open(why), _) => ("not yet", why),
                (State::Unsure(why), _) => ("not sure", why),
            };
            let _ = write!(rest, "      {label}: {}", line.text);
            let _ = match why.is_empty() {
                true => writeln!(rest),
                false => writeln!(rest, " ({why})"),
            };
        }
        let _ = write!(
            out,
            "  {path} \"{}\": {here} of {all} hold here",
            header.title
        );
        if main.is_some() {
            let _ = write!(out, ", {merged} on the main branch");
        }
        if people > 0 {
            let _ = write!(out, ". {people} more only a person or a test can tell");
        }
        let _ = writeln!(out, "\n{}", rest.trim_end_matches('\n'));
        if rest.is_empty() {
            // The line above ends with an empty one.
            out.pop();
        }
    }
    out
}

fn changed<'a>(
    files: &Snapshot,
    then: &Snapshot,
    plans: impl Iterator<Item = (&'a str, Header, Vec<Line>)>,
) -> String {
    let (mut undone, mut done) = (String::new(), String::new());
    for (path, _, lines) in plans {
        for line in lines {
            let Some(Ok(promise)) = line.promise else {
                continue;
            };
            let _ = match (promise.state(then), promise.state(files)) {
                (State::Holds, State::Open(why)) => {
                    writeln!(undone, "  {path}: {} ({why})", line.text)
                }
                (State::Holds, State::Unsure(why)) => {
                    writeln!(undone, "  {path}: {} (not sure any more: {why})", line.text)
                }
                (State::Open(_), State::Holds) => writeln!(done, "  {path}: {}", line.text),
                _ => continue,
            };
        }
    }
    let mut out = String::new();
    if !undone.is_empty() {
        let _ = write!(
            out,
            "\nUNDONE. These held before your change. Repair it, or correct the plan with a person's yes\n{undone}"
        );
    }
    if !done.is_empty() {
        let _ = write!(out, "\nDONE by this change, as planned\n{done}");
    }
    out
}

/// What a task still has to meet, for an agent that works on it, and how many of its promises
/// about the code hold already.
pub(crate) fn open(files: &Snapshot, path: &str) -> (Vec<String>, usize) {
    let lines = files.text(path).map(lines).unwrap_or_default();
    let (mut open, mut hold) = (Vec::new(), 0);
    for line in lines {
        match &line.promise {
            Some(Ok(promise)) => match promise.state(files) {
                State::Holds => hold += 1,
                State::Open(why) => open.push(format!("{} ({why})", line.text)),
                State::Unsure(why) => open.push(format!("{} (not sure: {why})", line.text)),
            },
            Some(Err(())) => open.push(format!("{} (not understood. {FORM})", line.text)),
            None if line.ticked => {}
            None => open.push(line.text.replace('`', "")),
        }
    }
    (open, hold)
}

/// Whether a note has such a list.
pub(crate) fn listed(note: &str) -> bool {
    !lines(note).is_empty()
}

/// What shows that a task is done.
#[derive(Default)]
pub(crate) struct Proof {
    /// What is still missing.
    pub open: Vec<String>,
    /// How many lines the files or a test prove.
    pub checked: usize,
    /// How many lines only have a tick, because nothing else can tell.
    pub ticked: usize,
    /// How many sentences have a tick and name a test that passes. Whether the test shows what the
    /// sentence says, only the tick tells.
    pub passed: usize,
    /// Lines whose test nothing here could run, so that only a tick and words stand for them.
    pub not_run: Vec<String>,
}

/// Compares a task with the files and runs the tests that it names. `told` if whoever asks also
/// says what shows it, which the note keeps. Only then can a tick stand for a test that nothing
/// here can run.
pub(crate) fn prove(files: &Snapshot, path: &str, told: bool, limit: Duration) -> Proof {
    let lines = files.text(path).map(lines).unwrap_or_default();
    let mut out = Proof::default();
    let gone = lines
        .iter()
        .filter_map(|l| l.promise.as_ref()?.as_ref().ok()?.gone());
    let known = history::known(files, None, gone.collect());
    let mut tests = Vec::new();
    let unsure = |out: &mut Proof, line: &Line, why: &str| match line.ticked {
        true => out.ticked += 1,
        false => out.open.push(format!(
            "{} (not sure: {why}. Look yourself, then tick it off with [x])",
            line.text
        )),
    };
    for line in &lines {
        let promise = match &line.promise {
            None if line.ticked => {
                out.ticked += 1;
                continue;
            }
            None => {
                out.open.push(format!("{} ({TICK})", line.text));
                continue;
            }
            Some(Err(())) => {
                out.open
                    .push(format!("{} (not understood. {FORM})", line.text));
                continue;
            }
            Some(Ok(promise)) => promise,
        };
        if let What::Test(name, path) = &promise.what
            && let Ok(test) = test(files, name, path)
        {
            tests.push(((line, promise.loose), test));
            continue;
        }
        match promise.state(files) {
            State::Holds if promise.gone().is_some_and(|p| !known.contains(p)) => {
                unsure(&mut out, line, "no commit here ever had it");
            }
            State::Holds => out.checked += 1,
            State::Open(why) => out.open.push(format!("{} ({why})", line.text)),
            State::Unsure(why) => unsure(&mut out, line, &why),
        }
    }
    let (lines, tests): (Vec<_>, Vec<_>) = tests.into_iter().unzip();
    let said = named::run(files, &tests, Instant::now() + limit, &Away::default());
    for ((line, loose), said) in lines.into_iter().zip(said) {
        let why = match said {
            Said::Passed if loose && !line.ticked => format!("its test passes, {TICK}"),
            Said::Passed if loose => {
                out.passed += 1;
                continue;
            }
            Said::Passed => {
                out.checked += 1;
                continue;
            }
            Said::Unknown(_) if told && line.ticked => {
                out.ticked += 1;
                out.not_run.push(line.text.clone());
                continue;
            }
            Said::Unknown(why) => format!(
                "Undercar can't run it: {why}. Run it yourself, tick it off with [x] and add --proof with what it said"
            ),
            Said::Failed(why) => format!("it fails: {why}"),
            Said::Skipped => "it is skipped".into(),
            Said::DidNotRun(why) => format!("it did not run: {why}"),
        };
        out.open.push(format!("{} ({why})", line.text));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_exact_form_is_a_promise() {
        for good in [
            "no text `a b` in `src/**`",
            "text `a`.",
            "No text `a`",
            "no file `src/old.rs`",
            "file `docs`",
            "no package `pg`",
            "package `@scope/name`.",
            "test `it stops` in `src/pump.test.ts`",
            "Test: `a` in `b`",
            "The test `a` in `b` passes",
            "A test fails without the change: `a` in `b`.",
            "test `a` in `b`, which fails without the change",
        ] {
            assert!(matches!(promise(good), Some(Ok(_))), "{good}");
        }
        for wrong in [
            "no text `a` in src",
            "no file `a` in `b`",
            "file `a` and `b`",
            "text ``",
            "no text `a`, `b`",
            "no file src/old.rs",
            "no text old in src/**",
            "no file `../a`",
            "no file `a.{ts,js}`",
            "no package `a b`",
            "package `a` in `b`",
            "test `a`",
            "tests `a` in `b` and `c` in `d`",
            "The tests `a` and `c` in `b`",
            "The test `a` in `../b` passes",
            "no test `a` in `b`",
        ] {
            assert!(matches!(promise(wrong), Some(Err(()))), "{wrong}");
        }
        for other in [
            "The pump is quiet",
            "no text is lost",
            "file the report",
            "No file changes.",
            "File ticket",
            "package the release",
            "test the release",
            "The button `test` in `b` is red",
        ] {
            assert!(promise(other).is_none(), "{other}");
        }
    }

    #[test]
    fn an_import_names_its_package() {
        for (path, line, name) in [
            ("a.ts", "import { Pool } from 'pg';", "pg"),
            ("a.ts", "} from \"@scope/name/sub\"", "@scope/name"),
            ("a.js", "const pg = require('pg')", "pg"),
            ("a.py", "    from requests.auth import Auth", "requests"),
            ("a.py", "import os, requests", "requests"),
            ("a.rs", "    let x = serde_json::json!(1);", "serde-json"),
            ("a.rs", "use anyhow;", "anyhow"),
            ("a.go", "\t\"example.org/a/v2\"", "example.org/a"),
            ("a.ts", "await import(\n  'pg')", "pg"),
            ("a.ts", "get('https://a.b'); import 'pg'", "pg"),
            ("a.rs", "use ::anyhow::Result;", "anyhow"),
            ("a.py", "import os; import requests", "requests"),
            ("a.py", "try: import requests", "requests"),
        ] {
            assert!(!imports(path, line, name).is_empty(), "{line}");
        }
        for (path, line, name) in [
            ("a.ts", "import { Pool } from 'pg-pool';", "pg"),
            ("a.ts", "import x from './pg';", "pg"),
            ("a.ts", "log('pg');", "pg"),
            ("a.py", "import requests_mock", "requests"),
            ("a.py", "from .requests import a", "requests"),
            ("a.rs", "crate::json::read()", "json"),
            ("a.rs", "my_json::read()", "json"),
            ("a.md", "use json::a", "json"),
            ("a.ts", "const a = 1; // import 'pg' later", "pg"),
            ("a.ts", "/* import 'pg' */", "pg"),
            ("a.ts", "throw new Error(\"import of 'pg' failed\")", "pg"),
            ("a.rs", "a::json::read()", "json"),
            ("a.py", "x = 1  # see: import requests", "requests"),
        ] {
            assert!(imports(path, line, name).is_empty(), "{line}");
        }
    }

    #[test]
    fn words_are_found_only_where_they_stand_alone() {
        assert_eq!(found("old\nolder\n(old) old\n_old\nbold", "old"), [1, 3]);
        assert_eq!(found("a \"pg\": 1\npg", "\"pg\""), [1]);
        assert_eq!(found("é.old\n.old.x", ".old"), [1, 2]);
        assert_eq!(found("xa.a.a", "a.a"), [1]);
    }

    #[test]
    fn a_path_means_what_it_says() {
        let all = ["app/[id]/page.tsx", "app/i/x.ts", "src/old.rs"];
        for (place, want) in [
            ("app/[id]/**", &all[..1]),
            ("app/[id]", &all[..1]),
            ("app/[id]/*.tsx", &all[..1]),
            ("app/[id]/page.tsx", &all[..1]),
            ("**/*.rs", &all[2..]),
            ("src", &all[2..]),
            ("sr*", &all[2..]),
            ("app/[i]/x.ts", &[]),
        ] {
            assert_eq!(files_at(place, all.into_iter()), want, "{place}");
        }
        for same in [
            "src//old.rs",
            "src/./old.rs",
            "./src/old.rs/",
            "/src/old.rs",
        ] {
            assert_eq!(path(same).as_deref(), Some("src/old.rs"));
        }
    }
}
