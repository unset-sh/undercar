//! What others changed at the same time: on branches that are not merged yet, and on the main
//! branch since this work began. Git knows both, as far as somebody pushed them.
use crate::{
    Result, branch,
    connect::{clean_git, now},
    git, git_output,
    log::{Event, Row},
    report::short,
    snapshot,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    path::{Path, PathBuf},
    process::{Child, Stdio},
    time::{Duration, Instant, SystemTime},
};

/// Undercar's own copies of the branches. Moving `origin/*` in the background would change what
/// a rebase or `git push --force-with-lease` of the agent means.
const COPIES: &str = "refs/undercar/heads/";
/// Where a clone puts them, until the first copies are here.
const CLONED: &str = "refs/remotes/origin/";
/// The main branch, when `undercar sync` looked whether it has the code that a note waits for.
pub(crate) const NEWEST: &str = "refs/undercar/main";
/// Older work is more likely forgotten than going on.
const SINCE: &str = "--since=2.days";
/// A branch without a commit for this long may be paused or dropped. While it rests, it is named
/// once per session and not at every file. Longer than most nights, so that work that goes on the
/// next morning counts as going on.
const QUIET: Duration = Duration::from_secs(12 * 60 * 60);
/// Stands in the log before the newest commit and the name of such a branch, with colons between
/// them. No branch name can hold a colon.
const ASLEEP: &str = "quiet:";
/// Branches named for one file, and files named at the end.
const BRANCHES: usize = 2;
const FILES: usize = 5;
const SUBJECT: usize = 100;

/// Starts to fetch the branches, and does not wait for it. `None` if it could not.
pub fn fetch(root: &Path) -> Option<Child> {
    let whole = clean_git(root)
        .args(["rev-parse", "--is-shallow-repository"])
        .output();
    // Into a shallow clone, Git would fetch each branch with its whole history.
    if !whole.is_ok_and(|o| o.stdout.starts_with(b"false")) {
        return None;
    }
    let mut git = clean_git(root);
    // Nobody waits for the end, so Git itself notes when it began, once all of it worked. Git runs
    // an alias with a shell that it brings along, also on Windows.
    let keep = r#"!f() { git "$@" && printf %s "$UNDERCAR_BEGAN" > "$UNDERCAR_FETCHED"; }; f"#;
    git.args(["-c", &format!("alias.undercar-fetch={keep}")])
        .arg("undercar-fetch")
        .env("UNDERCAR_BEGAN", now().to_string())
        .env("UNDERCAR_FETCHED", fetched_file(root)?);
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
    git.spawn().ok()
}

/// Holds when the copies of the branches were fetched, in seconds.
fn fetched_file(root: &Path) -> Option<PathBuf> {
    // Git uses it from the folder of the repository.
    std::path::absolute(branch::beside(root, "undercar-branches-fetched")?).ok()
}

/// Waits for a fetch. One that takes longer goes on by itself, and the next call sees it.
pub fn wait(mut fetch: Child, limit: Duration) {
    let end = Instant::now() + limit;
    while Instant::now() < end && fetch.try_wait().is_ok_and(|done| done.is_none()) {
        std::thread::sleep(Duration::from_millis(20));
    }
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

/// Which of these files differ from the last commit, or are not in it. `None` if Git cannot tell.
pub fn uncommitted(root: &Path, paths: &[&str]) -> Option<BTreeSet<String>> {
    let root = root.to_string_lossy();
    let status = ["--no-optional-locks", "-C", &root, "status", "--porcelain"];
    let how = ["-z", "--no-renames", "--untracked-files=all", "--"];
    let out = git(&[&status[..], &how, paths].concat()).ok()?;
    let paths = out.split('\0').filter_map(|l| l.get(3..));
    Some(paths.map(str::to_owned).collect())
}

/// How many lines of each of these files were added or removed here since a commit, at most. What
/// merges and the main branch brought does not count, nor what was taken back. Empty if it cannot
/// be told: during a merge, or once history was rewritten.
pub fn edited(root: &Path, since: &str, files: &[&str]) -> Result<BTreeMap<String, usize>> {
    let merging = snapshot::open(root)?.git_dir().join("MERGE_HEAD").exists();
    let main = Others::new(root).map(|o| format!("^{}", o.main_reference()));
    let root = root.to_string_lossy();
    let run = |args: &[&str]| git_output(&[&["-C", &*root], args].concat());
    let kept = ["merge-base", "--is-ancestor", since, "HEAD"];
    if merging || !run(&kept)?.status.success() {
        return Ok(BTreeMap::new());
    }
    let counts = |what: &[&str], all: &mut BTreeMap<String, usize>| -> Result<()> {
        let how = ["--no-ext-diff", "--no-renames", "--numstat", "-z"];
        let (name, more) = what.split_first().ok_or("expected a command")?;
        let out = run(&[&[*name], &how[..], more, &["--"], files].concat())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
        }
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.split('\0') {
            let parts: Vec<_> = line.trim_start().splitn(3, '\t').collect();
            // A binary file has no numbers.
            if let [added, removed, path] = parts[..]
                && let (Ok(added), Ok(removed)) = (added.parse::<usize>(), removed.parse::<usize>())
            {
                *all.entry(path.to_owned()).or_default() += added + removed;
            }
        }
        Ok(())
    };
    let (mut whole, mut own) = (BTreeMap::new(), BTreeMap::new());
    counts(&["diff", since], &mut whole)?;
    if whole.is_empty() {
        return Ok(whole);
    }
    let range = format!("{since}..HEAD");
    let mut log = vec!["log", "--no-merges", "--first-parent", "--format=", &range];
    log.extend(main.as_deref());
    counts(&log, &mut own)?;
    counts(&["diff", "HEAD"], &mut own)?;
    let least = |(path, n): (String, usize)| {
        let n = n.min(own.get(&path).copied().unwrap_or_default());
        (n > 0).then_some((path, n))
    };
    Ok(whole.into_iter().filter_map(least).collect())
}

/// Whether a shell takes these words as they are. A branch name can hold `$(...)` or `;`, and an
/// agent may run the command that it is shown.
pub(crate) fn plain(words: &str) -> bool {
    let fine = |c: char| c.is_alphanumeric() || " ./_-+@:".contains(c);
    words.chars().all(fine)
}

/// Merges two commits without touching a file. Returns the tree and the files in conflict.
pub(crate) fn merge(root: &str, ours: &str, theirs: &str) -> Result<(String, Vec<String>)> {
    let args = ["merge-tree", "--write-tree", "--name-only", "-z"];
    let words = ["-C", root];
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

pub struct Others {
    root: String,
    /// `COPIES` or `CLONED`.
    prefix: &'static str,
    /// The name of the main branch, without the prefix.
    main: String,
}

/// Why the work of a branch looks finished.
pub(crate) enum Left {
    Gone,
    Merged,
}

/// What an agent should know about a file before it changes it.
pub struct Told {
    pub path: String,
    pub text: String,
    /// `main` or `branch`, for the log.
    pub result: &'static str,
    /// The branches that the text names, for the log.
    pub branches: String,
}

/// The quiet branches that these lines of the log name, each with its newest commit, as far as the
/// agent still knows them.
pub fn quiet<'a>(rows: impl IntoIterator<Item = &'a Row>) -> BTreeSet<String> {
    let mut told = BTreeSet::new();
    for row in rows {
        // The client shortened its history, so the line about the branch may be gone.
        if row.event == Event::Told && row.tool == "SessionStart" {
            told.clear();
        }
        if row.event == Event::Elsewhere {
            let names = row.detail.split(' ');
            told.extend(names.filter_map(|n| Some(n.strip_prefix(ASLEEP)?.to_owned())));
        }
    }
    told
}

struct Change {
    branch: String,
    ago: String,
    subject: String,
}

/// Whether the subject of a merge commit says that it took in this branch, as Git, GitHub and
/// GitLab write it.
fn took_in(subject: &str, branch: &str) -> bool {
    let quoted = subject.split('\'').nth(1);
    let quoted = quoted.is_some_and(|q| q == branch || q.strip_prefix("origin/") == Some(branch));
    let asked = subject.strip_prefix("Merge pull request #");
    let from = asked.and_then(|s| s.split_once(" from ")?.1.split_once('/'));
    subject.starts_with("Merge ") && (quoted || from.is_some_and(|(_, b)| b == branch))
}

impl Others {
    /// `None` if no main branch was fetched, or if the history here is not whole.
    pub fn new(root: &Path) -> Option<Self> {
        // Read here, because the hook asks this often, and each start of Git takes time.
        let repo = snapshot::open(root).ok()?;
        if !matches!(repo.is_shallow(), Ok(false)) {
            return None;
        }
        // Where a reference to another one leads.
        let next = |name: &String| {
            let found = repo.try_find_reference(name.as_str()).ok()??;
            Some(found.target().try_name()?.as_bstr().to_string())
        };
        // Someone may keep an old name of the main branch that leads to the new one. Git follows
        // five steps, so that a circle has an end.
        let head = std::iter::successors(next(&format!("{CLONED}HEAD")), next);
        let head = head.take(5).last();
        let head = head.and_then(|h| Some(h.strip_prefix(CLONED)?.to_owned()));
        let names = head
            .into_iter()
            .chain(["main", "master"].map(str::to_owned));
        let names: Vec<_> = names.collect();
        let (prefix, main) = [COPIES, CLONED].iter().find_map(|prefix| {
            // One that leads nowhere does not count.
            let there = |name: &&String| {
                let name = format!("{prefix}{name}");
                repo.rev_parse_single(&*name).is_ok()
            };
            Some((*prefix, names.iter().find(there)?.clone()))
        })?;
        let root = root.to_string_lossy().into_owned();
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

    /// Whether the main branch has all that a branch did to a file, as after a squash.
    fn arrived(&self, branch: &str, path: &str) -> bool {
        let main = self.reference(&self.main);
        let Ok((tree, conflicts)) = merge(&self.root, &main, &self.reference(branch)) else {
            return false;
        };
        !conflicts.iter().any(|c| c == path)
            && self
                .git(&["diff", "--quiet", &main, &tree, "--", path])
                .is_ok()
    }

    /// Whether the work of a branch is over, as far as its commits tell. `None` if it goes on or if
    /// nobody can tell. Only a merge commit names the branch. Without one, a branch whose commits
    /// are all on the main branch can as well be a new one. A merge before `since`, in seconds, does
    /// not count, because a branch can be used again for the next task.
    pub(crate) fn state(&self, branch: &str, since: Option<u64>) -> Option<Left> {
        if self.own_branch() == branch {
            return None;
        }
        let names = ["refs/heads/", COPIES, CLONED].map(|p| format!("{p}{branch}^{{commit}}"));
        let tip = |name: &String| self.git(&["rev-parse", "--verify", "--quiet", name]).ok();
        let tips: Vec<_> = names.iter().filter_map(tip).collect();
        if tips.is_empty() {
            let all = self.git(&["for-each-ref", "--format=%(refname)", "refs/remotes"]);
            let elsewhere = format!("/{branch}");
            if all.is_ok_and(|a| a.lines().any(|l| l.ends_with(&elsewhere))) {
                return None;
            }
            // A clone of only some branches does not know the others.
            let asked = self.git(&["config", "--get-all", "remote.origin.fetch"]);
            let all = asked.is_ok_and(|a| a.lines().any(|l| l.contains("refs/heads/*:")));
            return (all || self.prefix == COPIES).then_some(Left::Gone);
        }
        let main = self.main_reference();
        let merged = |tip: &String| {
            let tip = tip.trim();
            let without = format!("^{tip}");
            let format = "--format=%ct%x09%P%x09%s";
            let all = self.git(&["log", "--first-parent", "--merges", format, &main, &without]);
            let took = |line: &str| {
                let mut parts = line.splitn(3, '\t');
                let time = parts.next().and_then(|t| t.parse::<u64>().ok());
                let (parents, subject) = (parts.next(), parts.next());
                since.is_none_or(|s| time.is_some_and(|t| t >= s))
                    && parents.is_some_and(|p| p.split(' ').skip(1).any(|p| p == tip))
                    && subject.is_some_and(|s| took_in(s, branch))
            };
            self.has(tip) && all.is_ok_and(|a| a.lines().any(took))
        };
        tips.iter().all(merged).then_some(Left::Merged)
    }

    /// When the branches that this knows were fetched. `None` if nobody knows.
    pub(crate) fn fetched(&self) -> Option<u64> {
        let file = fetched_file(Path::new(&self.root)).filter(|_| self.prefix == COPIES);
        branch::seconds(&file?)
    }

    /// When the branches are the newest, although nobody knows when they were fetched.
    pub(crate) fn unless(&self) -> &'static str {
        match self.prefix == COPIES {
            true => "until the next session here fetches the branches",
            false => "unless you just ran git fetch origin",
        }
    }

    /// How long ago somebody last committed on a branch. `None` if it is not here.
    pub(crate) fn last(&self, branch: &str) -> Option<String> {
        let names = [COPIES, CLONED, "refs/heads/"].map(|p| format!("{p}{branch}"));
        let ago = |name: &String| {
            self.git(&["log", "-1", "--format=%ct %cr", name, "--"])
                .ok()
        };
        let all = names.iter().filter_map(ago);
        let newest = all.max_by_key(|l| l.split(' ').next().and_then(|t| t.parse::<u64>().ok()));
        Some(newest?.trim().split_once(' ')?.1.to_owned())
    }

    /// The branches whose newest commit is old, whatever file it changed, with `COMMIT:NAME`.
    fn asleep(&self) -> BTreeMap<String, String> {
        let format = "--format=%(committerdate:unix) %(objectname) %(refname)";
        let raw = self.git(&["for-each-ref", format, self.prefix]);
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let now = now.map(|n| n.as_secs()).unwrap_or_default();
        let old = |line: &str| {
            let mut parts = line.splitn(3, ' ');
            let age = now.saturating_sub(parts.next()?.parse().ok()?);
            let commit = parts.next()?.get(..12)?;
            let name = parts.next()?.strip_prefix(self.prefix)?;
            (age > QUIET.as_secs()).then(|| (name.to_owned(), format!("{commit}:{name}")))
        };
        raw.unwrap_or_default().lines().filter_map(old).collect()
    }

    /// What an agent should know before it changes these files. Empty if Git cannot tell. Branches
    /// that it was already `told` about as quiet are left out until they get a new commit.
    pub fn about(&self, paths: &[&str], mut told: BTreeSet<String>) -> Vec<Told> {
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
        let newer = match self.within(&main, "HEAD") {
            true => BTreeMap::new(),
            false => self.changes(&[&main, "^HEAD"], paths).unwrap_or_default(),
        };
        let asleep = match branches.is_empty() {
            true => BTreeMap::new(),
            false => self.asleep(),
        };
        let mut out = Vec::new();
        for path in paths {
            let mut text = String::new();
            let mut names = Vec::new();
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
            let known = |c: &&Change| {
                asleep
                    .get(&c.branch)
                    .is_some_and(|mark| told.contains(mark))
            };
            let open = open.filter(|c| !known(c));
            // Work that goes on comes first.
            let (old, new): (Vec<_>, Vec<_>) = open.partition(|c| asleep.contains_key(&c.branch));
            let open = new.into_iter().chain(old);
            let open = open.filter(|c| !self.arrived(&c.branch, path));
            let open: Vec<_> = open.take(BRANCHES).collect();
            for c in open {
                let quiet = asleep.get(&c.branch);
                let _ = write!(
                    text,
                    "{path} also changed on the branch {}, {}: \"{}\".",
                    c.branch, c.ago, c.subject
                );
                let theirs = format!("{main}...{}", self.reference(&c.branch));
                // One that rests is named only here, so its command has to show all of its files.
                let (said, words, command) = match quiet {
                    Some(mark) => {
                        told.insert(mark.clone());
                        let said =
                            " It is quiet, maybe dropped, and not named again for other files.";
                        (said, "All its files", format!("--stat {theirs}"))
                    }
                    None => ("", "See it", format!("{theirs} -- {path}")),
                };
                text.push_str(said);
                if plain(&command) {
                    let _ = write!(text, " {words}: git diff {command}");
                }
                names.push(match quiet {
                    Some(mark) => format!("{ASLEEP}{mark}"),
                    None => c.branch.clone(),
                });
                text.push('\n');
            }
            if !text.is_empty() {
                out.push(Told {
                    path: (*path).to_owned(),
                    text,
                    result,
                    branches: names.join(" "),
                });
            }
        }
        out
    }

    pub fn main_name(&self) -> &str {
        &self.main
    }

    pub fn main_reference(&self) -> String {
        self.reference(&self.main)
    }

    /// The name of the main branch on the server.
    pub(crate) fn main(&self) -> &str {
        &self.main
    }

    /// Whether any copy of the main branch has a commit. Only the hook renews the first one, only
    /// a person or client the second, and `undercar sync` the third.
    pub(crate) fn landed(&self, commit: &str) -> bool {
        let cloned = format!("{CLONED}{}", self.main);
        let all = [&*self.main_reference(), &cloned, NEWEST];
        all.iter().any(|of| self.within(commit, of))
    }

    pub fn own_branch(&self) -> String {
        let name = self.git(&["branch", "--show-current"]).unwrap_or_default();
        name.trim().to_owned()
    }

    /// Whether a commit is part of another one.
    pub fn within(&self, commit: &str, of: &str) -> bool {
        let known = || -> Result<bool> {
            let repo = snapshot::open(Path::new(&self.root))?;
            let id = |name: &str| repo.rev_parse_single(&*format!("{name}^{{commit}}"));
            let (commit, of) = (id(commit)?.detach(), id(of)?.detach());
            Ok(repo
                .merge_base(commit, of)?
                .is_some_and(|base| base.detach() == commit))
        };
        known().unwrap_or(false)
    }

    /// Whether the main branch has this commit.
    pub fn has(&self, commit: &str) -> bool {
        self.within(commit, &self.main_reference())
    }

    /// Which of these files the main branch changed since a commit, with the subject of the newest
    /// change, without what the checkout has too.
    pub fn newer(&self, since: &str, paths: &[&str]) -> Vec<(String, String)> {
        if since.is_empty() || paths.is_empty() {
            return Vec::new();
        }
        let main = self.main_reference();
        let since = format!("^{since}");
        let found = self.changes(&[&main, &since, "^HEAD"], paths);
        let found = found.unwrap_or_default().into_iter();
        let found = found.filter(|(path, _)| {
            let same = ["diff", "--quiet", "HEAD", &main, "--", path];
            self.git(&same).is_err()
        });
        found
            .filter_map(|(path, all)| Some((path, all.into_iter().next()?.subject)))
            .collect()
    }

    /// How many commits the main branch got in these files after a time, and the newest subject.
    pub fn commits_since(&self, time: i64, paths: &[&str]) -> Option<(usize, String)> {
        if paths.is_empty() {
            return None;
        }
        let main = self.main_reference();
        // Git counts the second itself too, in which the handoff was saved with the work.
        let since = format!("--since={}", time + 1);
        let args = ["log", "--no-merges", "--format=%s", &since, &main, "--"];
        let out = self.git(&[&args[..], paths].concat()).ok()?;
        let newest = short(out.lines().next()?, SUBJECT);
        Some((out.lines().count(), newest))
    }

    /// The files in which the commits here conflict with the main branch.
    pub fn conflicts(&self) -> Result<Vec<String>> {
        let (_, files) = merge(&self.root, "HEAD", &self.reference(&self.main))?;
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
