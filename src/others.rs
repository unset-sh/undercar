//! What others changed at the same time: on branches that are not merged yet, and on the main
//! branch since this work began. Git knows both, as far as somebody pushed them.
use crate::{Result, connect::clean_git, git, git_output, log::Row, report::short};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    path::Path,
    process::Stdio,
};

/// Undercar's own copies of the branches. Moving `origin/*` in the background would change what
/// a rebase or `git push --force-with-lease` of the agent means.
const COPIES: &str = "refs/undercar/heads/";
/// Where a clone puts them, until the first copies are here.
const CLONED: &str = "refs/remotes/origin/";
/// Older work is more likely forgotten than going on.
const SINCE: &str = "--since=2.days";
/// Branches named for one file, and files named at the end.
const BRANCHES: usize = 2;
const FILES: usize = 5;
const SUBJECT: usize = 100;

/// Starts to fetch the branches, and does not wait for it. Returns whether it could.
pub fn fetch(root: &Path) -> bool {
    let whole = clean_git(root)
        .args(["rev-parse", "--is-shallow-repository"])
        .output();
    // Into a shallow clone, Git would fetch each branch with its whole history.
    if !whole.is_ok_and(|o| o.stdout.starts_with(b"false")) {
        return false;
    }
    let mut git = clean_git(root);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut git, 0);
    git.args(["fetch", "--quiet", "--prune", "--no-tags"])
        .args(["--no-write-fetch-head", "--no-auto-gc"])
        .args(["--no-recurse-submodules", "--refmap=", "origin"])
        .arg(format!("+refs/heads/*:{COPIES}*"))
        // Notes and logs, which have histories of their own.
        .arg("^refs/heads/undercar/*")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    git.spawn().is_ok()
}

/// Whether the newest commit here was made after this line of the log.
pub fn after(root: &Path, row: &Row) -> bool {
    let time = git(&["-C", &root.to_string_lossy(), "log", "-1", "--format=%ct"]);
    let time = time.ok().and_then(|t| t.trim().parse().ok());
    let time = time.and_then(|t| jiff::Timestamp::from_second(t).ok());
    let start = row.time.parse::<jiff::Timestamp>().ok();
    // Git leaves out the parts of a second.
    time.zip(start)
        .is_some_and(|(t, s)| t.as_second() >= s.as_second())
}

/// Whether a shell takes these words as they are. A branch name can hold `$(...)` or `;`, and an
/// agent may run the command that it is shown.
fn plain(words: &str) -> bool {
    let fine = |c: char| c.is_alphanumeric() || " ./_-+@:".contains(c);
    words.chars().all(fine)
}

pub struct Others {
    root: String,
    /// `COPIES` or `CLONED`.
    prefix: &'static str,
    /// The name of the main branch, without the prefix.
    main: String,
}

struct Change {
    branch: String,
    ago: String,
    subject: String,
}

impl Others {
    /// `None` if no main branch was fetched, or if the history here is not whole.
    pub fn new(root: &Path) -> Option<Self> {
        let root = root.to_string_lossy().into_owned();
        let run = |args: &[&str]| git(&[&["-C", &root], args].concat()).ok();
        if run(&["rev-parse", "--is-shallow-repository"])?.trim() != "false" {
            return None;
        }
        let head = run(&["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"]);
        let head = head.and_then(|h| Some(h.trim().strip_prefix(CLONED)?.to_owned()));
        let names = head
            .into_iter()
            .chain(["main", "master"].map(str::to_owned));
        let names: Vec<_> = names.collect();
        let (prefix, main) = [COPIES, CLONED].iter().find_map(|prefix| {
            let there = |name: &&String| {
                run(&[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    &format!("{prefix}{name}"),
                ])
                .is_some()
            };
            Some((*prefix, names.iter().find(there)?.clone()))
        })?;
        Some(Self { root, prefix, main })
    }

    fn git(&self, args: &[&str]) -> Result<String> {
        git(&[&["-C", &self.root], args].concat())
    }

    fn reference(&self, branch: &str) -> String {
        format!("{}{branch}", self.prefix)
    }

    /// The newest change of each file in these commits, per branch, the newest first.
    fn changes(&self, commits: &[&str], paths: &[&str]) -> Result<BTreeMap<String, Vec<Change>>> {
        // No path or subject can hold these two characters.
        let args = [
            "log",
            "--no-merges",
            "--source",
            "--name-only",
            "--format=%x1e%S%x1f%cr%x1f%s",
        ];
        let raw = self.git(&[&args, commits, &["--"], paths].concat())?;
        let mut out: BTreeMap<String, Vec<Change>> = BTreeMap::new();
        for commit in raw.split('\x1e').skip(1) {
            let mut lines = commit.lines();
            let head: Vec<_> = lines.next().unwrap_or_default().split('\x1f').collect();
            let [branch, ago, subject] = head[..] else {
                continue;
            };
            let branch = branch.strip_prefix(self.prefix).unwrap_or(branch);
            for path in lines.filter(|l| paths.contains(l)) {
                let all = out.entry(path.to_owned()).or_default();
                if all.iter().all(|c| c.branch != branch) {
                    all.push(Change {
                        branch: branch.into(),
                        ago: ago.into(),
                        subject: short(subject, SUBJECT),
                    });
                }
            }
        }
        Ok(out)
    }

    /// Merges two commits without touching a file. Returns the tree and the files in conflict.
    fn merge(&self, ours: &str, theirs: &str) -> Result<(String, Vec<String>)> {
        let args = ["merge-tree", "--write-tree", "--name-only", "-z"];
        let words = ["-C", &self.root];
        let out = git_output(&[&words, &args[..], &["--no-messages", ours, theirs]].concat())?;
        // 1 means conflicts, and anything above that a failure, such as a Git before 2.38.
        if !matches!(out.status.code(), Some(0 | 1)) {
            return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
        }
        let text = String::from_utf8(out.stdout)?;
        let mut parts = text.split('\0').filter(|p| !p.is_empty());
        let tree = parts.next().ok_or("Git named no tree")?.trim().to_owned();
        Ok((tree, parts.map(str::to_owned).collect()))
    }

    /// Whether the main branch has all that a branch did to a file, as after a squash.
    fn arrived(&self, branch: &str, path: &str) -> bool {
        let main = self.reference(&self.main);
        let Ok((tree, conflicts)) = self.merge(&main, &self.reference(branch)) else {
            return false;
        };
        !conflicts.iter().any(|c| c == path)
            && self
                .git(&["diff", "--quiet", &main, &tree, "--", path])
                .is_ok()
    }

    /// What an agent should know before it changes these files, each with its text and a word for
    /// the log. Empty if Git cannot tell.
    pub fn about(&self, paths: &[&str]) -> Vec<(String, String, &'static str)> {
        if paths.is_empty() {
            return Vec::new();
        }
        let main = self.reference(&self.main);
        let not = format!("^{main}");
        let own = self.git(&["branch", "--show-current"]).unwrap_or_default();
        // What this branch once pushed may be an older form of its own commits.
        let own = format!("--exclude={}", self.reference(own.trim()));
        let all = format!("--glob={}*", self.prefix);
        let there: Vec<&str> = match own.ends_with('/') {
            true => vec![SINCE, &all, "^HEAD", &not],
            false => vec![SINCE, &own, &all, "^HEAD", &not],
        };
        let branches = self.changes(&there, paths).unwrap_or_default();
        let newer = self.changes(&[&main, "^HEAD"], paths).unwrap_or_default();
        let mut out = Vec::new();
        for path in paths {
            let mut text = String::new();
            let same = || self.git(&["diff", "--quiet", "HEAD", &main, "--", path]);
            if let Some(c) = newer.get(*path).and_then(|all| all.first())
                && same().is_err()
            {
                let _ = writeln!(
                    text,
                    "{path} is newer on {}, changed {}: \"{}\". Your branch does not have that yet.",
                    self.main, c.ago, c.subject
                );
            }
            let result = if text.is_empty() { "branch" } else { "main" };
            let open = branches.get(*path).into_iter().flatten();
            let open = open.filter(|c| !self.arrived(&c.branch, path));
            for c in open.take(BRANCHES) {
                let _ = write!(
                    text,
                    "{path} also changed on the branch {}, {}: \"{}\".",
                    c.branch, c.ago, c.subject
                );
                let command = format!("{main}...{} -- {path}", self.reference(&c.branch));
                if plain(&command) {
                    let _ = write!(text, " See it: git diff {command}");
                }
                text.push('\n');
            }
            if !text.is_empty() {
                out.push(((*path).to_owned(), text, result));
            }
        }
        out
    }

    /// The files in which the commits here conflict with the main branch.
    pub fn conflicts(&self) -> Result<Vec<String>> {
        let (_, files) = self.merge("HEAD", &self.reference(&self.main))?;
        let files: BTreeSet<_> = files.into_iter().collect();
        Ok(files.into_iter().collect())
    }

    pub fn message(&self, files: &[String]) -> String {
        let mut names = files[..files.len().min(FILES)].join(", ");
        if files.len() > FILES {
            let _ = write!(names, " and {} more", files.len() - FILES);
        }
        format!(
            "Your commits conflict with {} in {names}. If this work is meant to go in, merge {0} and solve it now, while you know what your side means. If not, say so in your answer. You are told this once per file.\n",
            self.main
        )
    }
}
