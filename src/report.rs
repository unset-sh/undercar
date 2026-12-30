//! What agents read: the answers of `links` and `check`, and the edits of `repin`.
use crate::{
    Result,
    codes::{Code, TYPES},
    compare, fields,
    finish::{kept_since, plain},
    graph::{self, Tags},
    guides,
    header::{Header, declared},
    history,
    links::{
        Index, Lines, Link, Origin, Pin, Pinned, Reference, Source, Target, Trust, abroad, extract,
        parse_lines,
    },
    marks::Standing,
    near, need, passages, plan, related, reports, rules, size, skills,
    snapshot::Snapshot,
    symbols::symbols,
};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    path::Path,
};

/// Files that `links` lists for one direction before it only counts them.
const MAX_FILES: usize = 50;
/// A file with more links than this is a hub. It says little about any one target.
const HUB: usize = 20;
/// Bytes of a note's first paragraph that an answer shows.
pub(crate) const LEAD: usize = 240;

pub(crate) fn place(path: &str, lines: Option<Lines>) -> String {
    match lines {
        Some((a, b)) if a == b => format!("{path}:{a}"),
        Some((a, b)) => format!("{path}:{a}-{b}"),
        None => path.to_owned(),
    }
}

pub(crate) fn overlap(a: Lines, b: Lines) -> bool {
    a.0 <= b.1 && b.0 <= a.1
}

pub(crate) fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// The last line of an answer, so that an agent knows whether it has seen everything.
pub(crate) fn omission(what: &[String]) -> String {
    match what.is_empty() {
        true => "omitted: none".to_owned(),
        false => format!("omitted: {}", what.join("; ")),
    }
}

/// The text of a file here or, written as `owner/name//path`, in a connected repository.
fn text_of<'a>(files: &'a Snapshot, path: &str) -> Option<&'a str> {
    match path.split_once("//") {
        Some((repo, path)) => {
            let mut all = files.others.iter();
            all.find(|o| o.name.eq_ignore_ascii_case(repo))?.text(path)
        }
        None => files.text(path),
    }
}

/// The first sentences of a note, which should answer its title. Links and styles are left out.
pub(crate) fn lead(note: &str, max: usize) -> Option<String> {
    let (_, header) = Header::parse(note).ok()?;
    let body = note[header..].strip_prefix("---").unwrap_or_default();
    let mut text = String::new();
    let mut inside = false;
    for event in Parser::new(body) {
        match event {
            Event::Start(Tag::Paragraph) => inside = true,
            Event::End(TagEnd::Paragraph) => break,
            Event::Text(t) | Event::Code(t) if inside => text += &t,
            Event::SoftBreak | Event::HardBreak if inside => text.push(' '),
            _ => {}
        }
    }
    (!text.is_empty()).then(|| short(&text, max))
}

/// The sentences of a text that fit.
pub(crate) fn short(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let text = &text[..text.floor_char_boundary(max)];
    // A short first sentence often needs the next one, so end at the last that fits.
    match text.rfind(". ") {
        Some(end) => text[..=end].to_owned(),
        None => format!("{} …", &text[..text.rfind(' ').unwrap_or(text.len())]),
    }
}

/// The words after a label in bold at the start of a paragraph, such as `**Did not work:** ...`.
/// Labels only help to show a note, so one that is missing is no error.
pub(crate) fn labelled(note: &str, label: &str) -> Option<String> {
    let (text, _) = after_label(note, label)?;
    (!text.is_empty()).then_some(text)
}

/// The short names of the options that a decision lists under `**Instead of:**`.
pub(crate) fn rejected(note: &str) -> Vec<String> {
    let (_, items) = after_label(note, "Instead of").unwrap_or_default();
    let names = items.into_iter().map(|(name, _)| name);
    names.filter(|n| !n.is_empty()).collect()
}

/// What a person corrected, from under `**Learned from:**`, one entry for each time. A note with
/// this label is guidance: an agent may do otherwise.
pub(crate) fn learned(note: &str) -> Vec<String> {
    let (text, items) = after_label(note, "Learned from").unwrap_or_default();
    let items = items.into_iter().map(|(_, text)| text);
    let all = std::iter::once(text).chain(items);
    all.filter(|t| !t.is_empty()).collect()
}

/// The rest of the paragraph that a label starts, and each item of a list right after it: the
/// bold text at its start and all of its text.
pub(crate) fn after_label(note: &str, label: &str) -> Option<(String, Vec<(String, String)>)> {
    let (_, header) = Header::parse(note).ok()?;
    let body = note[header..].strip_prefix("---").unwrap_or_default();
    let mut events = Parser::new(body);
    loop {
        // The label has to be all of the bold text, and the first thing in its paragraph.
        events.find(|e| matches!(e, Event::Start(Tag::Paragraph)))?;
        if events.next()? != Event::Start(Tag::Strong) {
            continue;
        }
        let Event::Text(found) = events.next()? else {
            continue;
        };
        if found.trim_end_matches(':') == label && events.next()? == Event::End(TagEnd::Strong) {
            break;
        }
    }
    let mut text = String::new();
    for event in events.by_ref() {
        match event {
            Event::End(TagEnd::Paragraph) => break,
            Event::Text(t) | Event::Code(t) => text += &t,
            Event::SoftBreak | Event::HardBreak => text.push(' '),
            _ => {}
        }
    }
    let text = text.trim_start_matches(':').trim().to_owned();
    let mut items = Vec::<(String, String)>::new();
    let mut events = events.peekable();
    let (mut depth, mut bold) = (0, false);
    while let Some(event) = events.next() {
        match event {
            Event::Start(Tag::List(_)) => depth += 1,
            Event::End(TagEnd::List(_)) => depth -= 1,
            Event::Start(Tag::Item) if depth == 1 => {
                events.next_if_eq(&Event::Start(Tag::Paragraph));
                bold = events.next_if_eq(&Event::Start(Tag::Strong)).is_some();
                items.push(Default::default());
            }
            Event::Start(Tag::Item | Tag::Paragraph) | Event::SoftBreak | Event::HardBreak => {
                if let Some((_, all)) = items.last_mut() {
                    all.push(' ');
                }
            }
            Event::End(TagEnd::Strong) => bold = false,
            Event::Text(t) | Event::Code(t) => {
                if let Some((name, all)) = items.last_mut() {
                    *all += &t;
                    if bold {
                        *name += &t;
                    }
                }
            }
            _ => {}
        }
        // Without a list right after the label, this ends at once.
        if depth == 0 {
            break;
        }
    }
    for (name, _) in &mut items {
        name.truncate(name.trim_end_matches([':', '.']).len());
    }
    Some((text, items))
}

/// The code, status and title of a note, or the path of any other file.
fn describe(files: &Snapshot, path: &str) -> String {
    let header = text_of(files, path).and_then(|t| Header::parse(t).ok());
    match header {
        Some((h, _)) => format!("{} [{}] {}\n    {path}", h.code, h.status, h.title),
        None => match rules::describe(files, path) {
            Some(rule) => format!("{rule}\n    {path}"),
            None => path.to_owned(),
        },
    }
}

/// What an agent asked about.
pub(crate) struct Address {
    pub path: String,
    pub lines: Option<Lines>,
    /// How the lines were found, such as `function read_blob`.
    pub name: Option<String>,
}

impl Address {
    /// The bare name of what was asked about, without its kind.
    pub fn name(&self) -> Option<&str> {
        self.name.as_ref().and_then(|n| n.rsplit(' ').next())
    }

    fn place(&self) -> reports::Place<'_> {
        reports::Place {
            path: &self.path,
            lines: self.lines,
            name: self.name(),
        }
    }
}

/// The repository an address is in, and the rest of the address.
pub(crate) fn resolve<'a, 'r>(
    files: &'a Snapshot,
    raw: &'r str,
) -> Result<(&'a Snapshot, &'r str)> {
    let Some((repo, rest)) = raw.split_once("//") else {
        return Ok((files, raw));
    };
    if repo.eq_ignore_ascii_case(&files.name) {
        return Ok((files, rest));
    }
    let mut all = files.others.iter();
    match all.find(|o| o.name.eq_ignore_ascii_case(repo)) {
        Some(there) => Ok((there, rest)),
        None => Err(format!("{repo} is not connected. A person can run undercar connect").into()),
    }
}

/// The lines of a function or type by its name, and what it is.
pub(crate) fn function(path: &str, text: &str, name: &str) -> Result<(Lines, String)> {
    let Some(found) = symbols(path, text) else {
        return Err(format!("cannot find functions in {path}. Use {path}:START-END").into());
    };
    let found: Vec<_> = found?.into_iter().filter(|s| s.name == name).collect();
    match &found[..] {
        [only] => Ok((only.lines, format!("{} {name}", only.kind))),
        [] => Err(format!("{path} defines no {name:?}").into()),
        many => {
            let list = many.iter().map(|s| place(path, Some(s.lines)));
            let list: Vec<_> = list.collect();
            Err(format!(
                "{path} defines {name:?} more than once: {}",
                list.join(", ")
            )
            .into())
        }
    }
}

/// The file, lines, function, note or section of a note that a text names.
pub(crate) fn address(files: &Snapshot, index: &Index, raw: &str) -> Result<Address> {
    if let Some((note, section)) = raw.split_once('#')
        && Code::parse(note).is_some()
    {
        let path = address(files, index, note)?.path;
        return address(files, index, &format!("{path}#{section}"));
    }
    let whole = |path: &str| Address {
        path: path.to_owned(),
        lines: None,
        name: None,
    };
    if Code::parse(raw).is_some() {
        return match index.notes.get(raw).map(Vec::as_slice) {
            Some([path]) => Ok(whole(path)),
            Some(paths) => Err(format!("{raw} names two notes: {}", paths.join(", ")).into()),
            None => Err(
                match files.later.iter().find(|l| l.own && l.code() == raw) {
                    Some(l) => format!(
                        "{raw} is new and waits for the code of this branch in {}. Read that file",
                        l.place
                    ),
                    None => format!("no note has the code {raw}"),
                }
                .into(),
            ),
        };
    }
    let raw = raw.strip_prefix("./").unwrap_or(raw);
    if files.files.contains_key(raw) {
        return Ok(whole(raw));
    }
    // A heading can contain the sign too, as in `C# code`.
    let mut parts = raw.match_indices('#').map(|(at, _)| raw.split_at(at));
    if let Some((path, text, name)) =
        parts.find_map(|(path, name)| Some((path, files.text(path)?, &name[1..])))
    {
        let (lines, name) = match path.ends_with(".md") {
            true => passages::section(path, text, name)?,
            false => function(path, text, name)?,
        };
        return Ok(Address {
            path: path.to_owned(),
            lines: Some(lines),
            name: Some(name),
        });
    }
    if let Some((path, lines)) = parse_lines(raw)
        && let Some(file) = files.files.get(path)
    {
        let long = file.text.as_deref().map(|t| t.lines().count());
        if long.is_ok_and(|n| lines.1 > n) {
            return Err(format!("{path} has no line {}", lines.1).into());
        }
        return Ok(Address {
            path: path.to_owned(),
            lines: Some(lines),
            name: None,
        });
    }
    let path = raw.split(['#', ':']).next().unwrap_or(raw);
    let name = path.rsplit('/').next().unwrap_or(path);
    let near = files
        .files
        .keys()
        .filter(|p| p.rsplit('/').next() == Some(name));
    let near: Vec<_> = near.take(5).map(String::as_str).collect();
    let hint = match near.is_empty() {
        true => {
            "Use a path, PATH:START-END, PATH#function, a note's code or CODE#heading".to_owned()
        }
        false => format!("Did you mean {}?", near.join(", ")),
    };
    Err(format!("no file {path:?} in {}. {hint}", files.state()).into())
}

pub(crate) fn cited(link: &Link) -> String {
    let Some(pin) = &link.pin else {
        return match link.lines {
            Some(_) => format!("names {}", place(&link.to, link.lines)),
            None => String::new(),
        };
    };
    let then = match link.to.contains("//") {
        true => place(&abroad(&pin.repo, &pin.path), pin.lines),
        false => place(&pin.path, pin.lines),
    };
    let now = match link.trust {
        Trust::Moved => format!(", now {}", place(&link.to, link.lines)),
        _ => String::new(),
    };
    format!(
        "cites {then} at {}{now}",
        pin.commit.get(..7).unwrap_or(&pin.commit)
    )
}

/// Lists links grouped by the file at the other end. Returns how many files were left out.
fn list(
    files: &Snapshot,
    index: &Index,
    links: &[&Link],
    end: impl Fn(&Link) -> &String,
    leads: bool,
    out: &mut String,
) -> usize {
    let mut groups: BTreeMap<&String, Vec<&Link>> = BTreeMap::new();
    for link in links {
        groups.entry(end(link)).or_default().push(link);
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_cached_key(|(path, links)| {
        let first = links.iter().map(|l| l.origin).min();
        let note = text_of(files, path).is_some_and(|t| Header::parse(t).is_ok());
        (
            index.from(path).count() > HUB,
            first,
            !note,
            path.to_string(),
        )
    });
    for (path, links) in groups.iter().take(MAX_FILES) {
        let _ = writeln!(out, "  {}", describe(files, path));
        if let Some(text) = text_of(files, path).filter(|_| leads) {
            if let Some(lead) = lead(text, LEAD) {
                let _ = writeln!(out, "    {lead}");
            }
            if let Ok((h, _)) = Header::parse(text)
                && let Some(doubt) = Standing::of(files, text, &h).warning(&h.code)
            {
                let _ = writeln!(out, "    {doubt}");
            }
        }
        // Links that differ only by line share a row.
        let mut rows: Vec<(String, Vec<String>)> = Vec::new();
        for link in links {
            let mut words = vec![graph::tags(files, link)[0].to_owned()];
            if link.trust != Trust::Unpinned {
                words.push(link.trust.to_string());
            }
            let cited = cited(link);
            if !cited.is_empty() {
                words.push(cited);
            }
            let (words, line) = (words.join(", "), link.line.to_string());
            match rows.iter_mut().find(|(w, _)| *w == words) {
                Some((_, lines)) if lines.contains(&line) => {}
                Some((_, lines)) => lines.push(line),
                None => rows.push((words, vec![line])),
            }
        }
        for (words, lines) in rows {
            let s = if lines.len() == 1 { "" } else { "s" };
            let _ = writeln!(out, "      line{s} {}, {words}", lines.join(" "));
        }
    }
    groups.len().saturating_sub(MAX_FILES)
}

/// How often a place changed. No note repeats it, because it changes with the code.
fn past(files: &Snapshot, target: &Address) -> (Vec<String>, Vec<u64>) {
    // An uncommitted file has no history.
    if files.files[&target.path].uncommitted && !files.committed(&target.path) {
        return Default::default();
    }
    let name = target.name();
    let (mut out, pulls) = match history::about(files, &target.path, name) {
        Ok(found) => found,
        Err(e) => (vec![format!("its history cannot be read: {e}")], Vec::new()),
    };
    if target.lines.is_some() && name.is_none() {
        out[0] = format!("the whole file {}", out[0]);
    }
    (out, pulls)
}

/// Takes the links from archived notes out, and returns how many such notes there were.
fn drop_archived(files: &Snapshot, links: &mut Vec<&Link>) -> usize {
    let mut notes = BTreeSet::new();
    links.retain(|l| {
        let header = files.text(&l.from).and_then(|t| Header::parse(t).ok());
        let old = header.is_some_and(|(h, _)| h.is_archived());
        if old {
            notes.insert(&l.from);
        }
        !old
    });
    notes.len()
}

/// Answers what points to a file, lines, function or note, and where it points itself.
pub fn links(here: &Snapshot, asked: &str, tags: &Tags) -> Result<String> {
    let (files, raw) = resolve(here, asked)?;
    let index = Index::build(files);
    let target = address(files, &index, raw)?;
    let (path, lines) = (&target.path, target.lines);
    // Changed text has no place any more, so compare with the lines it was cited at.
    let at = |l: &Link| l.lines.or(l.pin.as_ref().and_then(|p| p.lines));
    let wanted = |l: &&Link| match (lines, at(l)) {
        (None, _) => true,
        (Some(want), Some(have)) => overlap(want, have),
        (Some(_), None) => false,
    };
    let tagged = |l: &&Link| tags.is_empty() || tags.admit(graph::tags(files, l));
    let hidden = index.to(path).chain(index.from(path));
    let hidden = hidden.filter(|l| !tagged(l)).count();
    let (mut into, other): (Vec<_>, Vec<_>) = index.to(path).filter(tagged).partition(wanted);
    let (out_of, rest): (Vec<_>, Vec<_>) = index
        .from(path)
        .filter(tagged)
        .partition(|l| lines.is_none_or(|want| overlap(want, (l.line, l.line))));
    // Every link from an archived note has the tag `outdated`, so that tag shows them.
    let all = tags.names("outdated");
    // A test guards the file, whatever became of the note that names it.
    let naming = into.clone();
    let mut archived = if all {
        0
    } else {
        drop_archived(files, &mut into)
    };
    let mut out = format!("{}\nlinks for {}", here.headline(), place(path, lines));
    let away = !std::ptr::eq(here, files);
    if away {
        let _ = write!(out, " in {}", files.state());
    }
    if let Some(name) = &target.name {
        let _ = write!(out, " ({name})");
    }
    let mut omitted = Vec::new();
    out += "\n\n";
    if away {
        let ours = Index::build(here);
        let to = abroad(&files.name, path);
        let ours_in = ours.links.iter().filter(|l| l.to == to);
        let mut ours_in: Vec<_> = ours_in.filter(wanted).collect();
        if !all {
            archived += drop_archived(here, &mut ours_in);
        }
        let _ = writeln!(out, "IN from {} ({})", here.name, ours_in.len());
        let more = list(here, &ours, &ours_in, |l| &l.from, true, &mut out);
        if more > 0 {
            omitted.push(count(more, "more file") + " with links to this");
        }
    }
    let _ = writeln!(out, "IN ({})", into.len());
    let more = list(files, &index, &into, |l| &l.from, true, &mut out);
    if more > 0 {
        omitted.push(count(more, "more file") + " with links to this");
    }
    let _ = writeln!(out, "OUT ({})", out_of.len());
    let more = list(files, &index, &out_of, |l| &l.to, false, &mut out);
    if more > 0 {
        omitted.push(count(more, "more file") + " this links to");
    }
    if tags.is_empty() {
        out += &related::section(files, &index, &target.place(), &naming);
        let about = match target.name() {
            Some(name) => near::one_name(files, path, name),
            None => near::all_names(files, path),
        };
        let seeds = BTreeMap::from([(path.as_str(), about)]);
        let reach = near::reach(files, &seeds, &files.commit.to_string());
        out += &near::connected(&reach);
    }
    let (mut facts, pulls) = past(files, &target);
    // Reports are about the files in this checkout, not about a commit or another repository.
    if files.worktree {
        facts.extend(reports::about(files, &target.place()));
    }
    if !facts.is_empty() {
        out += "FACTS from Git and tool reports\n";
        for fact in facts {
            let _ = writeln!(out, "  {fact}");
        }
    }
    if let Some(pages) = &files.github {
        out += &pages.about(&pulls, path, target.name(), lines.is_none());
    }
    // The commands below have to read the same commit.
    let at = match here.worktree {
        true => String::new(),
        false => format!(" --at {}", &here.commit.to_string()[..12]),
    };
    if archived > 0 {
        let what = count(archived, "archived note");
        omitted.push(format!(
            "{what}, see undercar links {asked} --tag outdated{at}"
        ));
    }
    if !away && symbols(path, "").is_some() {
        omitted.push(format!("calls, see undercar links {raw} --dot{at}"));
    }
    if hidden > 0 {
        omitted.push(count(hidden, "link") + " without these tags");
    }
    let elsewhere = other.len() + rest.len();
    if elsewhere > 0 {
        let what = count(elsewhere, "link");
        omitted.push(format!(
            "{what} for the rest of the file, see undercar links {path}"
        ));
    }
    if let Some(Err(why)) = files.files.get(path).map(|f| f.text.as_ref()) {
        omitted.push(format!(
            "links out of this file, because it was not read: {why}"
        ));
    }
    if index.unreadable.iter().any(|p| p == path) {
        omitted.push("links in its header, which is not valid YAML".into());
    }
    let _ = writeln!(out, "{}", omission(&omitted));
    Ok(out)
}

/// A saved note on a branch of its own can describe code that is not in this checkout, because
/// another agent's change is not merged yet. That is no mistake of whoever works here.
fn of_other_code(files: &Snapshot, path: &str) -> bool {
    files.notes.is_some()
        && files
            .config
            .as_ref()
            .is_some_and(|c| c.on_branch(path).is_some())
        && files.files.get(path).is_some_and(|f| !f.uncommitted)
}

/// Links of saved notes to files that this code does not have. Says which ones it once had.
fn elsewhere(files: &Snapshot, index: &Index) -> (Vec<String>, Vec<String>) {
    let (mut gone, mut other) = (Vec::new(), Vec::new());
    let missing = index.links.iter().filter(|l| l.trust == Trust::Missing);
    for l in missing.filter(|l| !l.origin.names_note() && of_other_code(files, &l.from)) {
        let had = history::had(files, &l.to);
        let what = format!("{}:{} leads to {}", l.from, l.line, l.to);
        if had { &mut gone } else { &mut other }.push(what);
    }
    (gone, other)
}

/// Everything that must stop a merge: broken identity, wrong names and links to nothing.
pub fn problems(files: &Snapshot, index: &Index) -> Vec<String> {
    let mut out = Vec::new();
    if files.lacks_notes() {
        return vec![
            "the notes are not here, or not the approved rules, so nothing about them can be checked. Run undercar sync"
                .into(),
        ];
    }
    let missing = index.links.iter().filter(|l| l.trust == Trust::Missing);
    let missing = missing.filter(|l| l.origin.names_note() || !of_other_code(files, &l.from));
    // Other repositories may use the same fields for things of their own.
    let named = files.config.is_some();
    let missing = missing.filter(|l| named || !l.origin.in_header());
    // An old note may be about files that are gone.
    let past = |l: &Link| {
        let place = matches!(l.origin, Origin::Files | Origin::Checks);
        place && role(files, &l.from) == Role::Record
    };
    let is_guide = |p: &str| {
        files
            .config
            .as_ref()
            .is_some_and(|c| c.is_guide(p) || c.is_skill(p))
    };
    // A guide can wait for files that this repository does not have yet.
    let waits =
        |l: &Link| is_guide(&l.from) && (l.to.contains(['*', '?', '[']) || l.to == guides::CODE);
    for l in missing.filter(|l| !past(l) && !waits(l)) {
        out.push(match l.origin {
            Origin::Header => format!("{}: based_on {} does not exist", l.from, l.to),
            Origin::Replaced => format!("{}: replaced_by {} does not exist", l.from, l.to),
            Origin::Files | Origin::Checks => format!(
                "{}: {} has {}, which is no file here, or no single function of it",
                l.from, l.origin, l.to
            ),
            _ => format!("{}: link to {} leads nowhere", l.from, l.to),
        });
    }
    out.extend(guides::problems(files));
    out.extend(skills::problems(files));
    for path in index.unreadable.iter().filter(|p| !is_guide(p)) {
        out.push(format!(
            "{path}: the header is not valid, so its links are unknown"
        ));
    }
    let Some(config) = &files.config else {
        // Without a naming list there are no names to check.
        return out;
    };
    out.extend(config.unknown.iter().map(|name| {
        format!(".undercar.toml: {name} is no setting of this Undercar, so it does nothing. It is misspelled, or Undercar is too old")
    }));
    for (path, file) in &files.files {
        if let Err(why) = &file.text
            && path.starts_with(&format!("{}/", config.notes))
            && (Code::of_file(path).is_some() || config.is_guide(path) || config.is_skill(path))
        {
            out.push(format!(
                "{path}: cannot be read, because it is {why}, so no agent sees it"
            ));
        }
    }
    let (mut ids, mut names) = (BTreeMap::new(), BTreeMap::new());
    for (path, text) in files.texts().filter(|(p, _)| p.ends_with(".md")) {
        let named = Code::of_file(path);
        if !declared(text) && named.is_none() {
            continue;
        }
        let (h, yaml) = match Header::parse(text) {
            Ok(found) => found,
            Err(e) => {
                out.push(format!("{path}: {e}"));
                continue;
            }
        };
        if let Some(first) = ids.insert(h.id, path) {
            out.push(format!("{path}: same id as {first}"));
        }
        if let Some(first) = names.insert(h.code.clone(), path) {
            out.push(format!("{path}: same code as {first}"));
        }
        let code = Code::parse(&h.code);
        if named != code {
            out.push(format!(
                "{path}: the file name does not start with {}",
                h.code
            ));
        }
        let Some(code) = code else { continue };
        if code.product != config.product {
            let own = &config.product;
            out.push(format!("{path}: this repository's codes start with {own}"));
        }
        if of_other_code(files, path) {
            continue;
        }
        let found = fields::problems(&h, text, yaml);
        out.extend(found.into_iter().map(|p| format!("{path}: {p}")));
        if let Some(scope) = &h.scope {
            let wrong = need::misplaced(scope, &config.name);
            out.extend(wrong.map(|w| format!("{path}: {w}")));
        }
        if !config.components.contains_key(&code.component) {
            let c = &code.component;
            out.push(format!("{path}: component {c} is not in .undercar.toml"));
        }
        let here = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        // An older Undercar left archived notes where they were.
        let away = h.is_archived() && here == config.archive();
        if let Some(folder) = config.folder(&code.component).filter(|f| f != here)
            && !away
        {
            out.push(format!("{path}: belongs in {folder}"));
        }
    }
    out.extend(rules::problems(files));
    // With branches of their own, the list next to the notes is written anew for each checkout.
    if config.branch.is_none() && files.text(&config.codes_path()) != Some(&config.list()) {
        out.push(format!(
            "{}: out of date, run undercar codes --write",
            config.codes_path()
        ));
    }
    out
}

/// Long notes that a check names. The rest is counted.
const NAMED: usize = 3;

/// What does not stop a merge, but should be looked at.
fn hints(files: &Snapshot) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(config) = &files.config else {
        return out;
    };
    out.extend(need::left(files));
    for (path, text) in files.texts().filter(|(p, _)| p.ends_with(".md")) {
        if !declared(text) {
            continue;
        }
        if let Ok((h, _)) = Header::parse(text) {
            let doubt = Standing::of(files, text, &h).warning(&h.code);
            out.extend(
                doubt
                    .filter(|_| !h.is_archived())
                    .map(|d| format!("{path}: {d}")),
            );
            if of_other_code(files, path) {
                continue;
            }
            let kind = Code::parse(&h.code).and_then(|c| TYPES.iter().find(|t| t.number == c.kind));
            let template = kind.map(|t| files.text(&config.template_path(t)).unwrap_or(t.template));
            let found = fields::hints(config, &h, text, template);
            out.extend(found.into_iter().map(|p| format!("{path}: {p}")));
        }
    }
    out
}

/// One line about the saved notes that are long, because each would otherwise come with every check.
fn long(files: &Snapshot) -> Option<String> {
    let all = files
        .texts()
        .filter(|(p, text)| p.ends_with(".md") && declared(text) && of_other_code(files, p));
    let mut all: Vec<_> = all
        .filter_map(|(_, text)| {
            let (h, _) = Header::parse(text).ok()?;
            Some((fields::long(&h, text)?, h.code))
        })
        .collect();
    all.sort_by(|a, b| b.cmp(a));
    let named: Vec<_> = all
        .iter()
        .take(NAMED)
        .map(|(n, c)| format!("{c} ({n})"))
        .collect();
    let more = match all.len().saturating_sub(NAMED) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    (!all.is_empty()).then(|| {
        format!(
            "\nLONG. {} over {} words: {}{more}. One that answers more than one question is easier to use as several notes\n",
            count(all.len(), "saved note"),
            fields::LONG,
            named.join(", ")
        )
    })
}

#[derive(PartialEq)]
pub(crate) enum Role {
    /// Should describe things as they are now.
    Note,
    /// A test, a result or an old note. It records what was true once.
    Record,
    /// A page without a note header, which does not say what it is.
    Page,
}

pub(crate) fn role(files: &Snapshot, path: &str) -> Role {
    let Some(Ok((h, _))) = files.text(path).map(Header::parse) else {
        return Role::Page;
    };
    let result = Code::parse(&h.code).is_some_and(|c| c.kind.starts_with('3'));
    match result || h.is_archived() {
        true => Role::Record,
        false => Role::Note,
    }
}

/// References to code or text whose lines are no longer where they were cited.
pub(crate) fn stale(index: &Index) -> impl Iterator<Item = (&Link, &Pin)> {
    let cites = |l| Some((l, Link::pin(l)?));
    index.links.iter().filter_map(cites).filter(|(l, pin)| {
        pin.lines.is_some() && matches!(l.trust, Trust::Moved | Trust::Changed | Trust::Gone)
    })
}

impl Link {
    fn pin(&self) -> Option<&Pin> {
        self.pin.as_ref()
    }
}

pub struct Check {
    pub text: String,
    /// Whether something was found that must stop a merge.
    pub failed: bool,
}

/// `check`, with the older version named by a commit or branch.
pub fn check_since(files: &Snapshot, since: Option<&str>, before: Option<&Path>) -> Result<Check> {
    let old = since.map(|commit| Snapshot::at_in(files.root(), commit));
    let mut old = old.transpose()?;
    if let Some(old) = &mut old {
        old.others.clone_from(&files.others);
    }
    compared(files, old.as_ref(), before)
}

/// Reports what is wrong now. With `since`, only what was not already wrong there.
pub fn check(files: &Snapshot, since: Option<&Snapshot>) -> Check {
    compared(files, since, None).expect("only a folder with earlier reports can be wrong")
}

/// `check`, with a folder that has the reports of other tools from before the change.
fn compared(files: &Snapshot, since: Option<&Snapshot>, before: Option<&Path>) -> Result<Check> {
    let folder = before;
    let index = Index::build(files);
    // What others did on the main branch since this work began is not its doing.
    let base = since.and_then(|then| {
        let tip = then.commit.to_string();
        let base = files.base(Some(&tip)).ok().filter(|b| *b != tip)?;
        Snapshot::at_in(files.root(), &base).ok()
    });
    let began = base.as_ref().or(since);
    let mut stop = problems(files, &index);
    let mut known = BTreeSet::new();
    let (mut before, mut records) = (0, 0);
    let old = since.map(|then| (then, Index::build(then)));
    if let Some((then, old)) = &old {
        let was: BTreeSet<_> = problems(then, old).into_iter().collect();
        let all = stop.len();
        stop.retain(|p| !was.contains(p));
        before += all - stop.len();
        known = stale(old)
            .map(|(l, pin)| (&l.from, pin, l.trust, &l.to, l.lines))
            .collect();
    }
    let mut text = files.headline();
    if let Some(then) = since {
        let _ = write!(
            text,
            "\nonly what is new since {}",
            &then.commit.to_string()[..7]
        );
    }
    text += "\n";
    if !stop.is_empty() {
        let _ = writeln!(text, "\nMUST BE FIXED ({})", stop.len());
        for problem in &stop {
            let _ = writeln!(text, "  {problem}");
        }
    }
    let was = since.map(hints).unwrap_or_default();
    let all = hints(files);
    let new: Vec<_> = all.difference(&was).collect();
    before += all.len() - new.len();
    if !new.is_empty() {
        let _ = writeln!(text, "\nLOOK AT ({})", new.len());
        for hint in new {
            let _ = writeln!(text, "  {hint}");
        }
    }
    if since.is_none() {
        text += &long(files).unwrap_or_default();
    }
    text += &plan::check(files, began);
    let mut added = false;
    if let Some(then) = began.filter(|_| files.worktree) {
        match folder {
            Some(folder) => {
                let found = compare::reports(files, then, folder)?;
                added = !found.new.is_empty();
                text += &found.text(folder);
            }
            None => text += &compare::hint(files, then),
        }
    }
    if let Some(then) = began {
        let kept = kept_since(files, then);
        if !kept.is_empty() {
            text += "\nTEST CHANGED OR GONE, but not the note that it checked. Is the note still right? If not, correct it\n";
        }
        for note in kept {
            let _ = writeln!(text, "  {} ({})", note.path, plain(&note.note));
            for test in note.tests {
                let _ = writeln!(text, "      {}", plain(&test));
            }
        }
        let size = size::size(files, then);
        if !size.is_empty() {
            let _ = writeln!(text, "\nSIZE of your change: {}", size.join("; "));
        }
        let left = near::left(files, then);
        text += &left;
        let tip = then.commit.to_string();
        if !left.is_empty() && files.base(Some(&tip)).is_err() {
            text +=
                "  the two versions share no commit here, so what others changed counts as yours\n";
        }
    }
    if files.notes.is_some() {
        let was = old.as_ref().map(|(then, old)| elsewhere(then, old));
        let (was_gone, was_other) = was.unwrap_or_default();
        let (gone, other) = elsewhere(files, &index);
        for (label, all, was) in [
            (
                "GONE. This code no longer has these files. Update the note, or archive it",
                gone,
                was_gone,
            ),
            (
                "NOT IN THIS CODE. These notes describe files that never were here, such as those of an open pull request",
                other,
                was_other,
            ),
        ] {
            let new: Vec<_> = all.iter().filter(|l| !was.contains(l)).collect();
            before += all.len() - new.len();
            if !new.is_empty() {
                let _ = writeln!(text, "\n{label}");
                for l in new {
                    let _ = writeln!(text, "  {l}");
                }
            }
        }
        let proposed = files.notes.iter().flat_map(|n| &n.proposed);
        for (path, approved) in proposed {
            let _ = writeln!(
                text,
                "\nNOT APPROVED. {path} {}",
                match approved {
                    true => "differs from the version that a person approved",
                    false => "is a rule that no person has approved yet",
                }
            );
        }
    }
    for (trust, advice) in [
        (
            Trust::Changed,
            "Read the note and the code. Then update the note.",
        ),
        (
            Trust::Gone,
            "The cited file is gone. Update the note, or archive it.",
        ),
        (
            Trust::Moved,
            "The text is identical. undercar repin updates notes, and other files if you name them.",
        ),
    ] {
        let found: Vec<_> = stale(&index).filter(|(l, _)| l.trust == trust).collect();
        let new =
            |(l, pin): &&(&Link, &Pin)| !known.contains(&(&l.from, *pin, l.trust, &l.to, l.lines));
        let new: Vec<_> = found.iter().filter(new).collect();
        before += found.len() - new.len();
        let (kept, new): (Vec<_>, Vec<_>) = new
            .into_iter()
            .partition(|(l, _)| role(files, &l.from) == Role::Record);
        records += kept.len();
        if new.is_empty() {
            continue;
        }
        let label = trust.to_string().to_uppercase();
        let _ = writeln!(text, "\n{label} ({}). {advice}", new.len());
        let mut last = "";
        for (link, _) in new {
            if last != link.from {
                let _ = writeln!(text, "  {}", describe(files, &link.from));
                last = &link.from;
            }
            let _ = writeln!(text, "      line {}, {}", link.line, cited(link));
        }
    }
    let of = |trust| {
        let pins = index.links.iter().filter(|l| l.pin.is_some());
        pins.filter(|l| l.trust == trust).count()
    };
    let _ = writeln!(
        text,
        "\nchecked {}. {} are pinned to a commit, and {} of those lead to a repository or commit that is not here. {} in text name no note.",
        count(index.links.len(), "link"),
        index.links.iter().filter(|l| l.pin.is_some()).count(),
        of(Trust::Unverified),
        count(index.unknown_codes, "code"),
    );
    let mut omitted = Vec::new();
    if before > 0 {
        omitted.push(count(before, "problem") + " that existed before");
    }
    if records > 0 {
        let what = count(records, "outdated citation");
        omitted.push(format!(
            "{what} in tests, results and old notes, which record the past"
        ));
    }
    let outdated = |l: &&Link| matches!(l.trust, Trust::Moved | Trust::Changed | Trust::Gone);
    let ours = |l: &Link| l.pin.as_ref().map(|p| p.path.clone());
    let elsewhere = index.incoming.iter().filter(outdated);
    let elsewhere: BTreeSet<_> = elsewhere.filter_map(ours).collect();
    if !elsewhere.is_empty() {
        let list: Vec<_> = elsewhere.iter().take(5).map(String::as_str).collect();
        omitted.push(format!(
            "outdated citations in connected repositories of {}, such as {}",
            count(elsewhere.len(), "file"),
            list.join(", ")
        ));
    }
    let _ = writeln!(text, "{}", omission(&omitted));
    Ok(Check {
        text,
        failed: added || !stop.is_empty(),
    })
}

/// Replaces `from` where it stands alone, so that `a.rs:4` leaves `a.rs:40` and `x/a.rs:4` as is.
fn swap(text: &str, from: &str, to: &str) -> String {
    let (mut out, mut end) = (String::new(), 0);
    for (at, _) in text.match_indices(from) {
        let after = text[at + from.len()..].chars();
        let mut after = after.skip_while(|c| matches!(c, '-' | '–'));
        let range = text[at + from.len()..].starts_with(['-', '–']);
        let digit = after
            .next()
            .is_some_and(|c| c.is_ascii_digit() || (range && c == 'L'));
        let inside = text[..at]
            .ends_with(|c: char| c.is_alphanumeric() || matches!(c, '/' | '.' | '-' | '_'));
        if at >= end && !digit && !inside {
            out += &text[end..at];
            out += to;
            end = at + from.len();
        }
    }
    out + &text[end..]
}

/// The YAML list item that holds a line, as a byte range.
fn item(text: &str, line: usize) -> std::ops::Range<usize> {
    let mut starts = vec![0];
    starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    let at = |n: usize| starts.get(n).copied().unwrap_or(text.len());
    let row = |n: usize| text[at(n)..].lines().next().unwrap_or_default();
    let begins = |n: usize| row(n).trim_start().starts_with("- ");
    let mut first = line - 1;
    while first > 0 && !begins(first) {
        first -= 1;
    }
    let mut last = line;
    while last < starts.len() && !begins(last) && row(last).starts_with([' ', '\t']) {
        last += 1;
    }
    at(first)..at(last)
}

/// Points one citation at the new place, with every copy of it in the text. Returns the edit
/// and how many citations it changed. `None` if the header has an unknown layout.
fn rewrite(text: &str, link: &Link, pin: &Pin, commit: &str) -> Option<(String, usize)> {
    let (old, new) = (pin.lines?, link.lines?);
    let fragment = |(a, b): Lines| match a == b {
        true => vec![format!("L{a}"), format!("L{a}-L{b}")],
        false => vec![format!("L{a}-L{b}"), format!("L{a}-{b}")],
    };
    let url = |commit: &str, path: &str, lines: &str| {
        format!(
            "https://github.com/{}/blob/{commit}/{path}#{lines}",
            pin.repo
        )
    };
    let to = url(commit, &link.to.replace(' ', "%20"), &fragment(new)[0]);
    let mut out = text.to_owned();
    // The header is edited one entry at a time, because its fields belong together.
    let header_end = |text: &str| match text.starts_with("---\n") {
        true => text.find("\n---\n").map_or(0, |i| i + 5),
        false => 0,
    };
    let body_start = header_end(text);
    let old_path = pin.path.replace(' ', "%20");
    let mut forms = vec![fragment(old)[0].clone(), fragment(old)[1].clone()];
    forms.sort_by_key(|f| std::cmp::Reverse(f.len()));
    if link.origin == Origin::Header {
        let span = item(text, link.line);
        let part = &text[span.clone()];
        let mut edited = part.to_owned();
        for form in &forms {
            edited = swap(&edited, &url(&pin.commit, &old_path, form), &to);
        }
        if edited == part {
            // `code_refs` spells the same facts in separate fields.
            edited = part.replacen(
                &format!("path: {}", pin.path),
                &format!("path: {}", link.to),
                1,
            );
            let range = |(a, b): Lines, gap: &str| format!("[{a},{gap}{b}]");
            edited = edited.replacen(&range(old, " "), &range(new, " "), 1);
            edited = edited.replacen(&range(old, ""), &range(new, ""), 1);
        }
        edited = edited.replace(&pin.commit, commit);
        out.replace_range(span, &edited);
    } else {
        for form in &forms {
            let body = swap(&out[body_start..], &url(&pin.commit, &old_path, form), &to);
            out.replace_range(body_start.., &body);
        }
    }
    // Read the result back. An edit that touched any other citation must not be written.
    let cites = |text: &str| -> Vec<Target> {
        let (found, _) = extract(&link.from, text);
        let pins = found.into_iter().map(|r| r.target);
        pins.filter(|t| matches!(t, Target::Pin(_))).collect()
    };
    let new_pin = Target::Pin(Pin {
        commit: commit.to_owned(),
        path: link.to.clone(),
        lines: link.lines,
        ..pin.clone()
    });
    let old_pin = Target::Pin(pin.clone());
    let (was, is) = (cites(text), cites(&out));
    let mut pairs = was.iter().zip(&is);
    let safe = pairs.all(|(a, b)| a == b || (*a == old_pin && *b == new_pin));
    if !safe || was.len() != is.len() || was == is {
        return None;
    }
    // Another citation of the same place, at another commit, may own words in the text.
    let shared =
        |t: &Target| matches!(t, Target::Pin(p) if p.path == pin.path && p.lines == pin.lines);
    let changed = was.iter().zip(&is).filter(|(a, b)| a != b).count();
    let shared = is.iter().any(shared);
    // Link texts and sentences often repeat the place.
    for dash in ["-", "–"] {
        let spot = |path: &str, (a, b): Lines| match a == b {
            true => format!("{path}:{a}"),
            false => format!("{path}:{a}{dash}{b}"),
        };
        let (was, now) = (spot(&pin.path, old), spot(&link.to, new));
        let start = header_end(&out);
        let body = match shared {
            false => swap(&out[start..], &was, &now),
            // The words of these links are theirs in any case.
            true => out[start..].replace(&format!("[{was}]({to})"), &format!("[{now}]({to})")),
        };
        out.replace_range(start.., &body);
    }
    Some((out, changed))
}

/// Updates citations whose text only moved. `paths` limits it to files the agent chose.
pub fn repin(files: &Snapshot, paths: &[&str]) -> Result<String> {
    if let Some(gone) = paths.iter().find(|p| files.text(p).is_none()) {
        return Err(format!("no readable file {gone:?}").into());
    }
    let index = Index::build(files);
    let mut out = format!("{}\n", files.headline());
    let mut edits: BTreeMap<&str, String> = BTreeMap::new();
    let (mut done, mut records) = (0, BTreeMap::new());
    for (link, pin) in stale(&index).filter(|(l, _)| l.trust == Trust::Moved) {
        let from = link.from.as_str();
        let chosen = paths.contains(&from);
        if !paths.is_empty() && !chosen {
            continue;
        }
        if !chosen && role(files, from) != Role::Note {
            *records.entry(from).or_insert(0) += 1;
            continue;
        }
        if !pin.repo.eq_ignore_ascii_case(&files.name) {
            let what = format!("{from}:{} {}", link.line, cited(link));
            let _ = writeln!(
                out,
                "left     {what}. Update a link to another repository by hand"
            );
            continue;
        }
        let (Some(old), Some(new)) = (pin.lines, link.lines) else {
            continue;
        };
        let Pinned::Text(then) = files.pinned(&pin.commit, &pin.path) else {
            continue;
        };
        let want: Vec<_> = then
            .lines()
            .skip(old.0 - 1)
            .take(old.1 + 1 - old.0)
            .collect();
        let what = format!("{from}:{} {}", link.line, cited(link));
        let Some(commit) = files.commit_with(&link.to, new, &want) else {
            let _ = writeln!(out, "left     {what}. That place is not committed yet");
            continue;
        };
        let text = match edits.get(from) {
            Some(text) => text.as_str(),
            None => files.text(from).unwrap_or_default(),
        };
        // Two links to one place are both updated by the first edit.
        let Some((edited, changed)) = rewrite(text, link, pin, &commit) else {
            let (rest, _) = extract(from, text);
            let same =
                |r: &Reference| r.origin == link.origin && r.target == Target::Pin(pin.clone());
            if rest.iter().any(same) {
                let _ = writeln!(out, "left     {what}. Update it by hand");
            }
            continue;
        };
        done += changed;
        let _ = writeln!(out, "updated  {what}, pinned at {}", &commit[..7]);
        edits.insert(from, edited);
    }
    for (path, text) in &edits {
        std::fs::write(files.root().join(path), text)?;
    }
    if !records.is_empty() {
        let n: usize = records.values().sum();
        let _ = writeln!(
            out,
            "left     {} in {} that record results or have no note header. Name a file to update it anyway",
            count(n, "citation"),
            count(records.len(), "file"),
        );
    }
    let _ = writeln!(
        out,
        "{} updated. Review them with git diff",
        count(done, "citation")
    );
    Ok(out)
}
