//! When and why a file or function changed, from the commits themselves. Nothing is stored.
use crate::{Result, github, snapshot::Snapshot, symbols::symbols};
use gix::{
    ObjectId, Repository, revision::walk::Sorting, traverse::commit::simple::CommitTimeOrder,
};
use std::{
    collections::HashMap,
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

/// How far back it looks. Older changes say little about the code as it is.
const DAYS: u64 = 365;
/// Changes that an answer names. It counts the others.
const SHOWN: usize = 3;
const SUBJECT: usize = 100;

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

/// The changes of a path, or of one function in it, within the last year. Like `git log`, it
/// leaves out a merge that only takes over what one side already had.
pub fn history(files: &Snapshot, path: &str, name: Option<&str>) -> Result<History> {
    let mut repo = files.repository().clone();
    repo.object_cache_size_if_unset(32 << 20);
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let sorting = Sorting::ByCommitTimeCutoff {
        order: CommitTimeOrder::NewestFirst,
        seconds: i64::try_from(now.saturating_sub(DAYS * 24 * 60 * 60))?,
    };
    // The oldest commits of a shallow clone look as if they had added every file.
    let oldest = repo.shallow_commits()?;
    let mut out = History {
        cut: oldest.is_some(),
        ..History::default()
    };
    let mut reader = Reader {
        repo: &repo,
        path,
        name,
        files: HashMap::new(),
        texts: HashMap::new(),
    };
    for commit in repo.rev_walk([files.commit]).sorting(sorting).all()? {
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

/// A few lines about the changes, for an answer that also names notes.
/// Also returns the pull requests that these changes name.
pub fn about(files: &Snapshot, path: &str, name: Option<&str>) -> Result<(Vec<String>, Vec<u64>)> {
    let found = history(files, path, name)?;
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
