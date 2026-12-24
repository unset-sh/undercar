//! Finds references in files, says where each one leads now, and whether its text is still there.
//! Nothing here touches Git or the disk: a [`Source`] supplies the files.
use crate::{codes, symbols};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use pulldown_cmark::{CodeBlockKind, Event, LinkType, Options, Parser, Tag, TagEnd};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt,
    ops::RangeInclusive,
    rc::Rc,
};

/// First and last line, counted from 1.
pub type Lines = (usize, usize);

#[derive(Clone, Debug)]
pub enum Pinned {
    Text(Rc<str>),
    /// The commit is here, but it has no such text file.
    NoFile,
    /// The commit is not in this repository's local objects.
    Unavailable,
}

pub trait Source {
    /// `owner/repository`, as links write it.
    fn name(&self) -> &str;
    /// Every file with readable text, in a fixed order.
    fn texts(&self) -> Box<dyn Iterator<Item = (&str, &str)> + '_>;
    fn text(&self, path: &str) -> Option<&str>;
    /// Whether a file or folder exists, readable or not.
    fn exists(&self, path: &str) -> bool;
    fn pinned(&self, commit: &str, path: &str) -> Pinned;
    /// Connected repositories, which links may lead into and come from.
    fn others(&self) -> Vec<&Self> {
        Vec::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// A file that a note is about, by its `files`.
    Files,
    /// A test that guards a note, by its `checked_by`.
    Checks,
    Replaced,
    Header,
    Text,
    Cell,
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Files => "files",
            Self::Checks => "checked_by",
            Self::Replaced => "replaced_by",
            Self::Header => "header",
            Self::Text => "text",
            Self::Cell => "cell",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pin {
    pub repo: String,
    pub commit: String,
    pub path: String,
    pub lines: Option<Lines>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Note(String),
    Path(String),
    /// An entry of `files` or `checked_by`, which can stand for many files.
    Files(String),
    Lines(String, Lines),
    Pin(Pin),
}

/// A citation as it is written. It depends on this file's text only.
#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
    pub line: usize,
    pub origin: Origin,
    pub target: Target,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trust {
    /// An ordinary link, which names no commit to compare with.
    Unpinned,
    /// The same text is at the same place.
    Exact,
    /// The same text is at exactly one other place.
    Moved,
    /// The file exists. The text does not, or it now appears more than once.
    Changed,
    /// The file and the text are both absent.
    Gone,
    /// The pinned text is not available here, so nothing can be said.
    Unverified,
    /// Nothing exists under this name.
    Missing,
}

impl fmt::Display for Trust {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Unpinned => "not pinned",
            Self::Exact => "exact",
            Self::Moved => "moved",
            Self::Changed => "changed",
            Self::Gone => "gone",
            Self::Unverified => "unverified",
            Self::Missing => "missing",
        })
    }
}

/// A reference with the place it leads to in these files.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Link {
    pub from: String,
    pub line: usize,
    pub origin: Origin,
    /// A path. For a missing note, its code.
    pub to: String,
    /// Where the cited lines are now, if that is known.
    pub lines: Option<Lines>,
    pub trust: Trust,
    pub pin: Option<Pin>,
}

#[derive(Deserialize)]
struct Header {
    #[serde(default)]
    files: Texts,
    #[serde(default)]
    checked_by: Texts,
    #[serde(default)]
    replaced_by: Texts,
    #[serde(default, alias = "related")]
    based_on: Vec<String>,
    #[serde(default)]
    code_refs: Vec<CodeRef>,
    #[serde(default)]
    sources: Vec<Web>,
}

#[derive(Deserialize)]
struct CodeRef {
    repository: String,
    revision: String,
    path: String,
    lines: Lines,
}

#[derive(Deserialize)]
struct Web {
    url: Option<String>,
}

/// The bytes of a part of an address that need no escape.
const PLAIN: AsciiSet = NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');
const PATH: AsciiSet = PLAIN.remove(b'/');

/// Percent-decodes a link target. A broken escape stays as written and then fails to resolve.
pub fn decode(raw: &str) -> String {
    percent_decode_str(raw).decode_utf8_lossy().into_owned()
}

/// A text as one part of an address, such as the value of a query.
pub(crate) fn encode(text: &str) -> String {
    utf8_percent_encode(text, &PLAIN).to_string()
}

/// A path in an address, with its slashes.
pub(crate) fn encode_path(path: &str) -> String {
    utf8_percent_encode(path, &PATH).to_string()
}

/// Reads a GitHub link to a file at a fixed commit.
pub fn parse_pin(url: &str) -> Option<Pin> {
    let rest = url.strip_prefix("https://github.com/")?;
    let (rest, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let rest = rest.split('?').next()?;
    let mut parts = rest.splitn(5, '/');
    let (owner, name, view) = (parts.next()?, parts.next()?, parts.next()?);
    let (commit, path) = (parts.next()?, parts.next()?);
    let hex = commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit());
    if !hex || !matches!(view, "blob" | "blame" | "raw") || path.is_empty() {
        return None;
    }
    let number = |s: &str| -> Option<usize> {
        let digits = s.strip_prefix('L')?.split('C').next()?;
        digits.parse().ok().filter(|n| *n > 0)
    };
    let (start, end) = fragment.split_once('-').unwrap_or((fragment, fragment));
    let lines = number(start).zip(number(end)).filter(|(a, b)| a <= b);
    Some(Pin {
        repo: format!("{owner}/{name}"),
        commit: commit.to_ascii_lowercase(),
        path: decode(path),
        lines,
    })
}

/// Reads `src/main.rs:40-64` or `src/main.rs:40`.
pub fn parse_lines(raw: &str) -> Option<(&str, Lines)> {
    let (path, range) = raw.rsplit_once(':')?;
    let (start, end) = range.split_once(['-', '–']).unwrap_or((range, range));
    let lines = (start.parse().ok()?, end.parse().ok()?);
    (!path.is_empty() && lines.0 > 0 && lines.0 <= lines.1).then_some((path, lines))
}

/// Joins a relative link to the folder of the file it is in. `None` if it leaves the repository.
pub fn join(from: &str, link: &str) -> Option<String> {
    let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    for part in link.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The references in one file, and whether its header could be read.
pub fn extract(path: &str, text: &str) -> (Vec<Reference>, bool) {
    let (mut out, mut readable) = (Vec::new(), true);
    let starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(i, _)| i + 1))
        .collect();
    let line = |at: usize| starts.partition_point(|s| *s <= at);
    let extension = path.rsplit_once('.').map_or("", |(_, e)| e);
    // Lines whose codes are not links: examples, and names that are only kept as history.
    let mut quiet: Vec<RangeInclusive<usize>> = Vec::new();
    match extension {
        "md" => {
            let options = Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
                | Options::ENABLE_TABLES
                | Options::ENABLE_FOOTNOTES
                | Options::ENABLE_TASKLISTS
                | Options::ENABLE_STRIKETHROUGH;
            for (event, span) in Parser::new_ext(text, options).into_offset_iter() {
                match event {
                    Event::Start(Tag::MetadataBlock(_)) if span.start == 0 => {
                        let end = line(span.end.saturating_sub(1));
                        quiet.push(1..=end);
                        let raw = text[span].trim_end().trim_end_matches("---");
                        match serde_saphyr::from_str::<Header>(raw) {
                            Ok(header) => header_references(header, text, end, &mut out),
                            Err(_) => readable = false,
                        }
                    }
                    Event::Start(Tag::Link {
                        link_type: LinkType::Email,
                        ..
                    }) => {}
                    Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => {
                        let target = if let Some(pin) = parse_pin(&dest_url) {
                            Target::Pin(pin)
                        } else {
                            let file = dest_url.split(['#', '?']).next().unwrap_or_default();
                            if file.is_empty() || file.contains(':') || file.starts_with('/') {
                                continue;
                            }
                            // A link that leaves the repository leads to nothing in it.
                            let file = decode(file);
                            Target::Path(join(path, &file).unwrap_or(file))
                        };
                        out.push(Reference {
                            line: line(span.start),
                            origin: Origin::Text,
                            target,
                        });
                    }
                    Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_)))
                    | Event::End(TagEnd::CodeBlock) => {
                        quiet.push(line(span.start)..=line(span.end.max(1) - 1));
                    }
                    _ => {}
                }
            }
        }
        "csv" => {
            for (i, row) in text.lines().enumerate() {
                let words = row.split([',', ';', '"', ' ', '\t', '|']);
                for (file, lines) in words.filter_map(parse_lines) {
                    out.push(Reference {
                        line: i + 1,
                        origin: Origin::Cell,
                        target: Target::Lines(file.to_owned(), lines),
                    });
                }
            }
        }
        // Generated, and long.
        "lock" => return (out, readable),
        _ => {}
    }
    let origin = match extension {
        "csv" => Origin::Cell,
        _ => Origin::Text,
    };
    for (at, code) in codes::find(text) {
        let line = line(at);
        // The code inside a pinned link is the name the note had then.
        let word = text[..at].rsplit(|c: char| c.is_whitespace() || c == '(');
        let in_url = word.into_iter().next().is_some_and(|w| w.contains("://"));
        if !in_url && !quiet.iter().any(|q| q.contains(&line)) {
            let target = Target::Note(code.to_string());
            out.push(Reference {
                line,
                origin,
                target,
            });
        }
    }
    out.sort_by_key(|r| (r.line, r.origin));
    (out, readable)
}

/// A list of texts, or whatever a page of another tool means by the same field.
#[derive(Deserialize)]
#[serde(untagged)]
enum Texts {
    One(String),
    Many(Vec<String>),
    Other(serde::de::IgnoredAny),
}

impl Default for Texts {
    fn default() -> Self {
        Self::Many(Vec::new())
    }
}

impl Texts {
    fn list(self) -> Vec<String> {
        match self {
            Self::One(text) => vec![text],
            Self::Many(all) => all,
            Self::Other(_) => Vec::new(),
        }
    }
}

fn header_references(header: Header, text: &str, end: usize, out: &mut Vec<Reference>) {
    let head: usize = text.split_inclusive('\n').take(end).map(str::len).sum();
    let head = &text[..head];
    let field = |name: &str| head.find(name).unwrap_or_default();
    // Two entries may cite one file, so each search starts where the last one ended.
    let next = |at: &mut usize, needle: &str| {
        if let Some(i) = head[*at..].find(needle) {
            *at += i + needle.len();
        }
        head[..*at].matches('\n').count() + 1
    };
    for (name, origin, entries) in [
        ("\nfiles:", Origin::Files, header.files.list()),
        ("\nchecked_by:", Origin::Checks, header.checked_by.list()),
    ] {
        let mut at = field(name);
        for entry in entries {
            let line = next(&mut at, &entry);
            let target = Target::Files(entry);
            out.push(Reference {
                line,
                origin,
                target,
            });
        }
    }
    for code in header.replaced_by.list() {
        out.push(Reference {
            line: next(&mut field("\nreplaced_by:"), &code),
            origin: Origin::Replaced,
            target: Target::Note(code),
        });
    }
    let mut push = |line, target| {
        out.push(Reference {
            line,
            origin: Origin::Header,
            target,
        });
    };
    // Old commits say `related`.
    let mut at = field("\nbased_on:").max(field("\nrelated:"));
    for code in header.based_on {
        push(next(&mut at, &code), Target::Note(code));
    }
    let mut at = field("\nsources:");
    for source in header.sources.into_iter().filter_map(|s| s.url) {
        let line = next(&mut at, &source);
        if let Some(pin) = parse_pin(&source) {
            push(line, Target::Pin(pin));
        }
    }
    let mut at = field("\ncode_refs:");
    for r in header.code_refs {
        next(&mut at, "path:");
        let pin = Pin {
            repo: r.repository,
            commit: r.revision,
            path: r.path,
            lines: Some(r.lines),
        };
        push(next(&mut at, &pin.path), Target::Pin(pin));
    }
}

impl Origin {
    /// Whether it names a note by its code, which has nothing to do with the code here.
    pub fn names_note(self) -> bool {
        matches!(self, Self::Header | Self::Replaced)
    }

    /// Whether a note's header says it, and not its text.
    pub fn in_header(self) -> bool {
        !matches!(self, Self::Text | Self::Cell)
    }
}

/// The files that an entry of `files` stands for: a path, a folder, or a pattern in which `*`
/// stays in one folder and `**` does not.
pub fn matching<'a>(entry: &str, paths: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    use gix::glob::{wildmatch, wildmatch::Mode};
    let folder = format!("{}/", entry.trim_end_matches('/'));
    let pattern = entry.contains(['*', '?', '[']);
    let fits = |path: &&str| {
        *path == entry
            || path.starts_with(&folder)
            || pattern && wildmatch(entry.into(), (*path).into(), Mode::NO_MATCH_SLASH_LITERAL)
    };
    paths.filter(fits).collect()
}

/// The places that an entry of `files` or `checked_by` leads to. Empty if there is none, or if
/// two functions of the file have the name.
fn governed<S: Source>(source: &S, entry: &str) -> Vec<(String, Option<Lines>)> {
    if let Some((path, name)) = entry.rsplit_once('#') {
        let found = source.text(path).and_then(|t| symbols::symbols(path, t));
        let found = found.and_then(Result::ok).unwrap_or_default();
        let mut found = found.iter().filter(|s| s.name == name);
        return match (found.next(), found.next()) {
            (Some(only), None) => vec![(path.to_owned(), Some(only.lines))],
            _ => Vec::new(),
        };
    }
    let found = matching(entry, source.texts().map(|(p, _)| p));
    // A file that is no text can be named, but not found by a pattern.
    if found.is_empty() && source.exists(entry) {
        return vec![(entry.to_owned(), None)];
    }
    found.into_iter().map(|p| (p.to_owned(), None)).collect()
}

/// Where the file of a note, or a data file beside it, is under another name.
fn renamed<S: Source>(
    source: &S,
    notes: &BTreeMap<String, Vec<String>>,
    path: &str,
) -> Option<String> {
    let code = codes::Code::of_file(path)?;
    let (_, ending) = path.rsplit_once('.')?;
    if ending == "md" {
        return match notes.get(&code.to_string()).map(Vec::as_slice) {
            Some([only]) => Some(only.clone()),
            _ => None,
        };
    }
    let same = |p: &&str| {
        codes::Code::of_file(p).as_ref() == Some(&code)
            && p.rsplit_once('.').is_some_and(|(_, e)| e == ending)
    };
    let mut found = source.texts().map(|(p, _)| p).filter(same);
    match (found.next(), found.next()) {
        (Some(only), None) => Some(only.to_owned()),
        _ => None,
    }
}

/// Every link in these files, seen from both ends.
pub struct Index {
    /// Sorted by source file and line.
    pub links: Vec<Link>,
    /// Links to these files from connected repositories.
    pub incoming: Vec<Link>,
    /// Notes by their code, with earlier codes included.
    pub notes: BTreeMap<String, Vec<String>>,
    /// Markdown files whose header could not be read for links.
    pub unreadable: Vec<String>,
    /// Codes in running text that name no note, such as examples.
    pub unknown_codes: usize,
}

/// The places where a run of lines occurs in a text.
fn places(text: &str, want: &[&str]) -> Vec<Lines> {
    let have: Vec<&str> = text.lines().collect();
    let runs = have.windows(want.len()).enumerate();
    runs.filter(|(_, run)| *run == want)
        .map(|(i, _)| (i + 1, i + want.len()))
        .collect()
}

type LineIndex<'a> = HashMap<&'a str, Vec<(&'a str, usize)>>;

/// How answers write a file of another repository.
pub fn abroad(repo: &str, path: &str) -> String {
    format!("{repo}//{path}")
}

struct Tracker<'a, S: Source> {
    source: &'a S,
    others: Vec<Tracker<'a, S>>,
    /// Built once, and only if a cited text has left its file.
    by_line: std::cell::OnceCell<LineIndex<'a>>,
}

impl<'a, S: Source> Tracker<'a, S> {
    /// The same lines in other files of the same kind. A note that quotes code is not its new home.
    fn elsewhere(&self, path: &str, want: &[&str]) -> Vec<(&'a str, Lines)> {
        // A bracket or an empty line proves nothing.
        let letters = want.iter().flat_map(|l| l.chars());
        if letters.filter(|c| c.is_alphanumeric()).count() < 8 {
            return Vec::new();
        }
        let extension = |path: &str| path.rsplit_once('.').map(|(_, e)| e.to_owned());
        let kind = extension(path);
        let index = self.by_line.get_or_init(|| {
            let mut index: LineIndex = HashMap::new();
            for (path, text) in self.source.texts() {
                for (i, line) in text.lines().enumerate() {
                    index.entry(line).or_default().push((path, i));
                }
            }
            index
        });
        // The rarest line leaves the fewest places to compare.
        let rarest = want.iter().enumerate();
        let Some((offset, hits)) = rarest
            .map(|(i, l)| (i, index.get(l).map_or(&[][..], Vec::as_slice)))
            .min_by_key(|(_, hits)| hits.len())
        else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let others = hits.iter().filter(|(file, _)| *file != path);
        for (file, at) in others.filter(|(file, _)| extension(file) == kind) {
            let Some(start) = at.checked_sub(offset) else {
                continue;
            };
            let text = self.source.text(file).unwrap_or_default();
            let run = text.lines().skip(start).take(want.len());
            if run.eq(want.iter().copied()) {
                found.push((*file, (start + 1, start + want.len())));
            }
        }
        found
    }

    /// Where a pinned citation leads now.
    fn follow(&self, pin: &Pin) -> (Trust, String, Option<Lines>) {
        let stay = |trust| (trust, pin.path.clone(), None);
        if !pin.repo.eq_ignore_ascii_case(self.source.name()) {
            let is = |t: &&Tracker<S>| pin.repo.eq_ignore_ascii_case(t.source.name());
            let (trust, path, lines) = match self.others.iter().find(is) {
                Some(there) => there.follow(pin),
                None => stay(Trust::Unverified),
            };
            return (trust, abroad(&pin.repo, &path), lines);
        }
        let here = self.source.exists(&pin.path);
        let then = match self.source.pinned(&pin.commit, &pin.path) {
            Pinned::Text(text) => text,
            _ => return stay(Trust::Unverified),
        };
        let now = self.source.text(&pin.path);
        let Some(lines) = pin.lines else {
            return stay(match here {
                true if now == Some(&then) => Trust::Exact,
                true => Trust::Changed,
                false => Trust::Gone,
            });
        };
        let want: Vec<&str> = then
            .lines()
            .skip(lines.0 - 1)
            .take(lines.1 + 1 - lines.0)
            .collect();
        if want.len() != lines.1 + 1 - lines.0 {
            // The citation was wrong when it was written.
            return stay(Trust::Unverified);
        }
        let found = now.map(|text| places(text, &want)).unwrap_or_default();
        if found.contains(&lines) {
            return (Trust::Exact, pin.path.clone(), Some(lines));
        }
        match found[..] {
            [only] => return (Trust::Moved, pin.path.clone(), Some(only)),
            [] => {}
            _ => return stay(Trust::Changed),
        }
        match self.elsewhere(&pin.path, &want)[..] {
            [(file, lines)] => (Trust::Moved, file.to_owned(), Some(lines)),
            _ if here => stay(Trust::Changed),
            _ => stay(Trust::Gone),
        }
    }
}

impl Index {
    pub fn build<S: Source>(source: &S) -> Self {
        let mut notes: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (path, text) in source.texts().filter(|(p, _)| p.ends_with(".md")) {
            if let Ok((header, _)) = crate::header::Header::parse(text) {
                for code in std::iter::once(header.code).chain(header.was) {
                    notes.entry(code).or_default().push(path.to_owned());
                }
            }
        }
        let others = source.others().into_iter().map(|source| Tracker {
            source,
            others: Vec::new(),
            by_line: Default::default(),
        });
        let tracker = Tracker {
            source,
            others: others.collect(),
            by_line: Default::default(),
        };
        let mut incoming = Vec::new();
        let ours = source.name().to_ascii_lowercase();
        for there in source.others() {
            for (path, text) in there.texts() {
                // Most files never name this repository, and reading them all is slow.
                if !text.to_ascii_lowercase().contains(&ours) {
                    continue;
                }
                for r in extract(path, text).0 {
                    let Target::Pin(pin) = r.target else { continue };
                    if pin.repo.eq_ignore_ascii_case(source.name()) {
                        let (trust, to, lines) = tracker.follow(&pin);
                        incoming.push(Link {
                            from: abroad(there.name(), path),
                            line: r.line,
                            origin: r.origin,
                            to,
                            lines,
                            trust,
                            pin: Some(pin),
                        });
                    }
                }
            }
        }
        let (mut links, mut unreadable, mut unknown_codes) = (BTreeSet::new(), Vec::new(), 0);
        for (path, text) in source.texts() {
            let (references, readable) = extract(path, text);
            if !readable {
                unreadable.push(path.to_owned());
            }
            let mut seen = BTreeSet::new();
            for Reference {
                line,
                origin,
                target,
            } in references
            {
                let found = match target {
                    Target::Note(code) => match notes.get(&code).map(Vec::as_slice) {
                        Some([only]) => (only.clone(), None, Trust::Unpinned, None),
                        // Two notes with one code are reported on their own.
                        _ if origin.in_header() => (code, None, Trust::Missing, None),
                        _ => {
                            unknown_codes += 1;
                            continue;
                        }
                    },
                    Target::Path(to) => {
                        // A note keeps its code when its file gets another name or folder.
                        match source.exists(&to) {
                            true => (to, None, Trust::Unpinned, None),
                            false => match renamed(source, &notes, &to) {
                                Some(now) => (now, None, Trust::Unpinned, None),
                                None => (to, None, Trust::Missing, None),
                            },
                        }
                    }
                    Target::Files(entry) => {
                        let mut all = governed(source, &entry);
                        if all.is_empty() {
                            all.extend(renamed(source, &notes, &entry).map(|p| (p, None)));
                        }
                        // The last one goes the way of every other link.
                        let Some((last, lines)) = all.pop() else {
                            links.insert(Link {
                                from: path.to_owned(),
                                line,
                                origin,
                                to: entry,
                                lines: None,
                                trust: Trust::Missing,
                                pin: None,
                            });
                            continue;
                        };
                        for (to, lines) in all.into_iter().filter(|(to, _)| to != path) {
                            links.insert(Link {
                                from: path.to_owned(),
                                line,
                                origin,
                                to,
                                lines,
                                trust: Trust::Unpinned,
                                pin: None,
                            });
                        }
                        (last, lines, Trust::Unpinned, None)
                    }
                    // A cell that looks like a place is a link only if the file is there.
                    Target::Lines(to, _) if !source.exists(&to) => continue,
                    Target::Lines(to, lines) => (to, Some(lines), Trust::Unpinned, None),
                    Target::Pin(pin) => {
                        let (trust, to, lines) = tracker.follow(&pin);
                        (to, lines, trust, Some(pin))
                    }
                };
                let (to, lines, trust, pin) = found;
                // `[UN-…](file.md)` names one target twice.
                let new = seen.insert((line, to.clone(), lines, pin.clone()));
                if new && to != *path {
                    links.insert(Link {
                        from: path.to_owned(),
                        line,
                        origin,
                        to,
                        lines,
                        trust,
                        pin,
                    });
                }
            }
        }
        Self {
            links: links.into_iter().collect(),
            incoming,
            notes,
            unreadable,
            unknown_codes,
        }
    }

    pub fn from(&self, path: &str) -> impl Iterator<Item = &Link> {
        self.links.iter().filter(move |l| l.from == path)
    }

    /// The notes about a file, by their `files`. A note that only mentions it is not among them.
    pub fn about(&self, path: &str) -> impl Iterator<Item = &Link> {
        // Whoever changes a test has to know the rule that it guards.
        let about = [Origin::Files, Origin::Checks];
        self.to(path).filter(move |l| about.contains(&l.origin))
    }

    pub fn to(&self, path: &str) -> impl Iterator<Item = &Link> {
        let all = self.links.iter().chain(&self.incoming);
        all.filter(move |l| l.to == path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_read_and_written() {
        assert_eq!(decode("a%20b%C3%A9"), "a bé");
        assert_eq!(decode("100%/%+5/%zz%2"), "100%/%+5/%zz%2");
        assert_eq!(encode("a b/é&~"), "a%20b%2F%C3%A9%26~");
        assert_eq!(encode_path("src/a [b].rs"), "src/a%20%5Bb%5D.rs");
    }

    #[test]
    fn an_entry_of_files_can_stand_for_many() {
        let all = ["src/a.rs", "src/b/c.rs", "src/b.txt", "srcs/a.rs"];
        for (entry, want) in [
            ("src/a.rs", &["src/a.rs"][..]),
            ("src", &["src/a.rs", "src/b/c.rs", "src/b.txt"]),
            ("src/b/", &["src/b/c.rs"]),
            ("src/*.rs", &["src/a.rs"]),
            ("src/**/*.rs", &["src/a.rs", "src/b/c.rs"]),
            ("a.rs", &[]),
        ] {
            assert_eq!(matching(entry, all.into_iter()), want, "{entry}");
        }
    }
}
