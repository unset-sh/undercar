//! When and why a file or function changed, from the commits themselves. Nothing is stored.
use crate::{
    Result,
    codes::Code,
    github,
    header::Header,
    links::Source,
    report::{self, LEAD},
    snapshot::Snapshot,
    symbols::{is_test, symbols},
};
use gix::{
    ObjectId, Repository, revision::walk::Sorting, traverse::commit::simple::CommitTimeOrder,
};
use std::{
    collections::BTreeSet,
    collections::HashMap,
    fmt::Write,
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

/// How far back it looks. Older changes say little about the code as it is.
const DAYS: u64 = 365;
/// Changes that an answer names. It counts the others.
const SHOWN: usize = 3;
const SUBJECT: usize = 100;
/// Commits that say which tests change with a file, how far back they are taken, and how many files
/// make one too wide to say it. On 229 fixes of Django and Nushell this found the right test more
/// often than its name did. For files that are no tests it was mostly wrong.
const COMMITS: usize = 200;
const TESTED: u64 = 2 * 365;
const WIDE: usize = 20;

pub struct Change {
    pub day: String,
    pub commit: String,
    pub subject: String,
}

#[derive(Default)]
pub struct History {
    /// Newest first.
    pub changes: Vec<Change>,
    /// The day on which the path appeared, if it was within this time.
    pub since: Option<String>,
    /// This clone holds only the newest commits.
    pub cut: bool,
}

struct Reader<'a> {
    repo: &'a Repository,
    path: &'a str,
    /// Only this function counts.
    name: Option<&'a str>,
    files: HashMap<ObjectId, Option<ObjectId>>,
    texts: HashMap<ObjectId, Option<Rc<str>>>,
}

impl Reader<'_> {
    /// The file's blob at a commit. The outer `None` means that the commit is not here.
    fn file(&mut self, commit: ObjectId) -> Option<Option<ObjectId>> {
        if let Some(known) = self.files.get(&commit) {
            return Some(*known);
        }
        let tree = self.repo.find_object(commit).ok()?;
        let tree = tree.try_into_commit().ok()?.tree().ok()?;
        let entry = tree.lookup_entry_by_path(self.path).ok()?;
        let blob = entry.map(|e| e.object_id());
        self.files.insert(commit, blob);
        Some(blob)
    }

    /// The text of the function in a version of the file.
    fn function(&mut self, blob: Option<ObjectId>) -> Option<Rc<str>> {
        let (blob, name) = (blob?, self.name?);
        if let Some(known) = self.texts.get(&blob) {
            return known.clone();
        }
        let data = self.repo.find_object(blob).ok()?;
        let text = String::from_utf8_lossy(&data.data);
        let found = symbols(self.path, &text)?.ok()?;
        let lines: Vec<_> = text.lines().collect();
        let found = found.iter().filter(|s| s.name == name);
        let found: Vec<_> = found
            .filter_map(|s| lines.get(s.lines.0 - 1..s.lines.1))
            .map(|l| l.join("\n"))
            .collect();
        let found = (!found.is_empty()).then(|| found.join("\n").into());
        self.texts.insert(blob, found.clone());
        found
    }

    fn differs(&mut self, a: Option<ObjectId>, b: Option<ObjectId>) -> bool {
        a != b && (self.name.is_none() || self.function(a) != self.function(b))
    }
}

fn since(days: u64) -> Result<Sorting> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    Ok(Sorting::ByCommitTimeCutoff {
        order: CommitTimeOrder::NewestFirst,
        seconds: i64::try_from(now.saturating_sub(days * 24 * 60 * 60))?,
    })
}

/// The changes of a path, or of one function in it, within some days. Like `git log`, it
/// leaves out a merge that only takes over what one side already had.
pub fn history(files: &Snapshot, path: &str, name: Option<&str>, days: u64) -> Result<History> {
    let mut repo = files.repository().clone();
    repo.object_cache_size_if_unset(32 << 20);
    let sorting = since(days)?;
    // The oldest commits of a shallow clone look as if they had added every file.
    let oldest = repo.shallow_commits()?;
    let mut out = History {
        cut: oldest.is_some(),
        ..History::default()
    };
    let (start, path) = files.home_of(path);
    let mut reader = Reader {
        repo: &repo,
        path,
        name,
        files: HashMap::new(),
        texts: HashMap::new(),
    };
    for commit in repo.rev_walk([start]).sorting(sorting).all()? {
        let commit = commit?;
        if oldest.as_ref().is_some_and(|all| all.contains(&commit.id)) {
            continue;
        }
        let Some(now) = reader.file(commit.id) else {
            continue;
        };
        let parents: Vec<_> = commit.parent_ids().map(|p| p.detach()).collect();
        // A parent that is not here says nothing about what changed.
        let before: Option<Vec<_>> = parents.iter().map(|p| reader.file(*p)).collect();
        let Some(mut before) = before else { continue };
        if before.is_empty() {
            before.push(None);
        }
        if !before.iter().all(|b| reader.differs(now, *b)) {
            continue;
        }
        let object = commit.object()?;
        let day = object
            .time()?
            .format_or_unix(gix::date::time::format::SHORT);
        if now.is_some() && before.iter().all(Option::is_none) {
            out.since = Some(day.clone());
        }
        let subject = object.message()?.summary().to_string();
        out.changes.push(Change {
            day,
            commit: commit.id.to_string(),
            subject,
        });
    }
    Ok(out)
}

/// The day on which a note on a branch of its own last changed, if this code is clearly older.
pub fn newer(files: &Snapshot, path: &str) -> Option<String> {
    const MARGIN: i64 = 24 * 60 * 60;
    files.notes.as_ref()?;
    files.config.as_ref()?.on_branch(path)?;
    let repo = files.repository();
    let code = repo.find_commit(files.commit).ok()?.time().ok()?.seconds;
    let (tip, inside) = files.home_of(path);
    let blob = |id: ObjectId| {
        let tree = repo.find_commit(id).ok()?.tree().ok()?;
        Some(tree.lookup_entry_by_path(inside).ok()??.object_id())
    };
    let (now, mut id) = (blob(tip)?, tip);
    loop {
        let commit = repo.find_commit(id).ok()?;
        let time = commit.time().ok()?;
        if time.seconds <= code + MARGIN {
            return None;
        }
        let parent = commit.parent_ids().next().map(|p| p.detach());
        match parent {
            Some(parent) if blob(parent) == Some(now) => id = parent,
            _ => return Some(time.format_or_unix(gix::date::time::format::SHORT)),
        }
    }
}

/// The commit that the notes on one of their branches had when the work after `before` began,
/// because both versions have the notes of today.
pub(crate) fn began(files: &Snapshot, before: &Snapshot, tip: ObjectId) -> Option<ObjectId> {
    let repo = files.repository();
    // A rebase keeps the time of the author, and a merge of the main branch makes `before` young.
    let written = |id| {
        let commit = repo.find_commit(id).ok()?;
        Some(commit.author().ok()?.seconds())
    };
    let own = repo.rev_walk([files.commit]).with_hidden([before.commit]);
    let own = own.all().into_iter().flatten().flatten().map(|c| c.id);
    let start = own.filter_map(written);
    let base = repo.find_commit(before.commit).ok()?.time().ok()?.seconds;
    let start = start.chain([base]).min()?;
    let mut id = tip;
    loop {
        let commit = repo.find_commit(id).ok()?;
        if commit.time().ok()?.seconds <= start {
            return Some(id);
        }
        // The oldest that is here, such as in a shallow clone, tells nothing about before.
        id = commit.parent_ids().next()?.detach();
    }
}

/// The text of a note in a commit of its branch. Empty if it was not there.
pub(crate) fn text_at(files: &Snapshot, commit: ObjectId, path: &str) -> Option<String> {
    let (repo, (_, inside)) = (files.repository(), files.home_of(path));
    let tree = repo.find_commit(commit).ok()?.tree().ok()?;
    let read = |id| String::from_utf8(repo.find_object(id).ok()?.data.clone()).ok();
    if let Some(entry) = tree.lookup_entry_by_path(inside).ok()? {
        return read(entry.object_id());
    }
    // It had another name then.
    let note = |text: &str| Some(Header::parse(text).ok()?.0.id);
    let ours = note(files.text(path)?)?;
    let all = tree.traverse().breadthfirst.files().ok()?.into_iter();
    let mut all = all.filter(|e| e.filepath.ends_with(b".md"));
    let old = all.find_map(|e| read(e.oid).filter(|t| note(t) == Some(ours)));
    Some(old.unwrap_or_default())
}

/// Whether the history of this code ever had a file.
pub fn had(files: &Snapshot, path: &str) -> bool {
    let walk = files.repository().rev_walk([files.commit]).all();
    walk.into_iter().flatten().flatten().any(|c| {
        let tree = c.object().ok().and_then(|c| c.tree().ok());
        tree.is_some_and(|t| t.lookup_entry_by_path(path).is_ok_and(|e| e.is_some()))
    })
}

/// Which of these paths and patterns with `*` or `?` a commit had, up to this version or the main
/// branch.
pub(crate) fn known<'a>(
    files: &Snapshot,
    main: Option<gix::ObjectId>,
    all: BTreeSet<&'a str>,
) -> BTreeSet<&'a str> {
    let (wild, mut left): (BTreeSet<_>, BTreeSet<_>) =
        all.into_iter().partition(|p| p.contains(['*', '?']));
    let tips = || [files.commit].into_iter().chain(main);
    let root = files.root().to_string_lossy();
    let ever = |place: &&str| {
        let place = place.replace('[', "\\[");
        let specs = [
            format!(":(top,glob){place}"),
            format!(":(top,glob){place}/**"),
        ];
        let tips: Vec<_> = tips().map(|id| id.to_string()).collect();
        // A file that came and went on a merged branch shows only in the full history.
        let mut args = vec!["-C", &*root, "--no-literal-pathspecs", "log", "-1"];
        args.extend(["--format=%H", "--full-history"]);
        args.extend(tips.iter().map(String::as_str));
        args.push("--");
        args.extend(specs.iter().map(String::as_str));
        crate::git(&args).is_ok_and(|out| !out.trim().is_empty())
    };
    let mut found: BTreeSet<_> = wild.into_iter().filter(ever).collect();
    // One walk is enough for all the others.
    for commit in files
        .repository()
        .rev_walk(tips())
        .all()
        .into_iter()
        .flatten()
        .flatten()
    {
        if left.is_empty() {
            break;
        }
        let tree = commit.object().ok().and_then(|c| c.tree().ok());
        let Some(tree) = tree else { continue };
        let there = |p: &str| tree.lookup_entry_by_path(p).is_ok_and(|e| e.is_some());
        found.extend(left.extract_if(.., |p| there(p)));
    }
    found
}

/// A few lines about the changes, for an answer that also names notes.
/// Also returns the pull requests that these changes name.
pub fn about(files: &Snapshot, path: &str, name: Option<&str>) -> Result<(Vec<String>, Vec<u64>)> {
    let found = history(files, path, name, DAYS)?;
    let times = match found.changes.len() {
        0 => "not changed".to_owned(),
        1 => "changed once".to_owned(),
        2 => "changed twice".to_owned(),
        n => format!("changed {n} times"),
    };
    let mut first = format!("{times} in the last 12 months");
    if let Some(day) = &found.since {
        first += &format!(", under this path since {day}");
    }
    if found.cut {
        first += ". This clone lacks older commits, so there may be more";
    }
    let (mut out, mut pulls) = (vec![first], Vec::new());
    for c in found.changes.iter().take(SHOWN) {
        pulls.extend(github::pull(&c.subject));
        let subject = &c.subject[..c.subject.floor_char_boundary(SUBJECT)];
        out.push(format!("  {} {} {subject}", c.day, &c.commit[..7]));
    }
    Ok((out, pulls))
}

/// Why a commit was made. A merge by GitHub names only its number in the first line and the title
/// of the pull request below, and one by `undercar approve` has the reason in what it approved.
fn reason(repo: &Repository, commit: &gix::Commit) -> Result<String> {
    let message = commit.message()?;
    let first = message.summary().to_string();
    if let Some(rest) = first.strip_prefix("Merge pull request ") {
        let number = rest.split(' ').next().unwrap_or_default();
        let body = message.body().map(|b| b.without_trailer().to_string());
        let title = body.and_then(|b| {
            b.lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .map(str::to_owned)
        });
        return Ok(title.map_or(first.clone(), |t| format!("{t} ({number})")));
    }
    if first == crate::branch::APPROVED
        && let Some(change) = commit.parent_ids().nth(1)
    {
        return Ok(repo.find_commit(change)?.message()?.summary().to_string());
    }
    Ok(first)
}

/// Every version of a note, newest first: when it changed, why, and how it answered then.
/// `CODE@COMMIT` reads one of them in full.
pub fn versions(files: &Snapshot, path: &str) -> Result<String> {
    let code = Code::of_file(path).map_or_else(|| path.to_owned(), |c| c.to_string());
    let (repo, (tip, inside)) = (files.repository(), files.home_of(path));
    let header = files.text(path).and_then(|t| Header::parse(t).ok());
    let was = header.map(|(h, _)| h.was).unwrap_or_default();
    let mine = |p: &str| {
        let named = Code::of_file(p).map(|c| c.to_string());
        p == inside || named.is_some_and(|c| p.ends_with(".md") && (c == code || was.contains(&c)))
    };
    let oldest = repo.shallow_commits()?;
    let (mut all, mut next) = (Vec::<(String, String, String, String)>::new(), Some(tip));
    let mut answer: Option<(gix::ObjectId, String)> = None;
    let mut pending: Option<(String, String, String)> = None;
    let mut add = |known: &Option<(gix::ObjectId, String)>, p: Option<(String, String, String)>| {
        if let (Some((_, lead)), Some((day, commit, why))) = (known, p) {
            all.push((day, commit, why, lead.clone()));
        }
    };
    // Along the first parents, so that every step is a state that others could see.
    let mut cut = false;
    while let Some(id) = next {
        let commit = repo.find_commit(id)?;
        let mut blob = None;
        for entry in commit.tree()?.traverse().breadthfirst.files()? {
            if entry.mode.is_blob() && mine(&entry.filepath.to_string()) {
                blob = Some(entry.oid);
            }
        }
        if answer.as_ref().map(|(b, _)| *b) != blob {
            add(&answer, pending.take());
            answer = match blob {
                Some(blob) => {
                    let data = repo.find_object(blob)?;
                    let text = String::from_utf8_lossy(&data.data).into_owned();
                    Some((blob, report::lead(&text, LEAD).unwrap_or_default()))
                }
                None => None,
            };
        }
        let day = commit
            .time()?
            .format_or_unix(gix::date::time::format::SHORT);
        let why = reason(repo, &commit)?;
        pending = Some((day, id.to_string()[..7].to_owned(), why));
        cut = oldest.as_ref().is_some_and(|all| all.contains(&id));
        next = match cut {
            true => None,
            false => commit.parent_ids().next().map(|p| p.detach()),
        };
    }
    add(&answer, pending);
    let mut out = format!(
        "{code} has {}, newest first\n",
        report::count(all.len(), "version")
    );
    if files.files.get(path).is_some_and(|f| f.uncommitted) {
        out += "It is also edited here, and that does not count yet\n";
    }
    for (i, (day, commit, why, lead)) in all.iter().enumerate() {
        let _ = writeln!(out, "\n{day} {commit} {why}");
        let before = all.get(i + 1).map(|v| &v.3);
        let _ = match before == Some(lead) {
            true => writeln!(out, "  same answer, other text changed"),
            false => writeln!(out, "  {lead}"),
        };
    }
    let _ = writeln!(
        out,
        "\nundercar read {code}@COMMIT shows a version in full. Only the newest one holds today"
    );
    if cut {
        out += "This clone lacks older commits, so there may be more versions\n";
    }
    Ok(out)
}

/// Test files that changed in the same commits, and how often.
pub fn tests(files: &Snapshot, path: &str, name: Option<&str>) -> Result<HashMap<String, usize>> {
    let repo = files.repository();
    let found = history(files, path, name, TESTED)?;
    let mut counts = HashMap::<String, usize>::new();
    for change in found.changes.iter().take(COMMITS) {
        let names = paths(repo, ObjectId::from_hex(change.commit.as_bytes())?)?;
        if names.len() > WIDE {
            continue;
        }
        let known = |n: &String| is_test(n) && n != path && files.files.contains_key(n);
        for name in names.into_iter().filter(known) {
            *counts.entry(name).or_default() += 1;
        }
    }
    Ok(counts)
}

/// The files that a commit changed. Empty for the first commit.
fn paths(repo: &Repository, commit: ObjectId) -> Result<Vec<String>> {
    let commit = repo.find_commit(commit)?;
    let Some(parent) = commit.parent_ids().next() else {
        return Ok(Vec::new());
    };
    let (new, old) = (commit.tree()?, repo.find_commit(parent)?.tree()?);
    let mut options = gix::diff::Options::default();
    options.track_rewrites(None);
    let changes = repo.diff_tree_to_tree(&old, &new, options)?;
    let names = changes.iter().filter(|c| c.entry_mode().is_blob());
    Ok(names.map(|c| c.location().to_string()).collect())
}

/// Whether somebody took back a change of a file.
pub enum Revert {
    /// The newest change that was taken back and has not returned since.
    Stands(Change),
    /// Something was taken back, but it returned or was part of a very large commit.
    Unclear,
}

/// What was taken back in these paths within a year. A path that is missing here had no revert.
/// Fails for a shallow clone, which cannot tell.
pub fn reverts(files: &Snapshot, wanted: &[&str]) -> Result<HashMap<String, Revert>> {
    let mut repo = files.repository().clone();
    repo.object_cache_size_if_unset(32 << 20);
    if repo.is_shallow()? {
        return Err("a shallow clone has no full history".into());
    }
    // What later commits say: the commits that they revert, and their titles.
    let (mut undone, mut later) = (Vec::<String>::new(), Vec::<String>::new());
    let mut out = HashMap::new();
    for commit in repo.rev_walk([files.commit]).sorting(since(DAYS)?).all()? {
        let commit = commit?;
        let object = commit.object()?;
        let message = object.message_raw_sloppy().to_string();
        let id = commit.id.to_string();
        let subject = message.lines().next().unwrap_or_default().trim();
        if let Some((title, target)) = reverted(&message) {
            let back = undone.iter().any(|u| id.starts_with(u.as_str()))
                || later.iter().any(|l| same(l, title));
            // Taking back a revert brings the change back.
            let again = reverted(title).is_some() || subject.starts_with("Reapply");
            undone.extend(target.map(str::to_owned));
            let names = paths(&repo, commit.id)?;
            let clear = !back && !again && names.len() <= WIDE;
            for path in names.into_iter().filter(|n| wanted.contains(&n.as_str())) {
                if matches!(out.get(&path), Some(Revert::Stands(_))) {
                    continue;
                }
                let found = match clear {
                    false => Revert::Unclear,
                    true => Revert::Stands(Change {
                        day: object
                            .time()?
                            .format_or_unix(gix::date::time::format::SHORT),
                        commit: id.clone(),
                        subject: title[..title.floor_char_boundary(SUBJECT)].to_owned(),
                    }),
                };
                out.insert(path, found);
            }
        }
        later.push(subject.to_owned());
    }
    Ok(out)
}

/// The title of the change that a commit takes back, and its commit if the message names it.
fn reverted(message: &str) -> Option<(&str, Option<&str>)> {
    let subject = message.lines().next()?.trim();
    let target = message.split_once("This reverts commit ").map(|(_, t)| {
        let end = t.find(|c: char| !c.is_ascii_hexdigit());
        &t[..end.unwrap_or(t.len())]
    });
    let target = target.filter(|t| t.len() >= 7);
    let rest = subject.strip_prefix("Revert");
    let rest = rest.map(|r| r.strip_prefix("ed").unwrap_or(r));
    // `Revertible` is another word.
    let rest = rest.filter(|r| !r.starts_with(char::is_alphanumeric));
    if rest.is_none() && target.is_none() {
        return None;
    }
    let quoted = subject.split_once('"');
    let quoted = quoted.and_then(|(_, r)| Some(r.rsplit_once('"')?.0));
    Some((quoted.unwrap_or(subject), target))
}

/// Whether a later commit brings a change back: it has its title or names the same issue.
fn same(later: &str, title: &str) -> bool {
    let numbers = |text: &str| -> Vec<String> {
        let parts = text.split('#').skip(1);
        let number = |p: &str| p.chars().take_while(char::is_ascii_digit).collect();
        parts
            .map(number)
            .filter(|n: &String| !n.is_empty())
            .collect()
    };
    let known = numbers(later);
    reverted(later).is_none()
        && (later.contains(title) || numbers(title).iter().any(|n| known.contains(n)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_revert_names_what_it_takes_back() {
        for (message, want) in [
            (
                "Revert \"Add x (#12)\" (#13)\n\nThis reverts commit abcdef1234.",
                Some(("Add x (#12)", Some("abcdef1234"))),
            ),
            (
                "Reverted \"Add \"x\" to y\"",
                Some(("Add \"x\" to y", None)),
            ),
            (
                "Go back to one thread\n\nThis reverts commit abcdef1.",
                Some(("Go back to one thread", Some("abcdef1"))),
            ),
            ("Revertible migrations", None),
            ("Add x", None),
        ] {
            assert_eq!(reverted(message), want, "{message}");
        }
        assert!(same("Reapply \"Add x (#12)\" (#20)", "Add x (#12)"));
        assert!(same("Fixed #12 -- Did it better.", "Fixed #12 -- Did it."));
        assert!(!same("Fixed #123 -- Other.", "Fixed #12 -- Did it."));
    }
}
