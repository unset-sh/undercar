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
    time::{Duration, SystemTime},
};

/// How long Git may take to write its files.
const LOCK: Duration = Duration::from_secs(10 * 60);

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
/// `None` while Git is writing, because nobody can tell yet, and the next call will.
pub fn by_agent<'a>(log: &Log, files: &[Written<'a>]) -> Option<BTreeSet<&'a str>> {
    if files.is_empty() {
        return Some(BTreeSet::new());
    }
    let root = &log.here.root;
    if writing(root) {
        return None;
    }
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
    Some(out)
}

/// Whether a command such as a pull of another agent is at work. A lock that is older was left
/// behind.
fn writing(root: &Path) -> bool {
    let lock = snapshot::open(root).map(|r| r.git_dir().join("index.lock"));
    let made = lock
        .ok()
        .and_then(|l| std::fs::metadata(l).ok()?.modified().ok());
    made.is_some_and(|t| t.elapsed().is_ok_and(|age| age < LOCK))
}

/// Whether a folder above the file has a repository of its own, such as a submodule or a worktree.
/// Git here says nothing about it.
fn apart(root: &Path, path: &str) -> bool {
    let above = Path::new(path).ancestors().skip(1);
    let mut above = above.filter(|a| !a.as_os_str().is_empty());
    above.any(|a| root.join(a).join(".git").exists())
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
    let (nested, files): (Vec<_>, Vec<&Written>) = files.iter().partition(|f| apart(root, f.path));
    let mut out: BTreeSet<_> = nested.into_iter().map(|f| f.path).collect();
    if files.is_empty() {
        return Ok(out);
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
    let open = status.split('\0').filter(|l| l.len() > 3);
    // Git never wrote a file that it does not know.
    let (new, open): (Vec<_>, Vec<_>) = open.partition(|l| l.starts_with("??"));
    let mut open: BTreeSet<_> = open.iter().filter_map(|l| l.get(3..)).collect();
    let repo = snapshot::open(root)?;
    let main = others::Others::new(root).and_then(|o| {
        let id = repo.rev_parse_single(&*o.main_reference()).ok()?;
        Some(id.detach())
    });
    if !open.is_empty() {
        let brought = brought(&repo, root, &open, main);
        open.retain(|p| !brought.contains(*p));
    }
    open.extend(new.iter().filter_map(|l| l.get(3..)));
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
            if commit.changed(&repo, root, f.path, main, &mut resolved)? {
                return Ok(true);
            }
        }
        Ok(false)
    };
    for file in files {
        if own(file)? {
            out.insert(file.path);
        }
    }
    Ok(out)
}

/// The files with open changes that are as another commit has them, or as Git left them when it
/// stopped at a conflict. Other ways to bring in changes leave no trace that can be told from an
/// edit, such as a file that `git merge --squash` joined from both sides.
fn brought(
    repo: &gix::Repository,
    root: &Path,
    open: &BTreeSet<&str>,
    main: Option<ObjectId>,
) -> BTreeSet<String> {
    let folder = repo.git_dir();
    if folder.join("MERGE_HEAD").exists() {
        // A Git before 2.38 cannot tell.
        return merged(root, open).unwrap_or_default();
    }
    let mut out = BTreeSet::new();
    let picks = ["CHERRY_PICK_HEAD", "REVERT_HEAD", "REBASE_HEAD"];
    let picks = picks.iter().filter(|n| folder.join(n).exists());
    let picks = picks.filter_map(|n| Some(repo.rev_parse_single(*n).ok()?.detach()));
    let picks: Vec<_> = picks.collect();
    if !picks.is_empty() {
        let marks = open.iter().filter(|p| marked(root, p));
        out.extend(marks.map(|p| (*p).to_owned()));
    }
    let Ok(head) = repo.head_id() else {
        return out;
    };
    for commit in picks.into_iter().chain(main) {
        let of = |id, path| version(repo, id, path).ok().flatten();
        let mut paths: Vec<_> = open.iter().copied().collect();
        // Only what differs there can have come from there.
        paths.retain(|p| {
            let there = of(commit, p);
            there.is_some() && there != of(head.detach(), p)
        });
        if paths.is_empty() {
            continue;
        }
        if let Ok(edited) = differ(root, &commit.to_string(), &paths) {
            let same = paths.iter().filter(|p| !edited.contains(**p));
            out.extend(same.map(|p| (*p).to_owned()));
        }
    }
    out
}

/// The files here that are not as in this commit or tree.
fn differ(root: &Path, from: &str, paths: &[&str]) -> Result<BTreeSet<String>> {
    let args = [
        "--literal-pathspecs",
        "diff",
        "--name-only",
        "-z",
        from,
        "--",
    ];
    let names = git(root, &[&args, paths].concat(), &[], None)?;
    Ok(names.split('\0').map(str::to_owned).collect())
}

/// Whether a file still has the marks of a conflict. They name the two sides in words that depend
/// on the command.
fn marked(root: &Path, path: &str) -> bool {
    let text = std::fs::read(root.join(path)).unwrap_or_default();
    let mut lines = text.split(|b| *b == b'\n');
    lines.any(|l| l.starts_with(b"<<<<<<< "))
}

/// The files that are still as Git left them in a merge that waits for its commit.
fn merged(root: &Path, open: &BTreeSet<&str>) -> Result<BTreeSet<String>> {
    let (tree, conflicts) = others::merge(&root.to_string_lossy(), "HEAD", "MERGE_HEAD")?;
    let paths: Vec<_> = open.iter().copied().collect();
    let edited = differ(root, &tree, &paths)?;
    let same = open
        .iter()
        .filter(|p| !edited.contains(**p) || conflicts.iter().any(|c| c == *p) && marked(root, p));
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
    /// `None` if Git keeps no such record here, or has deleted it.
    fn read(repo: &gix::Repository) -> Result<Option<Self>> {
        let head = repo.head()?;
        let mut record = head.log_iter();
        let Some(lines) = record.all()? else {
            return Ok(None);
        };
        let (mut out, mut empty) = (Vec::new(), true);
        for line in lines {
            let line = line?;
            empty = false;
            // The others, such as `merge`, `pull`, `checkout` and `reset`, bring what exists.
            // Going on with a rebase commits what the agent resolved or edited.
            let made = [&b"commit"[..], b"revert", b"rebase (continue)"];
            if made.iter().any(|m| line.message.starts_with(m)) {
                out.push(Commit {
                    second: line.signature.time()?.seconds,
                    before: line.previous_oid(),
                    id: line.new_oid(),
                });
            }
        }
        Ok((!empty).then_some(Self(out)))
    }
}

impl Commit {
    fn within(&self, repo: &gix::Repository, main: ObjectId) -> bool {
        let base = repo.merge_base(self.id, main);
        base.is_ok_and(|base| base.is_some_and(|b| b.detach() == self.id))
    }

    /// Whether the agent changed the file in it. `resolved` keeps what is known about merges.
    fn changed(
        &self,
        repo: &gix::Repository,
        root: &Path,
        path: &str,
        main: Option<ObjectId>,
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
            // As after `git merge --squash`. Once this commit is on the main branch, both are the same.
            let same = match main {
                Some(main) => now == version(repo, main, path)? && !self.within(repo, main),
                None => false,
            };
            return Ok(!same);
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
