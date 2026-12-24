//! Which of the files that changed on disk the agent itself changed. A merge, another branch, a
//! build and a sync of the notes write files too, and none of them is the agent's work.
use crate::{
    Result,
    branch::{Notes, mounted},
    connect::git,
    hook,
    log::{Event, Log, Row},
    others, snapshot,
};
use gix::ObjectId;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    time::SystemTime,
};

/// A file that is newer than the last line about it.
pub struct Written<'a> {
    /// From the root.
    pub path: &'a str,
    pub last: &'a Row,
    pub time: SystemTime,
}

impl Written<'_> {
    /// Whether something done at this second, such as a commit, holds what was written. `known`
    /// says whether the log has a change of the file. The commit can be of that one, and then
    /// something else wrote the file later.
    fn held(&self, second: i64, known: bool) -> bool {
        let written = jiff::Timestamp::try_from(self.time);
        let written = written.is_ok_and(|t| second >= t.as_second());
        let last = self.last.time.parse::<jiff::Timestamp>();
        written || !known && last.is_ok_and(|t| second >= t.as_second())
    }
}

/// The files among these that the agent changed. Git does not know about other programs, so a
/// file that a person edits in the same folder counts too. Where Git cannot tell, all count.
pub fn by_agent<'a>(log: &Log, files: &[Written<'a>]) -> BTreeSet<&'a str> {
    if files.is_empty() {
        return BTreeSet::new();
    }
    let root = &log.here.root;
    let config = hook::settings(root).filter(|c| mounted(root, c));
    let note = |f: &&Written| {
        let config = config.as_ref();
        config.is_some_and(|c| c.on_branch(f.path).is_some())
    };
    let (notes, code): (Vec<_>, Vec<_>) = files.iter().partition(note);
    let all = |files: &[&Written<'a>]| files.iter().map(|f| f.path).collect();
    let mut out: BTreeSet<_> = in_code(root, log, &code).unwrap_or_else(|_| all(&code));
    if let Some(config) = config.filter(|_| !notes.is_empty()) {
        let edits = Notes::new(root, &config).and_then(|n| n.edits());
        out.extend(match edits {
            Ok(edits) => {
                let open: BTreeSet<_> = edits.iter().map(|e| e.path.as_str()).collect();
                let open = |f: &Written| config.on_branch(f.path).is_some_and(|p| open.contains(p));
                let own = notes.iter().filter(|f| open(f) || saved(log, f));
                own.map(|f| f.path).collect()
            }
            Err(_) => all(&notes),
        });
    }
    out
}

fn known(log: &Log, path: &str) -> bool {
    let mut rows = log.rows.iter();
    rows.any(|r| r.event == Event::Change && r.target == path)
}

/// Whether the agent saved the note since it was written. Then it is no edit any more.
fn saved(log: &Log, file: &Written) -> bool {
    let known = known(log, file.path);
    let rows = log.rows.iter().filter(|r| r.event == Event::Saved);
    let mut rows = rows.filter(|r| r.target == file.path);
    rows.any(|r| {
        let time = r.time.parse::<jiff::Timestamp>();
        time.is_ok_and(|t| file.held(t.as_second(), known))
    })
}

fn in_code<'a>(root: &Path, log: &Log, files: &[&Written<'a>]) -> Result<BTreeSet<&'a str>> {
    if files.is_empty() {
        return Ok(BTreeSet::new());
    }
    let paths: Vec<_> = files.iter().map(|f| f.path).collect();
    let args = [
        "--no-optional-locks",
        "--literal-pathspecs",
        "status",
        "--porcelain",
        "-z",
        "--no-renames",
        "--untracked-files=all",
        "--",
    ];
    let status = git(root, &[&args, &paths[..]].concat(), &[], None)?;
    let open = status.split('\0').filter_map(|l| l.get(3..));
    let mut open: BTreeSet<_> = open.filter(|p| !p.is_empty()).collect();
    let repo = snapshot::open(root)?;
    let merging = repo.git_dir().join("MERGE_HEAD").exists();
    if merging && !open.is_empty() {
        let merged = merged(root, &open)?;
        open.retain(|p| !merged.contains(*p));
    }
    let commits = Commits::read(&repo)?;
    let head = repo.head_id()?.detach();
    let mut resolved = BTreeMap::new();
    let mut own = |f: &Written| -> Result<bool> {
        if open.contains(f.path) {
            return Ok(true);
        }
        // Git ignores it, as it does with what a build makes.
        if version(&repo, head, f.path)?.is_none() {
            return Ok(false);
        }
        let Some(commits) = &commits else {
            return Ok(true);
        };
        let known = known(log, f.path);
        for commit in commits.0.iter().filter(|c| f.held(c.second, known)) {
            if commit.changed(&repo, root, f.path, &mut resolved)? {
                return Ok(true);
            }
        }
        Ok(false)
    };
    let mut out = BTreeSet::new();
    for file in files {
        if own(file)? {
            out.insert(file.path);
        }
    }
    Ok(out)
}

/// The files that are still as Git left them in a merge that waits for its commit.
fn merged(root: &Path, open: &BTreeSet<&str>) -> Result<BTreeSet<String>> {
    let (tree, conflicts) = others::merge(&root.to_string_lossy(), "HEAD", "MERGE_HEAD")?;
    let paths: Vec<_> = open.iter().copied().collect();
    let args = [
        "--literal-pathspecs",
        "diff",
        "--name-only",
        "-z",
        &tree,
        "--",
    ];
    let edited = git(root, &[&args, &paths[..]].concat(), &[], None)?;
    let edited: BTreeSet<_> = edited.split('\0').collect();
    let same = open.iter().filter(|p| {
        // Its marks name the two sides in words that depend on the command.
        let marked = || {
            let text = std::fs::read(root.join(p)).unwrap_or_default();
            let mut lines = text.split(|b| *b == b'\n');
            lines.any(|l| l.starts_with(b"<<<<<<< "))
        };
        !edited.contains(*p) || conflicts.iter().any(|c| c == *p) && marked()
    });
    Ok(same.map(|p| (*p).to_owned()).collect())
}

fn version(repo: &gix::Repository, commit: ObjectId, path: &str) -> Result<Option<ObjectId>> {
    // What a first commit follows.
    if commit.is_null() {
        return Ok(None);
    }
    let tree = repo.find_object(commit)?.peel_to_tree()?;
    let entry = tree.lookup_entry_by_path(path)?;
    Ok(entry.map(|e| e.object_id()))
}

/// The commits that were made in this folder, as Git's own record of `HEAD` has them. The history
/// does not say where a commit was made.
struct Commits(Vec<Commit>);

struct Commit {
    second: i64,
    /// What `HEAD` was before.
    before: ObjectId,
    id: ObjectId,
}

impl Commits {
    /// `None` if Git keeps no such record here.
    fn read(repo: &gix::Repository) -> Result<Option<Self>> {
        let head = repo.head()?;
        let mut record = head.log_iter();
        let Some(lines) = record.all()? else {
            return Ok(None);
        };
        let mut out = Vec::new();
        for line in lines {
            let line = line?;
            // The others, such as `merge`, `pull`, `checkout` and `reset`, bring what exists.
            let made = [&b"commit"[..], b"revert"];
            if made.iter().any(|m| line.message.starts_with(m)) {
                out.push(Commit {
                    second: line.signature.time()?.seconds,
                    before: line.previous_oid(),
                    id: line.new_oid(),
                });
            }
        }
        Ok(Some(Self(out)))
    }
}

impl Commit {
    /// Whether the agent changed the file in it. `resolved` keeps what is known about merges.
    fn changed(
        &self,
        repo: &gix::Repository,
        root: &Path,
        path: &str,
        resolved: &mut BTreeMap<ObjectId, Option<BTreeSet<String>>>,
    ) -> Result<bool> {
        let now = version(repo, self.id, path)?;
        if now == version(repo, self.before, path)? {
            return Ok(false);
        }
        let parents = repo.find_commit(self.id)?;
        let parents: Vec<_> = parents.parent_ids().map(gix::Id::detach).collect();
        for parent in &parents {
            if now == version(repo, *parent, path)? {
                return Ok(false);
            }
        }
        if parents.len() < 2 {
            return Ok(true);
        }
        // Git may have joined both sides by itself.
        let by_hand = resolved.entry(self.id).or_insert_with(|| {
            let id = self.id.to_string();
            let args = [
                "show",
                "--remerge-diff",
                "--format=",
                "--name-only",
                "-z",
                &id,
            ];
            let names = git(root, &args, &[], None).ok()?;
            Some(names.split('\0').map(|n| n.trim().to_owned()).collect())
        });
        // A Git before 2.35 cannot tell.
        Ok(by_hand.as_ref().is_none_or(|files| files.contains(path)))
    }
}
