//! What changed since an agent last looked, among the things that it has already seen. An agent
//! that goes on after a break works from what it read before, and nothing else tells it that this
//! is old by now. A new session has seen nothing yet, so it hears nothing from here.
use crate::{
    Result,
    codes::Code,
    git,
    header::Header,
    hook::{binding, is_finding, is_situations, line, shown},
    interview::is_question,
    links::{Index, Source},
    log::{Event, Log, Row},
    marks::{self, Standing, words},
    others::Others,
    report::{LEAD, count, short},
    snapshot::Snapshot,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    path::Path,
};

/// Files and notes that one answer names.
const NAMED: usize = 3;
/// How the log calls the moment.
const TOOL: &str = "since";

/// The commits that an agent has seen: of the main branch, the notes and the approved rules.
#[derive(Default, PartialEq)]
struct Tips {
    main: String,
    notes: String,
    rules: String,
}

impl Tips {
    fn read(root: &Path, others: Option<&Others>, notes: Option<&Path>) -> Self {
        let id = |folder: &Path, name: &str| {
            let args = [
                "-C",
                &folder.to_string_lossy(),
                "rev-parse",
                "--verify",
                "--quiet",
                name,
            ];
            git(&args).map_or(String::new(), |id| id.trim().to_owned())
        };
        Self {
            main: others.map_or(String::new(), |o| id(root, &o.main_reference())),
            notes: notes.map_or(String::new(), |folder| id(folder, "HEAD")),
            rules: notes.map_or(String::new(), |_| id(root, crate::branch::RULES)),
        }
    }

    fn write(&self) -> String {
        format!(
            "main={} notes={} rules={}",
            self.main, self.notes, self.rules
        )
    }

    fn parse(text: &str) -> Self {
        let of = |key: &str| {
            let mut all = text.split(' ').filter_map(|w| w.split_once('='));
            let found = all.find(|(k, _)| *k == key);
            // It comes from a file, and goes to Git.
            let id = found.map_or("", |(_, v)| v);
            let plain = id.chars().all(|c| c.is_ascii_hexdigit());
            if plain { id.to_owned() } else { String::new() }
        };
        Self {
            main: of("main"),
            notes: of("notes"),
            rules: of("rules"),
        }
    }
}

fn now(log: &Log, others: Option<&Others>) -> Tips {
    let root = &log.here.root;
    let config = crate::hook::settings(root);
    let folder = config
        .filter(|c| crate::branch::mounted(root, c))
        .map(|c| root.join(c.notes));
    Tips::read(root, others, folder.as_deref())
}

/// A line that remembers what there is to see now, if it is not in the log yet.
pub fn mark(log: &Log) -> Option<Row> {
    let others = Others::new(&log.here.root);
    row(log, &now(log, others.as_ref()))
}

/// Whether there is anything new to see. Cheap, because it is asked with every message.
pub fn moved(log: &Log) -> bool {
    mark(log).is_some()
}

fn row(log: &Log, tips: &Tips) -> Option<Row> {
    let last = log.rows.iter().rfind(|r| r.event == Event::Seen);
    let new = last.is_none_or(|r| Tips::parse(&r.detail) != *tips);
    new.then(|| Row {
        detail: tips.write(),
        ..log.row(Event::Seen)
    })
}

/// The files that differ between two commits in a folder. Empty if one of them is not known.
fn differ(folder: &Path, old: &str, new: &str) -> Vec<String> {
    if old.is_empty() || new.is_empty() || old == new {
        return Vec::new();
    }
    let folder = folder.to_string_lossy();
    let args = [
        "-C",
        &folder,
        "diff",
        "--name-only",
        "--no-renames",
        "-z",
        old,
        new,
        "--",
    ];
    let out = git(&args).unwrap_or_default();
    out.split_terminator('\0').map(str::to_owned).collect()
}

/// The branch of this session that the main branch took in since, with the commit.
fn merged(log: &Log, others: &Others, old: &Tips) -> Option<String> {
    let start = log.rows.iter().find(|r| r.event == Event::Start)?;
    let own = log.rows.iter().rfind(|r| r.event == Event::Branch)?;
    // A commit from before the session is not its work.
    let mine = own.commit != start.commit && own.target == others.own_branch();
    (mine
        && !old.main.is_empty()
        && others.has(&own.commit)
        && !others.within(&own.commit, &old.main))
    .then(|| {
        format!(
            "- {} now has your commits of {}, up to {}. Start further work from the new {0}.\n",
            others.main_name(),
            own.target,
            own.commit.get(..7).unwrap_or(&own.commit)
        )
    })
}

/// What the main agent of this session has to know before it goes on.
pub fn news(log: &Log, files: &Snapshot, index: &Index) -> Result<(String, Vec<Row>)> {
    let root = &log.here.root;
    let others = Others::new(root);
    let tips = now(log, others.as_ref());
    let Some(at) = log.rows.iter().rposition(|r| r.event == Event::Seen) else {
        return Ok((String::new(), row(log, &tips).into_iter().collect()));
    };
    let old = Tips::parse(&log.rows[at].detail);
    let mut rows: Vec<Row> = row(log, &tips).into_iter().collect();
    if rows.is_empty() {
        return Ok((String::new(), rows));
    }
    let mine = || log.rows.iter().filter(|r| r.agent.is_empty());
    let seen: BTreeSet<&str> = mine().filter_map(Row::file).collect();
    let mut out = String::new();

    if let Some(others) = others.as_ref().filter(|_| old.main != tips.main) {
        out += &merged(log, others, &old).unwrap_or_default();
        // Opening a file has already said that the main branch has a newer one.
        let told = log.rows[at..]
            .iter()
            .filter(|r| r.event == Event::Elsewhere);
        let told: BTreeSet<_> = told
            .filter(|r| r.result == "main")
            .map(|r| &*r.target)
            .collect();
        let code = seen
            .iter()
            .filter(|p| Code::of_file(p).is_none() && !told.contains(*p));
        let code: Vec<_> = code.copied().collect();
        let newer = others.newer(&old.main, &code);
        if !newer.is_empty() {
            let names = newer.iter().take(NAMED);
            let names: Vec<_> = names.map(|(p, why)| format!("{p} (\"{why}\")")).collect();
            let more = match newer.len().saturating_sub(NAMED) {
                0 => String::new(),
                n => format!(" and {n} more"),
            };
            let _ = writeln!(
                out,
                "- {} changed {} that you opened, and your branch does not have that: {}{more}",
                others.main_name(),
                count(newer.len(), "file"),
                names.join(", ")
            );
        }
        rows.extend(newer.into_iter().map(|(path, _)| Row {
            target: path,
            result: "main".into(),
            ..log.row(Event::Elsewhere)
        }));
    }

    let (words, told) = notes(log, files, index, &old, &tips, &seen);
    out += &words;
    rows.extend(told);
    if !out.is_empty() {
        out.insert_str(0, "Changed since you last looked:\n");
    }
    Ok((out, rows))
}

/// Which note another agent has marked as wrong in this file.
fn doubt(path: &Path, log: &Log) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let inside = path.parent()?.file_name()? == "marks";
    if !inside || name.ends_with(&marks::ending(log.session())) {
        return None;
    }
    let mark: marks::Mark = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    (mark.says == marks::Verdict::Wrong).then_some(mark.about)
}

/// The notes that this agent has seen or that are about a file it has seen, and that others changed.
fn notes(
    log: &Log,
    files: &Snapshot,
    index: &Index,
    old: &Tips,
    new: &Tips,
    seen: &BTreeSet<&str>,
) -> (String, Vec<Row>) {
    let Some(config) = &files.config else {
        return Default::default();
    };
    let folder = log.here.root.join(&config.notes);
    // By code, because a note that was archived or renamed has another path.
    let mut changed: BTreeMap<String, bool> = BTreeMap::new();
    let mut before: BTreeMap<String, String> = BTreeMap::new();
    let mut doubted: BTreeSet<String> = BTreeSet::new();
    let both = [
        (&old.notes, &new.notes, false),
        (&old.rules, &new.rules, true),
    ];
    for (was, is, rule) in both {
        for path in differ(&folder, was, is) {
            doubted.extend(doubt(&folder.join(&path), log));
            // A rule in the wrong place counts for nobody.
            let Some(code) = Code::of_file(&path).filter(|_| config.needs_yes(&path) == rule)
            else {
                continue;
            };
            let code = code.to_string();
            let place = folder.to_string_lossy();
            if let Ok(text) = git(&["-C", &place, "show", &format!("{was}:{path}")]) {
                before.insert(code.clone(), words(&text));
            }
            *changed.entry(code).or_default() |= rule;
        }
    }
    if changed.is_empty() && doubted.is_empty() {
        return Default::default();
    }
    let code = |p: &str| Code::of_file(p).map(|c| c.to_string());
    let known: BTreeSet<String> = seen.iter().filter_map(|p| code(p)).collect();
    // As this agent saved it. If someone else changed it afterwards, the words or the place differ.
    let mine = |path: &str, text: &str| {
        let mut saved = log.rows.iter().filter(|r| r.event == Event::Saved);
        let last = saved.rfind(|r| code(&r.target) == code(path));
        last.is_some_and(|r| r.target == path && r.detail == words(text))
    };
    let paths: BTreeMap<String, &String> = files
        .files
        .keys()
        .filter(|p| p.ends_with(".md"))
        .filter_map(|p| Some((code(p)?, p)))
        .collect();
    let mut newly = BTreeSet::new();
    let (mut out, mut rows, mut more) = (String::new(), Vec::new(), Vec::new());
    for (code, path) in &paths {
        let text = files.text(path).unwrap_or_default();
        if let Ok((h, _)) = Header::parse(text)
            && known.contains(code)
            && doubted.contains(&h.id.to_string())
            && Standing::of(files, text, &h).doubt.is_some()
        {
            // The words are the same, so only the doubt is new.
            newly.insert(code.clone());
            changed.entry(code.clone()).or_default();
        }
    }
    for (code, rule) in changed {
        let Some(path) = paths.get(&code) else {
            continue;
        };
        let text = files.text(path).unwrap_or_default();
        let Ok((header, _)) = Header::parse(text) else {
            continue;
        };
        let gone = header.is_archived();
        let same = before.get(&code).is_some_and(|b| *b == words(text));
        let near = || {
            let counts = binding(files, path)
                || is_finding(files, path)
                || is_situations(files, path)
                || is_question(path);
            counts
                && seen
                    .iter()
                    .any(|f| index.about(f).any(|l| l.from == **path))
        };
        // The agent wrote it, so only a yes to a rule is news.
        let old_news = !gone && same
            || mine(path, text) && !rule
            || !known.contains(&code) && (gone || !near());
        if old_news && !newly.contains(&code) {
            continue;
        }
        if rows.len() == NAMED {
            more.push(code);
            continue;
        }
        if gone {
            let why = header.archived.as_ref().and_then(|a| a.reason.as_deref());
            let why = why.map_or(String::new(), |w| format!(": {}", short(w, LEAD)));
            let _ = writeln!(
                out,
                "- {code} no longer holds, it was archived{why} ({path})"
            );
        } else {
            out += &line(files, index, path, None).unwrap_or_default();
        }
        rows.push(shown(log, TOOL, path, "", ""));
    }
    if !more.is_empty() {
        let _ = writeln!(out, "- also changed: {}", more.join(", "));
    }
    (out, rows)
}

/// What the main branch got since a handoff was last edited, in the files that it names. The
/// agent that wrote it could not know this.
pub fn after(files: &Snapshot, index: &Index, others: &Others, path: &str) -> Option<String> {
    let (commit, inside) = files.home_of(path);
    let root = files.root().to_string_lossy();
    let args = [
        "-C",
        &root,
        "log",
        "-1",
        "--format=%ct",
        &commit.to_string(),
        "--",
        inside,
    ];
    let time: i64 = git(&args).ok()?.trim().parse().ok()?;
    let named = index.from(path).map(|l| l.to.as_str());
    let named = named.filter(|p| Code::of_file(p).is_none() && files.files.contains_key(*p));
    let named: BTreeSet<_> = named.collect();
    let named: Vec<_> = named.into_iter().collect();
    let (times, newest) = others.commits_since(time, &named)?;
    Some(format!(
        "  Since then, {} got {} in files that it names, the newest: \"{newest}\". Check what is really left.\n",
        others.main_name(),
        count(times, "commit")
    ))
}
