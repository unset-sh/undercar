//! Keeps notes on branches of their own, so that the history of the code holds only code.
//! `PREFIX/notes` takes notes that need no approval, `PREFIX/rules` only what a person approved.
//! The notes folder shows both. Git ignores it on the branches of the code.
use crate::{
    Result,
    checkout::rename,
    codes::{Code, Config},
    connect::{self, clean_git},
    environment,
    header::Header,
    hook::comes_with_files,
    links::{Source, encode},
    related::runs_tests,
    report,
    report::learned,
    snapshot::{Snapshot, open_here},
    sync,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fmt::Write as _,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

mod claim;
mod later;
mod reasons;
pub use claim::{Claim, Seen, taken};
pub use later::{Later, code_of, take};
use reasons::label;
pub use reasons::{Edit, answer, assign, table};

/// Copies of the branches that only move forward. A fetch by a person or a client writes
/// `origin/*` and would take over a history that someone rewrote.
pub const FREE: &str = "refs/undercar/notes";
pub const RULES: &str = "refs/undercar/rules";
/// Files that are suggested for the header of a note.
const SUGGESTED: usize = 5;
/// Edits that were not saved, kept before a command that could delete the folder.
const UNSAVED: &str = "refs/undercar/unsaved/";
/// The change of a rule that this working tree proposed. Git keeps these per working tree.
const MINE: &str = "refs/worktree/undercar/";
/// The approved rules that this working tree had last.
const PLACED: &str = "refs/worktree/undercar-placed";
/// Changed rules that wait for a person's yes, from every folder and clone.
const WAITING: &str = "refs/undercar/change/";
/// How the warning about a rewritten history begins.
const OVERWRITTEN: &str = "WARNING: someone overwrote the history of";
/// The files of marks. Only their own agent takes one out.
const MARKS: &str = "marks/";
/// The message of a commit that `undercar approve` makes.
pub(crate) const APPROVED: &str = "Approve a changed rule";
/// Rules without a yes that a sync names. An agent gets this text at its first task.
const NAMED: usize = 3;
/// How often a save starts again because someone else was faster.
const TRIES: usize = 8;

struct Git<'a> {
    folder: &'a Path,
    index: Option<PathBuf>,
}

/// What Git said when it failed, in full.
struct Failed(String);

impl Failed {
    /// The line that says the most. Git ends with general advice.
    fn reason(&self) -> String {
        let mut lines = self.0.lines().map(str::trim).filter(|l| !l.is_empty());
        let telling = ["[remote rejected]", "[rejected]", "fatal:", "error:"];
        let found = telling
            .iter()
            .find_map(|t| self.0.lines().find(|l| l.contains(t)));
        let line = found.or_else(|| lines.next()).unwrap_or("git failed");
        line.trim().to_owned()
    }

    /// Whether a push came after that of someone else.
    fn late(&self) -> bool {
        let late = [
            "fetch first",
            "non-fast-forward",
            "cannot lock ref",
            "failed to update ref",
            "incorrect old value",
        ];
        late.iter().any(|w| self.0.contains(w))
    }
}

impl From<Failed> for Box<dyn std::error::Error> {
    fn from(e: Failed) -> Self {
        e.reason().into()
    }
}

impl Git<'_> {
    fn bytes(
        &self,
        args: &[&str],
        limit: Option<Duration>,
    ) -> std::result::Result<Vec<u8>, Failed> {
        let fail = |e: std::io::Error| Failed(e.to_string());
        let mut git = clean_git(self.folder);
        if let Some(index) = &self.index {
            git.env("GIT_INDEX_FILE", index);
        }
        git.args(args).env("GIT_NO_LAZY_FETCH", "1");
        git.stdout(Stdio::piped()).stderr(Stdio::piped());
        let Some(limit) = limit else {
            let out = git.output().map_err(fail)?;
            return match out.status.success() {
                true => Ok(out.stdout),
                false => Err(Failed(String::from_utf8_lossy(&out.stderr).into_owned())),
            };
        };
        // A file, because nobody empties a pipe while this waits.
        let said = tempfile::NamedTempFile::new().map_err(fail)?;
        git.stdout(Stdio::null());
        git.stderr(said.reopen().map_err(fail)?);
        let mut child = git.spawn().map_err(fail)?;
        let end = Instant::now() + limit;
        let status = loop {
            if let Some(status) = child.try_wait().map_err(fail)? {
                break status;
            }
            if Instant::now() > end {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failed("the server did not answer in time".into()));
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        match status.success() {
            true => Ok(Vec::new()),
            false => Err(Failed(fs::read_to_string(said.path()).unwrap_or_default())),
        }
    }

    fn run(&self, args: &[&str]) -> std::result::Result<String, Failed> {
        let out = String::from_utf8_lossy(&self.bytes(args, None)?).into_owned();
        Ok(out.trim_end_matches('\n').to_owned())
    }

    /// The repository of the folder. If its own `.git` leads nowhere, the search goes on above, and
    /// the code would answer for the notes. Git stops there, and then the folder is made again.
    fn open(&self) -> Result<gix::Repository> {
        let repo = open_here(self.folder)?;
        let top = repo.workdir().map(fs::canonicalize).transpose()?;
        if self.folder.join(".git").exists() && top != Some(fs::canonicalize(self.folder)?) {
            return Err("its .git leads to no repository".into());
        }
        Ok(repo)
    }

    fn id(&self, name: &str) -> Option<String> {
        let repo = self.open().ok()?;
        let name = format!("{name}^{{commit}}");
        Some(repo.rev_parse_single(&*name).ok()?.to_string())
    }

    fn has(&self, old: &str, new: &str) -> bool {
        let known = || -> Result<bool> {
            let repo = self.open()?;
            let commit = |name: &str| repo.rev_parse_single(&*format!("{name}^{{commit}}"));
            Ok(repo.is_ancestor(commit(old)?, commit(new)?)?)
        };
        // Git also reads a repository whose commit-graph file is damaged. A wrong no would share
        // the notes again.
        known().unwrap_or_else(|_| {
            let ask = ["merge-base", "--is-ancestor", old, new];
            self.run(&ask).is_ok()
        })
    }

    /// Paths and blobs of a commit. One save asks for this many times, and a process for each
    /// took most of its time.
    fn tree(&self, commit: &str) -> Result<BTreeMap<String, String>> {
        let repo = self.open()?;
        let tree = repo.rev_parse_single(commit)?.object()?.peel_to_tree()?;
        let files = tree.traverse().breadthfirst.files()?.into_iter();
        let entries = files.filter(|e| !e.mode.is_tree());
        Ok(entries
            .map(|e| (e.filepath.to_string(), e.oid.to_string()))
            .collect())
    }

    /// Builds a tree in an index of its own, so the one of the folder stays as it is.
    fn build(&self, base: Option<&str>, edit: impl FnOnce(&Git) -> Result<()>) -> Result<String> {
        let temporary = tempfile::tempdir()?;
        let index = Some(temporary.path().join("index"));
        let git = Git {
            folder: self.folder,
            index,
        };
        match base {
            Some(base) => git.run(&["read-tree", base])?,
            None => git.run(&["read-tree", "--empty"])?,
        };
        edit(&git)?;
        Ok(git.run(&["write-tree"])?)
    }

    /// Puts a blob into the index.
    fn put(&self, path: &str, id: &str) -> Result<()> {
        let entry = format!("100644,{id},{path}");
        self.run(&["update-index", "--add", "--cacheinfo", &entry])?;
        Ok(())
    }

    fn commit(&self, tree: &str, parents: &[&str], message: &str) -> Result<String> {
        let mut args = vec![
            "-c",
            "commit.gpgsign=false",
            "commit-tree",
            tree,
            "-m",
            message,
        ];
        for parent in parents {
            args.extend(["-p", parent]);
        }
        Ok(self.run(&args)?)
    }
}

/// The notes of one working tree.
pub struct Notes<'a> {
    root: &'a Path,
    config: &'a Config,
    prefix: &'a str,
    folder: PathBuf,
    /// Whether notes may leave this machine.
    pub send: bool,
}

/// What a command did, and whether all of it worked.
pub struct Report {
    pub text: String,
    pub good: bool,
    /// Guidance that got new corrections, and how many it holds now.
    pub lessons: Vec<(String, usize)>,
    /// The notes that were saved, and what stands for the words that they had then.
    pub saved: Vec<(String, String)>,
}

/// Ends a sentence about something that `send` holds back.
const KEPT: &str = "on this machine only, because sending notes is off here. git config undercar.sync.notes and [sync] in .undercar.toml decide that";

const GUARD: &str = include_str!("templates/pre-push.txt");

/// Where the hook before a push is or can be. `None` if a person or a tool has one there, or
/// keeps the hooks elsewhere.
fn guard_file(root: &Path) -> Option<PathBuf> {
    let git = Git {
        folder: root,
        index: None,
    };
    // The last one is how Undercar turns hooks off for its own calls.
    let paths = git.run(&["config", "--get-all", "core.hooksPath"]).ok()?;
    if paths.lines().count() > 1 {
        return None;
    }
    let file = common(root).ok()?.join("hooks/pre-push");
    (fs::symlink_metadata(&file).is_err() || is_guard(&file)).then_some(file)
}

fn is_guard(file: &Path) -> bool {
    fs::read_to_string(file).is_ok_and(|text| text.contains("# Written by Undercar. It stops"))
}

/// Takes the hook before a push away.
pub fn unguard(root: &Path) -> Result<()> {
    let hooks = common(root)?.join("hooks");
    // prek and pre-commit keep an earlier hook under the second name and go on running it.
    for file in [hooks.join("pre-push"), hooks.join("pre-push.legacy")] {
        if is_guard(&file) {
            fs::remove_file(file)?;
        }
    }
    Ok(())
}

/// Whether a file is started by itself, as the script of a skill can be.
fn script(text: &[u8]) -> bool {
    text.starts_with(b"#!")
}

/// Holds why the last fetch of the notes failed.
fn trouble_file(root: &Path) -> Option<PathBuf> {
    beside(root, "undercar-fetch-failed")
}

/// Why the last fetch of the notes failed, in one line. `None` if it worked.
pub(crate) fn trouble(root: &Path) -> Option<String> {
    let why = fs::read_to_string(trouble_file(root)?).ok()?;
    Some(why.lines().next().unwrap_or_default().to_owned())
}

/// Whether it is no failure but a warning that someone overwrote a history. No other try helps
/// then, and the branches that it does not name were fetched.
pub(crate) fn overwritten(why: &str) -> bool {
    why.starts_with(OVERWRITTEN)
}

/// Holds when the newest notes were fetched, in seconds. The server had them at that time.
fn fetched_file(root: &Path) -> Option<PathBuf> {
    beside(root, "undercar-notes-fetched")
}

/// When the notes were fetched last. `None` if nobody knows, as after a plain `git fetch`.
pub(crate) fn fetched(root: &Path) -> Option<u64> {
    seconds(&fetched_file(root)?)
}

/// The time in a file. One that is still to come, as after a changed clock, says nothing.
pub(crate) fn seconds(file: &Path) -> Option<u64> {
    let time = fs::read_to_string(file).ok()?.trim().parse().ok()?;
    (time <= connect::now()).then_some(time)
}

/// Whether the folder shows older notes than this clone has, because an edit is in the way or
/// another folder fetched them.
pub(crate) fn behind(root: &Path, config: &Config) -> bool {
    let folder = root.join(&config.notes);
    let git = Git {
        folder: &folder,
        index: None,
    };
    mounted(root, config) && git.id(FREE).is_some_and(|new| !git.has(&new, "HEAD"))
}

/// Git's folder, which all worktrees of a clone share.
fn common(root: &Path) -> Result<PathBuf> {
    Ok(crate::snapshot::open(root)?.common_dir().to_owned())
}

/// A file of Undercar in Git's folder.
pub(crate) fn beside(root: &Path, name: &str) -> Option<PathBuf> {
    Some(common(root).ok()?.join(name))
}

/// Whether the folder is a working tree of its own.
pub(crate) fn mounted(root: &Path, config: &Config) -> bool {
    root.join(&config.notes).join(".git").is_file()
}

/// What a text holds that must not be shared. A note reaches the server without a review.
pub(crate) fn private(text: &str) -> Option<&'static str> {
    secret(text).or_else(|| environment::leaks(text))
}

/// Texts that are almost certainly a secret.
pub(crate) fn secret(text: &str) -> Option<&'static str> {
    const STARTS: [(&str, usize, &str); 9] = [
        ("AKIA", 16, "an AWS key"),
        ("ghp_", 30, "a GitHub token"),
        ("gho_", 30, "a GitHub token"),
        ("ghs_", 30, "a GitHub token"),
        ("github_pat_", 30, "a GitHub token"),
        ("glpat-", 18, "a GitLab token"),
        ("sk-", 32, "an API key"),
        ("AIza", 30, "a Google key"),
        ("xoxb-", 20, "a Slack token"),
    ];
    if text.contains("-----BEGIN") && text.contains("PRIVATE KEY-----") {
        return Some("a private key");
    }
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    STARTS.iter().find_map(|(start, length, what)| {
        let mut places = text.match_indices(start);
        let found = places.any(|(at, _)| {
            let rest = &text[at + start.len()..];
            let inside = text[..at].ends_with(|c: char| c.is_alphanumeric());
            !inside && rest.chars().take_while(|c| part(*c)).count() >= *length
        });
        found.then_some(*what)
    })
}

/// Whether two versions in a text still have to be joined.
fn marked(text: &str) -> bool {
    let mark = |l: &str| l.starts_with("<<<<<<< ") || l.starts_with(">>>>>>> ");
    text.lines().any(mark)
}

fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The first names of a list.
fn few(names: &[String]) -> String {
    const MANY: usize = 6;
    match names.len() > MANY {
        true => format!(
            "{} and {} more",
            names[..MANY - 1].join(", "),
            names.len() + 1 - MANY
        ),
        false => names.join(", "),
    }
}

impl<'a> Notes<'a> {
    pub fn new(root: &'a Path, config: &'a Config) -> Result<Self> {
        let prefix = config.branch.as_deref().ok_or(
            "the notes here are part of the code. undercar branch gives them a branch of their own",
        )?;
        let folder = root.join(&config.notes);
        Ok(Self {
            root,
            config,
            prefix,
            folder,
            // A setting that nobody understands must not send, and the rest still works.
            send: sync::mode(root, Some(config), "notes").is_ok_and(|m| m == sync::Mode::Both),
        })
    }

    fn code(&self) -> Git<'_> {
        Git {
            folder: self.root,
            index: None,
        }
    }

    fn git(&self) -> Git<'_> {
        Git {
            folder: &self.folder,
            index: None,
        }
    }

    /// Whether the folder has a file, or had it when it was last saved.
    pub fn has(&self, path: &str) -> bool {
        let saved = || self.git().tree("HEAD").is_ok_and(|t| t.contains_key(path));
        self.folder.join(path).exists() || saved()
    }

    /// Whether a file was taken out here, and the shared notes still have it as far as this
    /// machine knows.
    pub fn leaves(&self, path: &str) -> bool {
        let git = self.git();
        let there = |commit: &str| git.tree(commit).is_ok_and(|t| t.contains_key(path));
        let base = git.run(&["merge-base", "HEAD", FREE]);
        // One that was never here only came with a fetch.
        !self.has(path) && there(FREE) && base.is_ok_and(|b| there(&b))
    }

    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.folder.join(path)).ok()
    }

    fn write(&self, path: &str, text: &[u8]) -> Result<()> {
        let file = self.folder.join(path);
        fs::create_dir_all(file.parent().ok_or("expected a folder")?)?;
        fs::write(&file, text)?;
        #[cfg(unix)]
        if script(text) {
            use std::os::unix::fs::PermissionsExt;
            let now = fs::metadata(&file)?.permissions().mode();
            fs::set_permissions(&file, fs::Permissions::from_mode(now | (now & 0o444) >> 2))?;
        }
        Ok(())
    }

    /// Fetches both branches. A history that was rewritten on the server is not taken over.
    fn fetch(&self, limit: Duration) -> Result<Option<String>> {
        let done = self.fetch_now(limit);
        self.remember(match &done {
            Ok(warning) => warning.clone(),
            Err(e) => Some(e.to_string()),
        });
        done
    }

    fn fetch_now(&self, limit: Duration) -> Result<Option<String>> {
        let git = self.code();
        // What others share while Git still fetches may be missing.
        let begin = connect::now();
        if git.run(&["config", "remote.origin.url"]).is_err() {
            return Ok(None);
        }
        // Someone may have fetched before Undercar did, or cloned everything.
        for (own, name) in [(FREE, "notes"), (RULES, "rules")] {
            let theirs = format!("refs/remotes/origin/{}/{name}", self.prefix);
            if git.id(own).is_none()
                && let Some(id) = git.id(&theirs)
            {
                git.run(&["update-ref", own, &id])?;
            }
        }
        let every = format!("refs/heads/{}/*:refs/undercar/*", self.prefix);
        let logs = format!("^refs/heads/{}/logs*", self.prefix);
        let args = [
            "fetch",
            "--no-tags",
            "--no-write-fetch-head",
            "--no-auto-gc",
        ];
        let more = [
            "--no-recurse-submodules",
            "--refmap=",
            "origin",
            &every,
            &logs,
        ];
        // Without it the task list says that nobody knows, which is no reason to stop.
        let note = || fetched_file(self.root).map(|f| fs::write(f, begin.to_string()));
        match git.bytes(&[&args[..], &more].concat(), Some(limit)) {
            Ok(_) => {
                let _ = note();
                Ok(None)
            }
            Err(Failed(text)) if text.contains("[rejected]") => {
                let of = |name: &str| {
                    let mut lines = text.lines().filter(|l| l.contains("[rejected]"));
                    lines.any(|l| l.split_whitespace().any(|w| w.ends_with(name)))
                };
                let names = ["notes", "rules"]
                    .into_iter()
                    .filter(|n| of(&format!("/{n}")));
                let names: Vec<_> = names.map(|n| format!("{}/{n}", self.prefix)).collect();
                // Git takes the others even if it refuses a rewritten one.
                if !of("/notes") {
                    let _ = note();
                }
                Ok((!names.is_empty()).then(|| format!(
                    "{OVERWRITTEN} {} on the server. The notes here keep the old history. Ask a person which one is right",
                    names.join(" and ")
                )))
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Whether a rule in the folder is only an approved version that is old by now, and nobody's
    /// edit. An even earlier text is an edit, as `undercar restore` makes.
    fn was_approved(&self, past: &HashSet<String>, path: &str, id: &str) -> bool {
        if !past.contains(id) {
            return false;
        }
        let git = self.code();
        let mut args = vec![
            "log",
            "--format=",
            "--raw",
            "--no-abbrev",
            "--no-renames",
            "-m",
        ];
        let since;
        match git.id(PLACED) {
            Some(placed) => {
                let there = git.tree(&placed).unwrap_or_default();
                if git.id(RULES).as_ref() != Some(&placed)
                    && there.get(path).is_some_and(|old| old == id)
                {
                    return true;
                }
                since = format!("{placed}..{RULES}");
                // A merge also differs from its other parent by what was approved long before.
                args.extend(["--first-parent", &since]);
            }
            None => args.push(RULES),
        }
        args.extend(["--", path]);
        let log = git.run(&args);
        log.is_ok_and(|l| l.split_whitespace().any(|w| w == id))
    }

    /// Every text that the approved rules ever had, under any name. One call of Git for all of
    /// them, because a call for each rule took a minute with a hundred rules. One command asks
    /// several times, so the last answer is kept with the commit that it is about. A shallow clone
    /// can get more history behind the same commit, so there nothing is kept.
    fn past(&self) -> HashSet<String> {
        static LAST: Mutex<Option<(String, HashSet<String>)>> = Mutex::new(None);
        let Some(rules) = self.code().id(RULES) else {
            return HashSet::new();
        };
        let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, all)) = last.as_ref().filter(|(id, _)| *id == rules) {
            return all.clone();
        }
        let args = ["log", "--format=", "--raw", "--no-abbrev", "--no-renames"];
        let args = [&args[..], &["--root", "-m", &rules]].concat();
        // Without an answer each rule is asked about on its own, and that says no.
        let Ok(log) = self.code().run(&args) else {
            return HashSet::new();
        };
        let all: HashSet<_> = log.split_whitespace().map(str::to_owned).collect();
        if matches!(self.code().open().map(|r| r.is_shallow()), Ok(Ok(false))) {
            *last = Some((rules, all.clone()));
        }
        all
    }

    fn rules(&self) -> Result<BTreeMap<String, String>> {
        match self.code().id(RULES) {
            Some(id) => self.code().tree(&id),
            None => Ok(BTreeMap::new()),
        }
    }

    /// Files that differ from the commit of the folder, without rules and generated files.
    /// The flag says whether the file is gone.
    fn changed(&self) -> Result<BTreeMap<String, bool>> {
        let args = [
            "status",
            "--porcelain",
            "-z",
            "--no-renames",
            "--untracked-files=all",
        ];
        let out = self.git().run(&args)?;
        let all = out
            .split_terminator('\0')
            .filter_map(|l| Some((l.get(3..)?, l.get(..2)?)));
        let free = all.filter(|(p, _)| *p != "CODES.md" && !self.config.needs_yes(p));
        Ok(free
            .map(|(p, state)| (p.to_owned(), state.contains('D')))
            .collect())
    }

    /// Rules in the folder whose text no person approved.
    fn proposed(&self) -> Result<Vec<String>> {
        let here = self.rules_on_disk(&self.files()?)?;
        let accepted = self.rules()?;
        let past = self.past_of(&here, &accepted);
        Ok(self.proposed_of(&here, &accepted, &self.git().tree("HEAD")?, &past))
    }

    /// The same, for a caller that has already read the folder, the approved rules, the commit of
    /// the folder and the history.
    fn proposed_of(
        &self,
        here: &BTreeMap<String, String>,
        accepted: &BTreeMap<String, String>,
        saved: &BTreeMap<String, String>,
        past: &HashSet<String>,
    ) -> Vec<String> {
        let mut out = Vec::new();
        for (path, id) in here {
            // Whoever put a rule on the branch of the free notes did not ask anyone.
            let strange = saved.get(path) == Some(id) && accepted.contains_key(path);
            if accepted.get(path) != Some(id) && !strange && !self.was_approved(past, path, id) {
                out.push(path.clone());
            }
        }
        out
    }

    /// What `past` says, or nothing if every rule in the folder is the approved one. Then nobody
    /// needs the history, and reading it is slow.
    fn past_of(
        &self,
        here: &BTreeMap<String, String>,
        accepted: &BTreeMap<String, String>,
    ) -> HashSet<String> {
        match here.iter().all(|(path, id)| accepted.get(path) == Some(id)) {
            true => HashSet::new(),
            false => self.past(),
        }
    }

    /// The rules among the files of the folder, with the blob that each text would be.
    fn rules_on_disk(&self, files: &BTreeSet<String>) -> Result<BTreeMap<String, String>> {
        let kind = crate::snapshot::open(self.root)?.object_hash();
        let mut out = BTreeMap::new();
        for path in files.iter().filter(|p| self.config.needs_yes(p)) {
            let file = self.folder.join(path);
            if file.is_file() {
                let text = fs::read(file).map_err(|e| format!("cannot read {path}: {e}"))?;
                let id = gix::objs::compute_hash(kind, gix::object::Kind::Blob, &text)?;
                out.insert(path.clone(), id.to_string());
            }
        }
        Ok(out)
    }

    /// A fresh copy gets every rule this way, and a process for each took most of the first call.
    fn blob(&self, id: &str) -> Option<Vec<u8>> {
        let git = self.code();
        let read = || -> Result<Vec<u8>> {
            let repo = git.open()?;
            let id = gix::ObjectId::from_hex(id.as_bytes())?;
            Ok(repo.find_blob(id)?.take_data())
        };
        // Git may still read what this cannot.
        let text = read().ok();
        text.or_else(|| git.bytes(&["cat-file", "blob", id], None).ok())
    }

    /// Puts a text into Git, and returns its name there.
    fn store(&self, text: &[u8]) -> Result<String> {
        let file = tempfile::NamedTempFile::new()?;
        fs::write(file.path(), text)?;
        let file = file.path().to_str().ok_or("expected a UTF-8 path")?;
        let args = ["hash-object", "-w", "--no-filters", "--", file];
        Ok(self.git().run(&args)?)
    }

    fn files(&self) -> Result<BTreeSet<String>> {
        let out = self
            .git()
            .run(&["ls-files", "-z", "-co", "--exclude-standard"])?;
        Ok(out.split_terminator('\0').map(str::to_owned).collect())
    }

    /// Keeps why the last fetch failed, so that `status` can say it without the network.
    fn remember(&self, trouble: Option<String>) {
        let Some(file) = trouble_file(self.root) else {
            return;
        };
        // This only informs, so a folder that nobody can write to is no reason to stop.
        let _ = match trouble {
            Some(text) => fs::write(file, text),
            None => fs::remove_file(file),
        };
    }

    /// Waits until no other call saves or fetches the notes of this clone. Each one builds on the
    /// newest commit, so of two at the same time one would undo the other.
    fn alone(&self, limit: Duration) -> Result<Option<fs::File>> {
        let begin = Instant::now();
        let file = beside(self.root, "undercar-notes.lock").map(fs::File::create);
        // Where nobody can write or lock, it works as well as it can.
        let Some(Ok(file)) = file else {
            return Ok(None);
        };
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Some(file)),
                Err(fs::TryLockError::Error(_)) => return Ok(None),
                Err(fs::TryLockError::WouldBlock) if begin.elapsed() < limit => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(fs::TryLockError::WouldBlock) => {
                    return Err("another call of Undercar is still busy with the notes of this clone. Try again".into());
                }
            }
        }
    }

    /// Fetches the notes and shows the newest ones in the folder. Edits that are not saved stay.
    pub fn sync(&self, limit: Duration) -> Result<Report> {
        let begin = Instant::now();
        let _alone = self.alone(limit)?;
        let mut out = String::new();
        let mut good = true;
        match self.fetch(
            limit
                .saturating_sub(begin.elapsed())
                .max(Duration::from_secs(1)),
        ) {
            Ok(None) => {}
            Ok(Some(warning)) => {
                good = false;
                let _ = writeln!(out, "{warning}");
            }
            Err(e) => {
                good = false;
                let _ = writeln!(out, "cannot fetch the notes: {e}");
            }
        }
        let left = limit.saturating_sub(begin.elapsed());
        let left = left.max(Duration::from_secs(1));
        if good {
            self.fetch_main(left);
        }
        // This moves only the shared branch. The folder follows below, as after any fetch.
        let settled = !good || self.arrive_by_itself(left, &mut out);
        let git = self.code();
        let Some(target) = git.id(FREE) else {
            return Err(format!(
                "{out}The notes of this repository are not here, so its rules are unknown. They are on the branches {0}/notes and {0}/rules",
                self.prefix
            ).into());
        };
        let lost = self.mount(&target, &mut out)?;
        self.restore(&lost, &mut out)?;
        let left = limit.saturating_sub(begin.elapsed());
        let parted = self.part_rules(left.max(Duration::from_secs(1)), true, &mut out)?;
        good &= parted == Some(true);
        let head = self
            .git()
            .id("HEAD")
            .ok_or("the notes folder has no commit")?;
        if head != target && parted.is_some() {
            if !git.has(&head, &target) {
                // Both the fetch and this have to fit into the time that a client gives a hook.
                let left = limit.saturating_sub(begin.elapsed());
                let why = match good {
                    true => self.deliver(&head, &target, left.max(Duration::from_secs(1)))?,
                    false => Some("the notes could not be fetched. The next undercar sync or session tries again".into()),
                };
                match why {
                    None if !self.send => {
                        let _ = writeln!(out, "Some saved notes stay {KEPT}");
                    }
                    None => out.push_str("Shared the notes that were saved only on this machine\n"),
                    Some(why) => {
                        good = false;
                        let _ = writeln!(out, "Some notes are saved only on this machine: {why}");
                    }
                }
            } else if self.show(&target).is_err() {
                good = false;
                let _ = writeln!(
                    out,
                    "Someone else changed a note that you are editing. Run undercar save to join both"
                );
            }
        }
        self.hold()?;
        // A rule in a commit that has to wait is an edit, and would look like a stray copy.
        let proposed = match parted {
            Some(_) => self.place_rules(&mut out)?,
            None => self.proposed()?,
        };
        // Some sandboxes let nobody write there, and the notes work without it.
        let _ = self.guard();
        self.write("CODES.md", self.config.list().as_bytes())?;
        let head = self.git().id("HEAD").unwrap_or_default();
        let state = match good {
            true => "up to date",
            false => "not up to date",
        };
        let _ = writeln!(
            out,
            "notes in {}/ are {state}, at {}",
            self.config.notes,
            &head[..7]
        );
        if !proposed.is_empty() {
            let all = match proposed.len() {
                0..=NAMED => proposed.join(", "),
                n => {
                    let first: Vec<_> = proposed[..NAMED].iter().map(|p| label(p)).collect();
                    let more = n - NAMED;
                    format!(
                        "{} and {more} more. undercar save alone lists them",
                        first.join(", ")
                    )
                }
            };
            let _ = writeln!(out, "changed here and not approved: {all}");
        }
        Ok(Report {
            text: out,
            good: good && settled,
            lessons: Vec::new(),
            saved: Vec::new(),
        })
    }

    /// Notes that were saved here and are not on the server, as far as this machine knows.
    pub fn unsent(&self) -> Result<Vec<String>> {
        let git = self.git();
        if !mounted(self.root, self.config) {
            return Ok(Vec::new());
        }
        let (Some(head), Some(target)) = (git.id("HEAD"), git.id(FREE)) else {
            return Ok(Vec::new());
        };
        let range = format!("{target}...{head}");
        let out = git.run(&["diff", "--name-only", "--no-renames", "-z", &range])?;
        Ok(out.split_terminator('\0').map(str::to_owned).collect())
    }

    /// Puts a Git hook in this clone that stops a push to these branches without Undercar. Git
    /// tells it exactly what a push changes, so it has no false alarms, whoever starts the push.
    fn guard(&self) -> Result<()> {
        let Some(file) = guard_file(self.root) else {
            return Ok(());
        };
        let text = GUARD.replace("{prefix}", self.prefix);
        if fs::read_to_string(&file).is_ok_and(|old| old == text) {
            return Ok(());
        }
        fs::create_dir_all(file.parent().ok_or("expected a folder")?)?;
        fs::write(&file, text)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755))?;
        }
        Ok(())
    }

    /// Makes the folder a working tree. Returns tracked files that something deleted.
    fn mount(&self, target: &str, out: &mut String) -> Result<Vec<String>> {
        let folder = self.folder.to_str().ok_or("expected a UTF-8 path")?;
        let mut fresh = false;
        if !mounted(self.root, self.config) || self.git().id("HEAD").is_none() {
            let there = self.folder.is_dir() && fs::read_dir(&self.folder)?.next().is_some();
            if there {
                self.only_copies(target)?;
                fs::remove_dir_all(&self.folder)?;
            }
            let held = self.code().id(&self.held()?);
            let at = held.as_deref().unwrap_or(target);
            self.code().run(&["worktree", "prune"])?;
            self.code().run(&[
                "worktree", "add", "--quiet", "--force", "--detach", folder, at,
            ])?;
            let _ = writeln!(out, "created {}/", self.config.notes);
            fresh = true;
        }
        let lost = self.lost()?;
        if fresh && let Some(kept) = self.kept() {
            let _ = writeln!(
                out,
                "edits from an earlier folder here were never saved. See them with git show {kept}"
            );
        }
        Ok(lost)
    }

    /// Refuses to replace a plain folder that holds something else than copies of the notes.
    fn only_copies(&self, target: &str) -> Result<()> {
        let git = self.code();
        let mut known = git.tree(target)?;
        known.extend(self.rules()?);
        let mut folders = vec![self.folder.clone()];
        while let Some(at) = folders.pop() {
            for entry in fs::read_dir(at)? {
                let path = entry?.path();
                if fs::symlink_metadata(&path)?.is_dir() {
                    folders.push(path);
                    continue;
                }
                let inside = path
                    .strip_prefix(&self.folder)?
                    .to_string_lossy()
                    .replace('\\', "/");
                let same = known
                    .get(&inside)
                    .is_some_and(|id| self.blob(id) == fs::read(&path).ok());
                if !same && !matches!(&inside[..], "CODES.md" | ".git") {
                    return Err(format!(
                        "{}/{inside} is not in the notes branches. Move it away, then run undercar sync",
                        self.config.notes
                    ).into());
                }
            }
        }
        Ok(())
    }

    /// Whether a commit has the note of a file in the folder, under any name. The `id` in its header
    /// decides, because two agents can take one code. A data file belongs to the note with its code.
    fn known(&self, path: &str, tree: &BTreeMap<String, String>) -> Result<bool> {
        let id = |text: String| Header::parse(&text).ok().map(|(h, _)| h.id);
        let Some(code) = Code::of_file(path) else {
            return Ok(false);
        };
        let note = |p: &str| p.ends_with(".md") && Code::of_file(p).as_ref() == Some(&code);
        let theirs = tree.iter().filter(|(p, _)| note(p));
        let theirs = theirs.filter_map(|(_, blob)| String::from_utf8(self.blob(blob)?).ok());
        let theirs: BTreeSet<_> = theirs.filter_map(id).collect();
        if theirs.is_empty() {
            return Ok(false);
        }
        let mine = match note(path) {
            true => self.read(path),
            false => {
                let files = self.files()?.into_iter().filter(|p| note(p));
                files.filter_map(|p| self.read(&p)).next()
            }
        };
        Ok(mine.and_then(id).is_some_and(|id| theirs.contains(&id)))
    }

    /// The file of a commit that a file in the folder comes from: the same path, or the same note
    /// under another name.
    fn kin(&self, path: &str, tree: &BTreeMap<String, String>) -> Result<Option<(String, String)>> {
        let copy = |(p, blob): (&String, &String)| (p.clone(), blob.clone());
        if let Some(same) = tree.get_key_value(path) {
            return Ok(Some(copy(same)));
        }
        if !self.known(path, tree)? {
            return Ok(None);
        }
        let of = |p: &str| {
            (
                Code::of_file(p),
                p.rsplit_once('.').map(|(_, e)| e.to_owned()),
            )
        };
        let same = || tree.iter().filter(|(p, _)| of(p) == of(path));
        // A note can have several data files. The one that is missing got the new name.
        let gone = same().find(|(p, _)| !self.folder.join(p).exists());
        Ok(gone.or_else(|| same().next()).map(copy))
    }

    /// The names in a commit that new files of the folder had before, and that are free now. A file
    /// on the branch of the free notes is not new: it must not take the place of an approved rule.
    fn left(&self, now: &[String], tree: &BTreeMap<String, String>) -> Result<BTreeSet<String>> {
        let mut out = BTreeSet::new();
        if now.is_empty() {
            return Ok(out);
        }
        let saved = self.git().tree("HEAD")?;
        for path in now.iter().filter(|p| !saved.contains_key(*p)) {
            if let Some((old, _)) = self.kin(path, tree)?
                && !self.folder.join(&old).exists()
            {
                out.insert(old);
            }
        }
        Ok(out)
    }

    /// Free notes that are gone. One that was moved or renamed left its old name on purpose.
    fn lost(&self) -> Result<Vec<String>> {
        let (gone, there): (Vec<_>, Vec<_>) = self.changed()?.into_iter().partition(|(_, g)| *g);
        if gone.is_empty() {
            return Ok(Vec::new());
        }
        let there: Vec<_> = there.into_iter().map(|(p, _)| p).collect();
        let left = self.left(&there, &self.git().tree("HEAD")?)?;
        let was = self.earlier(&self.files()?);
        let gone = gone.into_iter().map(|(p, _)| p).filter(|p| {
            !left.contains(p) && Code::of_file(p).is_none_or(|c| !was.contains(&c.to_string()))
        });
        Ok(gone.collect())
    }

    /// Codes that a note in the folder had before.
    fn earlier(&self, files: &BTreeSet<String>) -> BTreeSet<String> {
        let texts = files
            .iter()
            .filter(|p| p.ends_with(".md"))
            .filter_map(|p| self.read(p));
        let headers = texts.filter_map(|t| Header::parse(&t).ok());
        headers.flat_map(|(h, _)| h.was).collect()
    }

    /// Notes are never deleted, so a missing one was lost, such as by checking out old code.
    fn restore(&self, lost: &[String], out: &mut String) -> Result<()> {
        let git = self.git();
        for path in lost {
            let kept = self.kept().and_then(|k| {
                git.bytes(&["cat-file", "blob", &format!("{k}:{path}")], None)
                    .ok()
            });
            match kept {
                Some(text) => self.write(path, &text)?,
                None => drop(git.run(&["checkout", "--quiet", "HEAD", "--", path])?),
            }
        }
        // New notes exist only in what was kept.
        if !lost.is_empty()
            && let Some(kept) = self.kept()
        {
            for (path, id) in git.tree(&kept)? {
                // A saved text that is gone now was taken out or renamed since. A draft was not.
                let object = format!("--find-object={id}");
                let saved = || git.run(&["log", "-1", "--format=%H", &object, "HEAD", "--", &path]);
                if !self.folder.join(&path).exists()
                    && saved().is_ok_and(|s| s.is_empty())
                    && let Some(text) = self.blob(&id)
                {
                    self.write(&path, &text)?;
                }
            }
        }
        if !lost.is_empty() {
            let _ = writeln!(
                out,
                "restored {}",
                report::count(lost.len(), "missing note")
            );
        }
        Ok(())
    }

    /// Brings what was approved since into the rules that someone edits here. Otherwise the next
    /// proposal would undo it.
    fn join_rules(&self, out: &mut String) -> Result<()> {
        let git = self.code();
        let Some(now) = git.id(RULES) else {
            return Ok(());
        };
        let before = git.id(PLACED);
        if before.as_ref() == Some(&now) {
            return Ok(());
        }
        let old = before
            .map(|b| git.tree(&b))
            .transpose()?
            .unwrap_or_default();
        let new = git.tree(&now)?;
        let saved = self.git().tree("HEAD")?;
        for path in self.proposed()? {
            let (Some((was, a)), Some((now, b))) = (self.kin(&path, &old)?, self.kin(&path, &new)?)
            else {
                continue;
            };
            if path != was && saved.contains_key(&path) {
                continue;
            }
            let mine = self.read(&path).ok_or("cannot read a rule")?;
            // Its file got a new name since. A name that someone chose here stays.
            if path == was && now != was {
                fs::remove_file(self.folder.join(&path))?;
                self.write(&now, mine.as_bytes())?;
            }
            let path = if path == was { now } else { path };
            if a == b {
                continue;
            }
            if marked(&mine) || mine.contains('\0') {
                // This stays the base until someone has written one text that can be saved.
                return Ok(());
            }
            let folder = tempfile::tempdir()?;
            let parts = [Some(mine.into_bytes()), self.blob(&a), self.blob(&b)];
            for (name, text) in ["yours", "before", "approved"].iter().zip(parts) {
                fs::write(folder.path().join(name), text.ok_or("cannot read a rule")?)?;
            }
            let mut merge = clean_git(folder.path());
            let merge = merge.args(["merge-file", "-p", "yours", "before", "approved"]);
            let joined = merge.output()?;
            // The number of places with two versions, or an error.
            match joined.status.code() {
                Some(0) => {
                    let _ = writeln!(
                        out,
                        "joined your edit of {path} with what was approved since"
                    );
                }
                Some(1..=127) => {
                    let _ = writeln!(
                        out,
                        "A change of the same lines of {path} was approved. Both versions are now in the file, between <<<<<<< and >>>>>>>. Write one text from them, then run undercar save"
                    );
                }
                _ => return Err(format!("cannot join two versions of {path}").into()),
            }
            self.write(&path, &joined.stdout)?;
        }
        // From here on, a text that differs is an edit, so the old ones have to go first.
        let past = self.past();
        for (path, id) in self.rules_on_disk(&self.files()?)? {
            match new.get(&path) {
                Some(b) if *b != id && self.was_approved(&past, &path, &id) => {
                    self.write(&path, &self.blob(b).ok_or("cannot read a rule")?)?;
                }
                None if self.was_approved(&past, &path, &id) => {
                    fs::remove_file(self.folder.join(&path))?
                }
                _ => {}
            }
        }
        git.run(&["update-ref", PLACED, &now])?;
        Ok(())
    }

    /// Writes approved rules into the folder. A text that was never approved is someone's edit.
    /// Returns those that are left, as `proposed` would.
    fn place_rules(&self, out: &mut String) -> Result<Vec<String>> {
        self.join_rules(out)?;
        let accepted = self.rules()?;
        let saved = self.git().tree("HEAD")?;
        let files = self.files()?;
        let was = self.earlier(&files);
        let here = self.rules_on_disk(&files)?;
        let past = self.past_of(&here, &accepted);
        let proposed = self.proposed_of(&here, &accepted, &saved, &past);
        let left = self.left(&proposed, &accepted)?;
        for (path, id) in &accepted {
            let write = match here.get(path) {
                Some(old) => {
                    old != id
                        && (saved.get(path) == Some(old) || self.was_approved(&past, path, old))
                }
                None => {
                    !left.contains(path)
                        && Code::of_file(path).is_none_or(|c| !was.contains(&c.to_string()))
                }
            };
            if write {
                self.write(path, &self.blob(id).ok_or("cannot read a rule")?)?;
            }
        }
        for (path, old) in &here {
            if !accepted.contains_key(path) && self.was_approved(&past, path, old) {
                fs::remove_file(self.folder.join(path))?;
            }
        }
        // Only approved texts came or went, so the list of the others still holds.
        Ok(proposed)
    }

    /// Takes approved rules out of the way of a checkout that brings files of the same name.
    fn make_room(&self, target: &str) -> Result<()> {
        let (coming, accepted) = (self.git().tree(target)?, self.rules()?);
        let saved = self.git().tree("HEAD")?;
        let mut ours = self.rules_on_disk(&self.files()?)?;
        ours.retain(|path, id| accepted.get(path) == Some(id));
        let mut ours: Vec<_> = ours.into_keys().collect();
        // Someone who saves with plain Git can put the generated list on the branch.
        if self.folder.join("CODES.md").is_file() {
            ours.push("CODES.md".into());
        }
        for path in ours {
            if coming.get(&path) != saved.get(&path) {
                match saved.contains_key(&path) {
                    true => drop(self.git().run(&["checkout", "--quiet", "--", &path])?),
                    false => fs::remove_file(self.folder.join(&path))?,
                }
            }
        }
        Ok(())
    }

    fn show(&self, commit: &str) -> std::result::Result<(), Failed> {
        self.make_room(commit).map_err(|e| Failed(e.to_string()))?;
        self.git()
            .run(&["checkout", "--quiet", "--detach", commit])?;
        Ok(())
    }

    fn unsaved(&self) -> Result<String> {
        let id = Git {
            folder: self.root,
            index: None,
        }
        .run(&["rev-parse", "--absolute-git-dir"])?;
        Ok(format!("{UNSAVED}{}", hash(id)))
    }

    /// Where notes stay that were saved and not sent. The commit of the folder goes with it.
    fn held(&self) -> Result<String> {
        Ok(format!("{}-saved", self.unsaved()?))
    }

    fn hold(&self) -> Result<()> {
        let (git, name) = (self.git(), self.held()?);
        let (head, target) = (git.id("HEAD"), git.id(FREE));
        let (head, target) = (head.ok_or("no commit")?, target.ok_or("no notes branch")?);
        if !git.has(&head, &target) {
            git.run(&["update-ref", &name, &head])?;
        } else if git.id(&name).is_some() {
            git.run(&["update-ref", "-d", &name])?;
        }
        Ok(())
    }

    fn kept(&self) -> Option<String> {
        let name = self.unsaved().ok()?;
        self.code().id(&name).map(|_| name)
    }

    /// The notes of the folder with every edit. `None` without one.
    fn unsaved_tree(&self) -> Result<Option<String>> {
        let (changed, rules) = (self.changed()?, self.proposed()?);
        if rules.is_empty() && !changed.values().any(|gone| !gone) {
            return Ok(None);
        }
        let there = changed.iter().filter(|(_, gone)| !**gone).map(|(p, _)| p);
        let there: Vec<_> = there.chain(&rules).collect();
        let tree = self.git().build(Some("HEAD"), |git| {
            let there = there.into_iter().map(String::as_str);
            git.run(&[&["add", "--force", "--"], &there.collect::<Vec<_>>()[..]].concat())?;
            Ok(())
        })?;
        Ok(Some(tree))
    }

    /// Keeps what is not saved yet in Git, on this machine only. A command such as
    /// `git worktree remove` deletes an ignored folder without a question.
    pub fn keep(&self) -> Result<()> {
        if !mounted(self.root, self.config) {
            return Ok(());
        }
        let Some(tree) = self.unsaved_tree()? else {
            return Ok(());
        };
        let git = self.git();
        let name = self.unsaved()?;
        if git
            .run(&["rev-parse", &format!("{name}^{{tree}}")])
            .is_ok_and(|t| t == tree)
        {
            return Ok(());
        }
        let commit = git.commit(&tree, &["HEAD"], "Edits that were not saved")?;
        git.run(&["update-ref", &name, &commit])?;
        Ok(())
    }

    /// Two agents can take the same next number. The note that is not shared yet gives way.
    fn renumber(
        &self,
        new: &[String],
        taken: &BTreeMap<String, String>,
        out: &mut String,
    ) -> Result<BTreeMap<String, String>> {
        let mut renamed = BTreeMap::new();
        for path in new {
            let Some(old) = Code::of_file(path) else {
                continue;
            };
            let same = |p: &&String| Code::of_file(p).as_ref() == Some(&old);
            if taken.contains_key(path) || !taken.keys().any(|p| same(&p)) {
                continue;
            }
            let here = self.files()?;
            // Without a readable header nobody can tell whose number it is. `refuse` reports it.
            let mut notes = here.iter().filter(|p| p.ends_with(".md") && same(p));
            let unclear = notes.any(|p| self.read(p).is_some_and(|t| Header::parse(&t).is_err()));
            if unclear || self.known(path, taken)? {
                continue;
            }
            let all = taken.keys().chain(&here).filter_map(|p| Code::of_file(p));
            let highest = all
                .filter(|c| c.series() == old.series())
                .map(|c| c.number)
                .max();
            let mut code = old.clone();
            code.number = highest.unwrap_or(0) + 1;
            if code.number > 999 {
                return Err(format!("{} has no numbers left", code.series()).into());
            }
            let to = path.replace(name(path), &format!("{code}{}", &name(path)[Code::LEN..]));
            // Others may mean the note that is already shared, so only edited files change.
            let files = Snapshot::worktree_in(self.root)?;
            let inside = format!("{}/", self.config.notes);
            for (at, file) in &files.files {
                let Ok(text) = &file.text else { continue };
                if file.uncommitted || at.strip_prefix(&inside) == Some(path) {
                    let (text, count) = rename(text, &old, &code);
                    if count > 0 {
                        let text = text.replace(name(path), name(&to));
                        fs::write(self.root.join(at), text)?;
                    }
                }
            }
            fs::rename(self.folder.join(path), self.folder.join(&to))?;
            let _ = writeln!(
                out,
                "{old} was taken in the meantime, so this note is now {code}. Code that you already committed may still name the old one"
            );
            renamed.insert(path.clone(), to);
        }
        Ok(renamed)
    }

    /// Everything that would make a note unsafe or useless for others.
    fn refuse(&self, mine: &[String]) -> Result<()> {
        let mut bad = Vec::new();
        for path in mine {
            let text = self
                .read(path)
                .ok_or_else(|| format!("cannot read {path} as text"))?;
            if let Some(what) = private(&text) {
                bad.push(format!("{path}: looks as if it holds {what}"));
            }
            if text.contains('\0') {
                bad.push(format!(
                    "{path}: holds a NUL character, so Git takes it for no text"
                ));
            }
            if marked(&text) {
                bad.push(format!("{path}: two versions are still to be joined"));
            } else if let Some(what) = later::broken(path, &text) {
                bad.push(format!("{path}: {what}"));
            }
        }
        let files = Snapshot::worktree_in(self.root)?;
        let problems = report::problems(&files, &crate::links::Index::build(&files));
        for problem in problems {
            let of = |p: &String| problem.starts_with(&format!("{}/{p}:", self.config.notes));
            if mine.iter().any(of) {
                bad.push(problem);
            }
        }
        match bad.is_empty() {
            true => Ok(()),
            false => {
                Err(format!("nothing was saved. Fix this first:\n  {}", bad.join("\n  ")).into())
            }
        }
    }

    /// Shares the edits that have a reason, each reason in a commit of its own, and puts changed
    /// rules on branches for pull requests, one for each reason. Edits without one stay here.
    pub fn save(&self, edits: &[Edit], limit: Duration) -> Result<Report> {
        self.save_without(None, edits, limit)
    }

    /// Takes a mark out of the shared notes. No other file may leave them.
    pub fn withdraw(&self, mark: &str, why: &str, limit: Duration) -> Result<Report> {
        self.save_without(Some((mark, why)), &[], limit)
    }

    /// Saves edits, and also takes out a mark if one is given, with the reason.
    fn save_without(
        &self,
        mark: Option<(&str, &str)>,
        edits: &[Edit],
        limit: Duration,
    ) -> Result<Report> {
        if !mounted(self.root, self.config) {
            return Err("there is no notes folder here yet. Run undercar sync".into());
        }
        for why in edits.iter().filter_map(|e| e.why.as_ref()) {
            if why.trim().is_empty() {
                return Err("say why the notes changed".into());
            }
            if let Some(what) = private(why) {
                return Err(
                    format!("nothing was saved. The reason looks as if it holds {what}").into(),
                );
            }
        }
        let _alone = self.alone(limit)?;
        self.keep()?;
        let mut out = String::new();
        let warning = self.fetch(limit);
        if let Ok(Some(warning)) = &warning {
            return Err(format!("nothing was saved. {warning}").into());
        }
        let git = self.git();
        if git.id(FREE).is_none() {
            return Err("the notes branch is not here. Run undercar sync".into());
        }
        let parted = self.part_rules(limit, false, &mut out)?;
        let mut good = parted == Some(true);
        self.join_rules(&mut out)?;
        let head = git.id("HEAD").ok_or("the notes folder has no commit")?;
        self.check_commits(&head, &git.id(FREE).ok_or("no notes branch")?)?;
        let (rules, ours) = (self.rules()?, git.tree(&head)?);
        let mut lost = self.lost()?;
        // Whoever deleted the file of the mark by hand wanted the same.
        lost.retain(|p| mark.is_none_or(|(m, _)| m != p));
        if let Some(path) = lost.first() {
            return Err(format!(
                "nothing was saved. {path} is gone, and notes are archived instead of deleted. undercar sync brings it back"
            ).into());
        }
        for path in rules.keys().filter(|p| self.read(p).is_none()) {
            let Some(code) = Code::of_file(path).map(|c| c.to_string()) else {
                continue;
            };
            let files = self.files()?;
            let moved = files.iter().find(|p| {
                let header = self.read(p).and_then(|t| Header::parse(&t).ok());
                header.is_some_and(|(h, _)| h.was.contains(&code))
            });
            if moved.is_some_and(|p| !self.config.needs_yes(p)) {
                return Err(format!(
                    "nothing was saved. {code} is an approved rule, and moving it to a type without approval would retire it. Archive it instead"
                ).into());
            }
        }

        if let Some((path, why)) = mark.filter(|(path, _)| !self.leaves(path)) {
            let file = self.folder.join(path);
            if !self.has(path) {
                return Err("another call has already withdrawn this mark".into());
            }
            if file.exists() {
                fs::remove_file(file)?;
            }
            self.record(why, &[path.to_owned()], &BTreeMap::new())?;
            // Otherwise a later repair of the folder would bring it back from there.
            match self.unsaved_tree()? {
                Some(_) => self.keep()?,
                None => drop(git.run(&["update-ref", "-d", &self.unsaved()?])),
            }
        }

        let mut reasons: BTreeMap<_, _> = edits
            .iter()
            .filter_map(|e| Some((e.path.clone(), e.why.clone()?.trim().to_owned())))
            .collect();
        let new = reasons.keys().filter(|p| !ours.contains_key(*p));
        let new: Vec<_> = new.cloned().collect();
        for (old, new) in self.renumber(&new, &self.taken()?, &mut out)? {
            let why = reasons.remove(&old).ok_or("expected a reason")?;
            reasons.insert(new, why);
        }
        // What was approved or renamed since the edits were listed counts as it is now.
        let mut now = self.edits()?;
        for edit in &mut now {
            edit.why = reasons.remove(&edit.path);
        }
        let (now, left): (Vec<_>, Vec<_>) = now.into_iter().partition(|e| e.why.is_some());
        let paths = |rule: bool| -> Vec<String> {
            let of = now.iter().filter(|e| e.rule == rule);
            of.map(|e| e.path.clone()).collect()
        };
        let mine = paths(false);
        self.refuse(&[&mine[..], &paths(true)].concat())?;
        self.renew(&mine)?;

        let lessons = mine.iter().filter_map(|path| {
            let text = self.read(path)?;
            // A note that moved still has its ID.
            let same = |id: &str| {
                let old = self.blob(id)?;
                let old = String::from_utf8_lossy(&old).into_owned();
                (Header::parse(&old).ok()?.0.id == Header::parse(&text).ok()?.0.id).then_some(old)
            };
            let new = learned(&text).len();
            if new == 0 {
                return None;
            }
            let old = match ours.get(path) {
                Some(id) => same(id),
                None => ours.values().find_map(|id| same(id)),
            };
            let old = old.map_or(0, |t| learned(&t).len());
            (new > old).then(|| (format!("{}/{path}", self.config.notes), new))
        });
        // They are kept here even if the server refuses them, so they count now.
        let lessons: Vec<_> = lessons.collect();

        // As this agent wrote them, before the edits of others join.
        let saved = now.iter().filter_map(|e| {
            let words = crate::marks::words(&self.read(&e.path)?);
            Some((format!("{}/{}", self.config.notes, e.path), words))
        });
        let saved: Vec<_> = saved.collect();

        // Each reason once, in the order of the notes.
        let mut groups = Vec::<(&str, bool, Vec<String>)>::new();
        let order = edits.iter().filter_map(|e| e.why.as_deref());
        for why in order.map(str::trim) {
            for rule in [false, true] {
                if groups.iter().any(|(w, r, _)| *w == why && *r == rule) {
                    continue;
                }
                let of = now
                    .iter()
                    .filter(|e| e.rule == rule && e.why.as_deref() == Some(why));
                groups.push((why, rule, of.map(|e| e.path.clone()).collect()));
            }
        }
        let none = BTreeMap::new();
        let gone = |paths: &[String]| -> Vec<String> {
            let of = now.iter().filter(|e| paths.contains(&e.path));
            of.flat_map(|e| e.gone.iter().cloned()).collect()
        };
        for (why, rule, paths) in &groups {
            if !rule {
                self.record(why, &[&paths[..], &gone(paths)].concat(), &none)?;
                self.release(paths)?;
            }
        }
        good &= self.share(&mut out, limit)?;
        self.hold()?;
        let mut first = true;
        for (why, rule, paths) in &groups {
            if !*rule || paths.is_empty() {
                continue;
            }
            if !self.propose(paths, why, limit, &mut first, &mut out)? {
                good = false;
                continue;
            }
            if !self.send {
                continue;
            }
            self.release(paths)?;
            // A free note that became a rule leaves once the rule is where others can see it.
            let gone = gone(paths);
            if !gone.is_empty() {
                self.record(why, &gone, &none)?;
                good &= self.share(&mut out, limit)?;
                self.hold()?;
            }
        }
        self.place_rules(&mut out)?;
        self.name_left(&now, &left, &mut out)?;
        for edit in &now {
            let known = ours.contains_key(&edit.path) || rules.contains_key(&edit.path);
            if !known && edit.gone.is_empty() {
                out += &self.unseen(edit).unwrap_or_default();
            }
        }
        if out.is_empty() {
            out = "nothing to save\n".into();
            for open in self.open()? {
                let files: Vec<_> = open.files.iter().map(|p| label(p)).collect();
                let place = self.place_of(&open.name, None);
                let _ = writeln!(
                    out,
                    "{} waits for a person's yes. {place}",
                    files.join(", ")
                );
            }
        }
        if good && self.unsaved_tree()?.is_none() {
            let _ = git.run(&["update-ref", "-d", &self.unsaved()?]);
        }
        Ok(Report {
            text: out,
            // Whoever only had somebody else's draft here saved nothing. An edit that is no longer
            // one was saved by another call while this one waited.
            good: good
                && (mark.is_some() || left.is_empty() || edits.iter().any(|e| e.why.is_some())),
            lessons,
            saved,
        })
    }

    /// Says that a note will not come up by itself, because it names no file, and which files its
    /// text names. Whoever wrote it still knows what it is about.
    fn unseen(&self, edit: &Edit) -> Option<String> {
        let text = self.read(&edit.path)?;
        let (header, _) = Header::parse(&text).ok()?;
        let shown = Code::of_file(&edit.path).is_some_and(|c| c.kind == "110") && runs_tests(&text)
            // undercar task lists every task.
            || crate::tasks::is_task(&edit.path);
        if !header.files.is_empty()
            || header.scope.is_some()
            || !comes_with_files(&edit.path)
            || shown
        {
            return None;
        }
        let notes = format!("{}/", self.config.notes);
        let mut files = BTreeSet::new();
        for word in text.split(|c: char| c.is_whitespace() || "`'\"()[]<>,;:#*|".contains(c)) {
            let word = word.trim_start_matches("../").trim_end_matches('.');
            let plain = word.contains('/') && !word.starts_with('/') && !word.contains("..");
            if plain && !word.starts_with(&notes) && self.root.join(word).is_file() {
                files.insert(word);
            }
        }
        let files: Vec<_> = files.into_iter().take(SUGGESTED).collect();
        let which = match files.is_empty() {
            true => String::new(),
            false => format!(". Its text names {}", files.join(", ")),
        };
        Some(format!(
            "{} names no file, so an agent only finds it by searching. If it is about files, list them under files in its header and save it again{which}\n",
            edit.label()
        ))
    }

    /// Says which edits stay, and what that means for the notes that were saved.
    fn name_left(&self, now: &[Edit], left: &[Edit], out: &mut String) -> Result<()> {
        let (drafts, others): (Vec<_>, Vec<_>) = left.iter().partition(|e| e.draft);
        let names = |all: &[&Edit]| {
            let all: Vec<_> = all.iter().map(|e| e.label()).collect();
            all.join(", ")
        };
        if !others.is_empty() {
            let _ = writeln!(out, "Not saved, still only here: {}", names(&others));
            if others.iter().all(|e| e.plain) {
                out.push_str("undercar save alone saves them, because they need no reason\n");
            }
        }
        if !drafts.is_empty() {
            let _ = writeln!(
                out,
                "Not saved, because somebody edited it before you started: {}. It can be an unfinished draft. If it is yours to save, name it before its reason",
                names(&drafts)
            );
        }
        let saved = self.taken()?;
        for new in left.iter().filter(|e| !saved.contains_key(&e.path)) {
            let to = name(&new.path);
            let by = now
                .iter()
                .filter(|e| self.read(&e.path).is_some_and(|t| t.contains(to)));
            for by in by {
                let _ = writeln!(
                    out,
                    "{} links to {}, which others don't have until it is saved too",
                    by.label(),
                    new.label()
                );
            }
        }
        Ok(())
    }

    /// Commits these free notes. The other edits stay as they are. `held` has the texts of notes
    /// whose file was edited again since.
    fn record(&self, why: &str, paths: &[String], held: &BTreeMap<String, String>) -> Result<()> {
        let (git, changed) = (self.git(), self.changed()?);
        let paths: Vec<_> = paths
            .iter()
            .filter(|p| changed.contains_key(*p) || held.contains_key(*p))
            .collect();
        if paths.is_empty() {
            return Ok(());
        }
        let tree = git.build(Some("HEAD"), |git| {
            for path in &paths {
                match held.get(*path) {
                    Some(id) => git.put(path, id)?,
                    None => drop(git.run(&["add", "--all", "--force", "--", path])?),
                }
            }
            Ok(())
        })?;
        if git.run(&["rev-parse", "HEAD^{tree}"])? == tree {
            return Ok(());
        }
        let commit = git.commit(&tree, &["HEAD"], why)?;
        // The files already are as in this commit.
        git.run(&["reset", "--quiet", &commit])?;
        Ok(())
    }

    /// Takes rules out of commits that someone made here with Git or an editor. They would count
    /// for nobody there, so each one goes where a person can agree to it, with the same reason.
    /// `None` if the server did not take one and `again` asks to leave everything for a next try.
    fn part_rules(&self, limit: Duration, again: bool, out: &mut String) -> Result<Option<bool>> {
        let git = self.git();
        let (Some(head), Some(target)) = (git.id("HEAD"), git.id(FREE)) else {
            return Ok(Some(true));
        };
        if git.has(&head, &target) {
            return Ok(Some(true));
        }
        let base = git.run(&["merge-base", &head, &target])?;
        let args = ["diff", "--name-only", "--no-renames", "-z", &base, &head];
        let names = git.run(&args)?;
        let changed = self.changed()?;
        let names = names.split_terminator('\0').map(str::to_owned);
        let names = names.filter(|p| !changed.contains_key(p) && !self.config.needs_yes(p));
        self.release(&names.collect::<Vec<_>>())?;
        let old = git.tree(&base)?;
        let foreign = |p: &str| p == "CODES.md" || self.config.needs_yes(p);
        let ours = git.run(&["rev-list", "--reverse", &format!("{base}..{head}")])?;
        let mut ours: Vec<_> = ours.lines().map(str::to_owned).collect();
        let mut found = false;
        for commit in &ours {
            let tree = git.tree(commit)?;
            found |= tree
                .iter()
                .any(|(p, id)| foreign(p) && old.get(p) != Some(id));
        }
        if !found {
            return Ok(Some(true));
        }
        let merges = ["rev-list", "--merges", &format!("{base}..{head}")];
        let joined = !git.run(&merges)?.is_empty();
        if joined {
            ours = vec![head.clone()];
        }
        // A free note that became a rule stays until the rule is where others can see it.
        let mut left = BTreeMap::new();
        for (path, id) in git.tree(&head)? {
            let text = self.blob(&id).filter(|_| self.config.needs_yes(&path));
            let text = text.and_then(|t| String::from_utf8(t).ok());
            let header = text.and_then(|t| Header::parse(&t).ok());
            let was = header.map(|(h, _)| h.was).unwrap_or_default();
            let from = old.keys().filter(|p| {
                !foreign(p) && Code::of_file(p).is_some_and(|c| was.contains(&c.to_string()))
            });
            left.extend(from.map(|p| (p.clone(), path.clone())));
        }
        let (mut tip, mut before) = (base.clone(), old.clone());
        let mut reasons = BTreeMap::new();
        for commit in &ours {
            let why = match joined {
                true => self.messages(&head, &base)?,
                false => git.run(&["log", "-1", "--format=%B", commit])?,
            };
            let why = why.trim().to_owned();
            let now = git.tree(commit)?;
            for (path, id) in now.iter().filter(|(p, _)| self.config.needs_yes(p)) {
                if before.get(path) != Some(id) {
                    reasons.insert(path.clone(), why.clone());
                }
            }
            let tree = git.build(Some(commit), |git| {
                for path in now.keys().chain(old.keys()).filter(|p| foreign(p)) {
                    match old.get(path) {
                        Some(id) => git.put(path, id)?,
                        None => {
                            git.run(&["update-index", "--force-remove", "--", path])?;
                        }
                    }
                }
                for path in left.keys() {
                    git.put(path, &old[path])?;
                }
                Ok(())
            })?;
            if git.run(&["rev-parse", &format!("{tip}^{{tree}}")])? != tree {
                tip = git.commit(&tree, &[&tip], &why)?;
            }
            before = now;
        }
        git.run(&["reset", "--quiet", &tip])?;
        self.join_rules(out)?;

        // A text that was edited again since is not finished.
        let here = self.rules_on_disk(&self.files()?)?;
        let edited: BTreeSet<_> = self.proposed()?.into_iter().collect();
        reasons.retain(|p, _| edited.contains(p) && here.get(p) == before.get(p));
        let taken = self.taken()?;
        let new: Vec<_> = reasons.keys().cloned().collect();
        for (old, new) in self.renumber(&new, &taken, out)? {
            let why = reasons.remove(&old).ok_or("expected a reason")?;
            reasons.insert(new, why);
        }
        let mut groups = BTreeMap::<String, Vec<String>>::new();
        for (path, why) in reasons {
            groups.entry(why).or_default().push(path);
        }
        let (mut good, mut first) = (true, true);
        for (why, paths) in &groups {
            let trouble = match private(why) {
                Some(what) => Err(format!("its reason looks as if it holds {what}").into()),
                None => self.refuse(paths),
            };
            if let Err(e) = trouble {
                good = false;
                let _ = writeln!(
                    out,
                    "Only on this machine, until undercar save shares it: {}. {e}",
                    paths.join(", ")
                );
                continue;
            }
            if !self.propose(paths, why, limit, &mut first, out)? {
                if again {
                    // The next try needs the reason, so the commit stays as it was.
                    git.run(&["reset", "--quiet", &head])?;
                    return Ok(None);
                }
                good = false;
                continue;
            }
            self.release(paths)?;
            let gone = left
                .iter()
                .filter(|(_, to)| self.send && paths.contains(to));
            let gone: Vec<_> = gone.map(|(p, _)| p.clone()).collect();
            self.record(why, &gone, &BTreeMap::new())?;
        }
        Ok(Some(good))
    }

    /// Every note that is shared, with rules that wait for approval and new notes that wait for
    /// their code.
    fn taken(&self) -> Result<BTreeMap<String, String>> {
        let mut out = self.placed()?;
        let new = self.later(&out).into_iter().filter(Later::is_new);
        let new: Vec<_> = new.collect();
        for later in new {
            if let Some(id) = out.get(&later.place).cloned() {
                out.entry(later.note).or_insert(id);
            }
        }
        Ok(out)
    }

    /// Every file that is shared, with rules that wait for approval.
    fn placed(&self) -> Result<BTreeMap<String, String>> {
        let git = self.code();
        let waiting = git.run(&["for-each-ref", "--format=%(refname)", WAITING])?;
        let mut out = BTreeMap::new();
        for name in [FREE, RULES].into_iter().chain(waiting.lines()) {
            if let Some(id) = git.id(name) {
                out.extend(git.tree(&id)?);
            }
        }
        Ok(out)
    }

    /// Where our history and theirs part, if both gave the same number to different notes.
    fn same_numbers(&self, head: &str, target: &str) -> Result<Option<String>> {
        let git = self.git();
        if git.has(target, head) {
            return Ok(None);
        }
        let base = git.run(&["merge-base", head, target])?;
        let (old, theirs) = (git.tree(&base)?, git.tree(target)?);
        let codes = |p: &String| Code::of_file(p);
        let both = git.tree(head)?.into_keys().any(|p| {
            !old.contains_key(&p)
                && !theirs.contains_key(&p)
                && codes(&p).is_some()
                // A file that only got a new name took no number.
                && !old.keys().any(|o| codes(o) == codes(&p))
                && theirs.keys().any(|t| codes(t) == codes(&p))
        });
        Ok(both.then_some(base))
    }

    /// What went to others, one line for each reason.
    fn told(&self, old: &str, new: &str) -> Result<String> {
        let git = self.git();
        let mut out = String::new();
        for commit in git
            .run(&["rev-list", "--reverse", &format!("{old}..{new}")])?
            .lines()
        {
            let args = ["diff-tree", "-r", "-z", "--name-only", "--no-commit-id"];
            let args = [&args[..], &["--no-renames", "--diff-filter=d", commit]].concat();
            let names = git.run(&args)?;
            let names: BTreeSet<_> = names.split_terminator('\0').map(label).collect();
            let why = git.run(&["log", "-1", "--format=%s", commit])?;
            let names: Vec<_> = names.into_iter().collect();
            let why = crate::import::lines(&why);
            let _ = match names.is_empty() {
                // It only took something out, and says so itself.
                true => writeln!(out, "  {why}"),
                false => writeln!(out, "  {}: {why}", few(&names)),
            };
        }
        Ok(out)
    }

    /// Sends the commits of the folder.
    fn share(&self, out: &mut String, limit: Duration) -> Result<bool> {
        let git = self.git();
        let shared = self.code().run(&["config", "remote.origin.url"]).is_ok();
        for _ in 0..TRIES {
            let (head, target) = (git.id("HEAD"), git.id(FREE));
            let (head, target) = (head.ok_or("no commit")?, target.ok_or("no notes branch")?);
            if git.has(&head, &target) {
                self.show_beside(&target, out)?;
                return Ok(true);
            }
            if let Some(base) = self.same_numbers(&head, &target)? {
                self.number_again(&head, &base, out)?;
                continue;
            }
            let commit = match git.has(&target, &head) {
                true => head,
                false => match self.join(&head, &target, out)? {
                    Ok(commit) => commit,
                    Err(both) if both.iter().all(|p| self.is_plain_wait(p)) => {
                        let _ = writeln!(
                            out,
                            "Not saved: {} was shared or dropped by someone else meanwhile. Your text is still in the file. Run undercar save again, and what you changed is shared too",
                            both.join(", ")
                        );
                        return Ok(false);
                    }
                    Err(both) => {
                        let _ = writeln!(
                            out,
                            "Not saved: someone else changed the same lines of {}. Both versions are now in the file, between <<<<<<< and >>>>>>>. Write one text from them, then run undercar save again",
                            both.join(", ")
                        );
                        return Ok(false);
                    }
                },
            };
            let what = self.told(&target, &commit)?;
            if !self.send {
                self.show_beside(&commit, out)?;
                let _ = write!(out, "Saved {KEPT}\n{what}");
                return Ok(true);
            }
            if shared {
                let to = format!("{commit}:refs/heads/{}/notes", self.prefix);
                if let Err(e) = git.run(&["push", "--quiet", "origin", &to]) {
                    if e.late() && self.fetch(limit).is_ok_and(|w| w.is_none()) {
                        continue;
                    }
                    let _ = write!(
                        out,
                        "Saved on this machine only, because the server refused it or did not answer: {}. The next undercar sync or session shares it, unless the same notes have unsaved edits then\n{what}",
                        e.reason()
                    );
                    return Ok(false);
                }
            }
            git.run(&["update-ref", FREE, &commit])?;
            let place = if shared {
                "for everyone"
            } else {
                "here, because this repository has no origin"
            };
            let _ = write!(out, "Saved {place}, at {}:\n{what}", &commit[..7]);
            self.show_beside(&commit, out)?;
            return Ok(true);
        }
        let _ = writeln!(
            out,
            "Saved on this machine only, because others kept saving at the same time. Run undercar save again"
        );
        Ok(false)
    }

    /// Makes our commits again from where the others left, with free numbers for the new notes.
    fn number_again(&self, head: &str, base: &str, out: &mut String) -> Result<()> {
        let git = self.git();
        let mut made = Vec::new();
        let range = format!("{base}..{head}");
        for commit in git.run(&["rev-list", "--reverse", &range])?.lines() {
            let args = ["diff-tree", "-r", "-z", "--name-only", "--no-commit-id"];
            let names = git.run(&[&args[..], &["--no-renames", commit]].concat())?;
            let names: Vec<_> = names.split_terminator('\0').map(str::to_owned).collect();
            made.push((git.run(&["log", "-1", "--format=%B", commit])?, names));
        }
        // What was edited since is not part of those commits.
        let mut edited = self.changed()?;
        git.run(&["reset", "--quiet", base])?;
        let (new, old) = (git.tree(head)?.into_keys(), git.tree(base)?);
        let new: Vec<_> = new.filter(|p| !old.contains_key(p)).collect();
        let renamed = self.renumber(&new, &self.taken()?, out)?;
        let there = git.tree(head)?;
        edited.retain(|p, _| there.contains_key(p));
        let mut held = BTreeMap::new();
        for path in edited.into_keys() {
            let mut text = self.blob(&there[&path]).ok_or("cannot read a note")?;
            for (old, new) in &renamed {
                let codes = (Code::of_file(old), Code::of_file(new));
                if let ((Some(from), Some(to)), Ok(all)) = (codes, std::str::from_utf8(&text)) {
                    let (all, _) = rename(&all.replace(name(old), name(new)), &from, &to);
                    text = all.into_bytes();
                }
            }
            let id = self.store(&text)?;
            held.insert(renamed.get(&path).cloned().unwrap_or(path), id);
        }
        for (why, mut paths) in made {
            let more: Vec<_> = paths
                .iter()
                .filter_map(|p| renamed.get(p).cloned())
                .collect();
            paths.extend(more);
            self.record(why.trim(), &paths, &held)?;
        }
        Ok(())
    }

    /// Shows a commit in the folder. Edits that stay unsaved are joined with it.
    fn show_beside(&self, commit: &str, out: &mut String) -> Result<()> {
        let git = self.git();
        if self.show(commit).is_ok() {
            return Ok(());
        }
        // Git tells of files with two versions by its status, and the texts show them too.
        let done = git.run(&["checkout", "--quiet", "--merge", "--detach", commit]);
        if git.id("HEAD").as_deref() != Some(commit) {
            done?;
            return Err("cannot show the newest notes in the folder".into());
        }
        git.run(&["reset", "--quiet"])?;
        for (path, gone) in self.changed()? {
            if !gone && self.read(&path).is_some_and(|t| marked(&t)) {
                let _ = writeln!(
                    out,
                    "Someone else changed the same lines of {path}, which you are editing. Both versions are now in the file, between <<<<<<< and >>>>>>>. Write one text from them before you save it"
                );
            }
        }
        Ok(())
    }

    /// Shares notes that were saved while the server did not answer. Nobody asked for it at this
    /// moment, so whatever needs a choice is left to `save`. Returns why they stay here.
    fn deliver(&self, head: &str, target: &str, limit: Duration) -> Result<Option<String>> {
        let git = self.git();
        let ask = |why: &str| Ok(Some(format!("{why}. Run undercar save")));
        let base = git.run(&["merge-base", head, target])?;
        let mut touched = BTreeSet::new();
        for side in [head, target] {
            let args = ["diff", "--name-only", "--no-renames", "-z", &base, side];
            let names = git.run(&args)?;
            touched.extend(names.split_terminator('\0').map(str::to_owned));
        }
        if self.changed()?.keys().any(|p| touched.contains(p)) {
            return ask("the folder also has edits that are not saved");
        }
        if self.same_numbers(head, target)?.is_some() {
            return ask("another note got the same number");
        }
        // Somebody may have committed here with Git alone, where nothing checked the text.
        if let Err(e) = self.check_commits(head, target) {
            return Ok(Some(e.to_string()));
        }
        let commit = match git.has(target, head) {
            true => head.to_owned(),
            false => {
                let (tree, both) = self.merged(head, target)?;
                if !both.is_empty() {
                    let both = both.join(", ");
                    return ask(&format!("someone else changed the same lines of {both}"));
                }
                self.stack(head, target, &tree)?
            }
        };
        if !self.send {
            // The newest notes of others still have to be in the folder.
            self.show(&commit)?;
            return Ok(None);
        }
        if self.code().run(&["config", "remote.origin.url"]).is_ok() {
            let to = format!("{commit}:refs/heads/{}/notes", self.prefix);
            if let Err(e) = git.bytes(&["push", "--quiet", "origin", &to], Some(limit)) {
                return Ok(Some(format!(
                    "the server refused them or did not answer: {}. The next undercar sync or session tries again",
                    e.reason()
                )));
            }
        }
        git.run(&["update-ref", FREE, &commit])?;
        self.show(&commit)?;
        Ok(None)
    }

    /// Fails if a commit that the server does not have holds what `save` would refuse. All of
    /// them are sent, so a secret that a later commit took out counts too.
    fn check_commits(&self, head: &str, target: &str) -> Result<()> {
        let git = self.git();
        if git.has(head, target) {
            return Ok(());
        }
        let base = git.run(&["merge-base", head, target])?;
        let objects = git.run(&["rev-list", "--objects", &format!("{target}..{head}")])?;
        let texts = objects.lines().filter_map(|l| {
            let (id, path) = l.split_once(' ')?;
            Some((path, self.blob(id)?))
        });
        let texts = texts.chain([(
            "a commit message",
            self.messages(head, target)?.into_bytes(),
        )]);
        for (place, text) in texts {
            if let Some(what) = private(&String::from_utf8_lossy(&text)) {
                return Err(format!(
                    "nothing was shared, because {place} in an earlier commit looks as if it holds {what}. Run git -C {} reset --soft {}, take it out of the text, then run undercar save",
                    self.config.notes, &base[..7]
                ).into());
            }
        }
        let old = git.tree(&base)?;
        let new = git.tree(head)?.into_iter();
        let new = new.filter(|(p, id)| {
            old.get(p) != Some(id) && !self.config.needs_yes(p) && self.read(p).is_some()
        });
        self.refuse(&new.map(|(p, _)| p).collect::<Vec<_>>())
    }

    /// Why each of our commits that they don't have was made.
    fn messages(&self, head: &str, target: &str) -> Result<String> {
        let range = format!("{target}..{head}");
        let args = ["log", "--reverse", "--format=%B", &range];
        Ok(self.git().run(&args)?.trim().to_owned())
    }

    /// Puts our commits on top of theirs. `Err` names files with two versions, now in the folder.
    fn join(
        &self,
        head: &str,
        target: &str,
        out: &mut String,
    ) -> Result<std::result::Result<String, Vec<String>>> {
        let git = self.git();
        let (tree, both) = self.merged(head, target)?;
        if both.is_empty() {
            return Ok(Ok(self.stack(head, target, &tree)?));
        }
        let edited = self.changed()?;
        self.show_beside(target, out)?;
        let args = ["diff", "--name-only", "--no-renames", "-z", target, &tree];
        let names = git.run(&args)?;
        // A mark that was taken back is no lost note, so this stays saved for the next try.
        let there = git.tree(&tree)?;
        let names = names.split_terminator('\0');
        let (back, names): (Vec<_>, Vec<_>) =
            names.partition(|p| p.starts_with(MARKS) && !there.contains_key(*p));
        if !back.is_empty() {
            let range = format!("{target}..{head}");
            for path in back {
                let file = self.folder.join(path);
                if file.exists() {
                    fs::remove_file(file)?;
                }
                let why = git.run(&["log", "-1", "--format=%s", &range, "--", path])?;
                self.record(&why, &[path.to_owned()], &BTreeMap::new())?;
            }
        }
        for path in names {
            if !edited.contains_key(path) {
                git.run(&["restore", "--source", &tree, "--worktree", "--", path])
                    .or_else(|e| match git.tree(&tree) {
                        // It can only fail for a file that is new to the folder's commit.
                        Ok(all) if all.contains_key(path) => {
                            let text = self.blob(&all[path]).unwrap_or_default();
                            self.write(path, &text).map_err(|e| Failed(e.to_string()))?;
                            Ok(String::new())
                        }
                        _ => Err(e),
                    })?;
            }
        }
        Ok(Err(both))
    }

    /// Our commits again, one by one after theirs, so that each keeps its reason. `tree` is what
    /// comes out in the end. If the steps between don't fit, one commit holds everything.
    fn stack(&self, head: &str, target: &str, tree: &str) -> Result<String> {
        let git = self.git();
        let of = |c: &str| git.run(&["rev-parse", &format!("{c}^{{tree}}")]);
        let mut tip = target.to_owned();
        let range = format!("{target}..{head}");
        for commit in git.run(&["rev-list", "--reverse", &range])?.lines() {
            let base = format!("--merge-base={commit}^");
            let args = [
                "-c",
                "merge.directoryRenames=false",
                "merge-tree",
                "--write-tree",
                "--no-messages",
                &base,
                &tip,
                commit,
            ];
            // An older Git doesn't know this option, and a conflict fails too.
            let Ok(next) = git.run(&args) else { break };
            if of(&tip)? != next {
                let why = git.run(&["log", "-1", "--format=%B", commit])?;
                tip = git.commit(&next, &[&tip], why.trim())?;
            }
        }
        match of(&tip)? == tree {
            true => Ok(tip),
            false => Ok(git.commit(tree, &[target], &self.messages(head, target)?)?),
        }
    }

    /// The tree of both versions together, and the files that have two versions in it.
    fn merged(&self, head: &str, target: &str) -> Result<(String, Vec<String>)> {
        let git = self.git();
        let args = [
            // Otherwise Git moves new notes along when all others of a folder were archived.
            "-c",
            "merge.directoryRenames=false",
            "merge-tree",
            "--write-tree",
            "--no-messages",
            "--name-only",
            "-z",
            target,
            head,
        ];
        let (out, clean) = match git.run(&args) {
            Ok(out) => (out, true),
            Err(_) => {
                // Git reports a conflict as a failure, with the result where it always is.
                let mut again = clean_git(&self.folder);
                let out = again.args(args).output()?;
                if out.status.code() != Some(1) {
                    return Err("cannot join two versions of the notes".into());
                }
                (String::from_utf8_lossy(&out.stdout).into_owned(), false)
            }
        };
        let mut parts = out.split_terminator('\0');
        let tree = parts.next().ok_or("expected a tree")?.trim().to_owned();
        if clean {
            return Ok((tree, Vec::new()));
        }
        let both: BTreeSet<_> = parts.filter(|p| !p.is_empty()).map(str::to_owned).collect();
        // Files with two versions, or a reason why there is none.
        match both.is_empty() {
            true => Err("cannot join two versions of the notes".into()),
            false => Ok((tree, both.into_iter().collect())),
        }
    }

    /// Where a person agrees to a change. The title of a new pull request is filled in.
    fn place_of(&self, branch: &str, why: Option<&str>) -> String {
        let to = format!("{}/{branch}", self.prefix);
        let Some(place) = connect::web(self.root) else {
            return format!("It is on {to} and a person agrees to it with undercar approve");
        };
        let url = format!("{place}/compare/{}/rules...{to}?expand=1", self.prefix);
        match why.and_then(|w| w.lines().next()) {
            Some(why) => format!(
                "Open a pull request, its title is filled in: {url}&title={}",
                encode(&report::short(why, 200))
            ),
            None => format!("Its pull request: {url}"),
        }
    }

    /// Puts changed rules on a branch of their own. Only a merged pull request makes them count.
    /// A rule that already waits for a yes stays on its branch.
    fn propose(
        &self,
        paths: &[String],
        why: &str,
        limit: Duration,
        first: &mut bool,
        out: &mut String,
    ) -> Result<bool> {
        let (code, git) = (self.code(), self.git());
        let open = self.open()?;
        let known = code.run(&["for-each-ref", "--format=%(refname)", MINE])?;
        for name in known.lines() {
            if !open.iter().any(|o| o.name == name[MINE.len()..]) {
                code.run(&["update-ref", "-d", name])?;
            }
        }
        let same =
            |a: &str, b: &str| a == b || (Code::of_file(a).is_some() && label(a) == label(b));
        let home = |path: &str| {
            let mut all = open.iter();
            all.position(|o| o.files.iter().any(|f| same(f, path)))
        };
        let other = paths.iter().find_map(|p| home(p));
        let mut groups = BTreeMap::<Option<usize>, Vec<String>>::new();
        for path in paths {
            groups
                .entry(home(path).or(other))
                .or_default()
                .push(path.clone());
        }
        if std::mem::take(first) {
            let what = match self.send {
                true => "Needs a person's yes. Until then other agents keep the approved version:",
                false => "Needs a person's yes later:",
            };
            let _ = writeln!(out, "{what}");
        }
        for (at, mut paths) in groups {
            let names: BTreeSet<_> = paths.iter().map(|p| label(p)).collect();
            let names: Vec<_> = names.into_iter().collect();
            let _ = writeln!(out, "  {}: {}", few(&names), crate::import::lines(why));
            if !self.send {
                // Not even a branch, or a later save would take it for one that was sent.
                let _ = writeln!(out, "  The changed rules stay {KEPT}");
                continue;
            }
            let open = at.map(|i| &open[i]);
            let base = git.id(RULES);
            let start = match open {
                Some(open) => match &open.tree {
                    Some(tree) => Some(tree.clone()),
                    // The folder holds the text that joins both.
                    None => {
                        let here = open.files.iter().filter(|p| self.read(p).is_some());
                        paths.extend(here.cloned());
                        base.clone()
                    }
                },
                None => base.clone(),
            };
            let tree = self.with_rules(&paths, start.as_deref())?;
            let tip = open.map(|o| o.tip.clone());
            let branch = match open {
                Some(open) => open.name.clone(),
                None => {
                    let id = uuid::Uuid::now_v7().simple().to_string();
                    let folder = paths[0].split('/').next().unwrap_or_default();
                    let what = Code::of_file(&paths[0]);
                    let what = what.map_or_else(|| folder.to_owned(), |c| c.to_string());
                    format!("change/{what}-{}", &id[id.len() - 6..])
                }
            };
            let place = self.place_of(&branch, open.is_none().then_some(why));
            let _ = writeln!(out, "  {place}");
            let tree_of = |t: &String| git.run(&["rev-parse", &format!("{t}^{{tree}}")]).ok();
            if tip.as_ref().and_then(tree_of).as_ref() == Some(&tree) {
                continue;
            }
            let parents = match (&tip, &base) {
                (Some(t), Some(b)) if !git.has(b, t) => vec![t.as_str(), b.as_str()],
                (Some(t), _) => vec![t.as_str()],
                (None, Some(b)) => vec![b.as_str()],
                (None, None) => vec![],
            };
            let commit = git.commit(&tree, &parents, why)?;
            let to = format!("{commit}:refs/heads/{}/{branch}", self.prefix);
            if code.run(&["config", "remote.origin.url"]).is_ok()
                && let Err(e) = git.bytes(&["push", "--quiet", "origin", &to], Some(limit))
            {
                let _ = writeln!(
                    out,
                    "  But the server refused it, so the changed rules are only on this machine: {}. Run undercar save again",
                    e.reason()
                );
                return Ok(false);
            }
            code.run(&["update-ref", &format!("{MINE}{branch}"), &commit])?;
            // Without a server, this is where other folders of this repository find it.
            code.run(&[
                "update-ref",
                &format!("{WAITING}{}", &branch["change/".len()..]),
                &commit,
            ])?;
        }
        Ok(true)
    }

    /// The approved rules with these files of the folder. A rule that moved leaves its old name.
    fn with_rules(&self, paths: &[String], start: Option<&str>) -> Result<String> {
        let git = self.git();
        let old = start.map(|s| git.tree(s)).transpose()?.unwrap_or_default();
        let left = self.left(paths, &old)?;
        let headers = paths.iter().filter_map(|p| self.read(p));
        let headers = headers.filter_map(|t| Header::parse(&t).ok());
        let was: BTreeSet<_> = headers.flat_map(|(h, _)| h.was).collect();
        git.build(start, |git| {
            for path in paths {
                git.run(&["add", "--force", "--", path])?;
            }
            for old in old.keys().filter(|p| self.read(p).is_none()) {
                let moved = Code::of_file(old).is_some_and(|c| was.contains(&c.to_string()));
                if moved || left.contains(old) {
                    git.run(&["rm", "--cached", "--quiet", "--", old])?;
                }
            }
            Ok(())
        })
    }
}

/// A changed rule that waits for a person's yes.
pub struct Change {
    name: String,
    commit: String,
    /// What it changes, for a person to read.
    pub text: String,
}

impl Notes<'_> {
    /// The changed rules that wait, for a server without pull requests or no server at all.
    pub fn waiting(&self, limit: Duration) -> Result<Vec<Change>> {
        if let Some(place) = connect::web(self.root) {
            return Err(format!(
                "changed rules are approved by merging their pull requests into {}/rules: {place}/pulls",
                self.prefix
            ).into());
        }
        if !self.send {
            return Err(format!("an approved rule goes to everyone, but notes stay {KEPT}").into());
        }
        if let Some(warning) = self.fetch(limit)? {
            return Err(warning.into());
        }
        let git = self.code();
        let base = git
            .id(RULES)
            .ok_or("the rules are not here. Run undercar sync")?;
        let refs = git.run(&["for-each-ref", "--format=%(refname)", WAITING])?;
        let mut out = Vec::new();
        for name in refs.lines() {
            let commit = git.id(name).ok_or("expected a commit")?;
            // One that was approved adds nothing.
            let range = format!("{base}...{commit}");
            let diff = git.run(&[
                "diff",
                "--no-color",
                "--no-ext-diff",
                "--no-textconv",
                "--no-renames",
                // Otherwise one odd character or a setting hides the whole text.
                "--text",
                &range,
            ])?;
            if git.has(&commit, &base) || diff.is_empty() {
                continue;
            }
            let why = git.run(&[
                "log",
                "--reverse",
                "--no-merges",
                "--format=%an: %B",
                &format!("{base}..{commit}"),
            ])?;
            let text = format!("{}\n\n{diff}\n", why.trim());
            out.push(Change {
                name: name.to_owned(),
                commit,
                text: crate::import::lines(&text),
            });
        }
        Ok(out)
    }

    /// Makes a changed rule count. Only call this after a person said yes to its text.
    pub fn accept(&self, change: &Change) -> Result<String> {
        let git = self.code();
        let base = git.id(RULES).ok_or("the rules are not here")?;
        let args = [
            // Otherwise Git moves new notes along when all others of a folder were archived.
            "-c",
            "merge.directoryRenames=false",
            "merge-tree",
            "--write-tree",
            "--no-messages",
            &base,
            &change.commit,
        ];
        let tree = git.run(&args).map_err(|_| {
            "another approved change touches the same lines. Run undercar sync where it was written, join both texts, and save it again"
        })?;
        let commit = git.commit(&tree, &[&base, &change.commit], APPROVED)?;
        let origin = git.run(&["config", "remote.origin.url"]).is_ok();
        if origin {
            let to = format!("{commit}:refs/heads/{}/rules", self.prefix);
            git.run(&["push", "--quiet", "origin", &to])?;
        }
        // Fails if someone else approved a change at the same moment.
        git.run(&["update-ref", RULES, &commit, &base])?;
        git.run(&["update-ref", "-d", &change.name])?;
        let mut out = format!("approved, at {}\n", &commit[..7]);
        if mounted(self.root, self.config) {
            self.place_rules(&mut out)?;
        }
        Ok(out)
    }
}

/// Says how the notes here differ from what is shared, for `undercar status`.
pub fn status(root: &Path, config: &Config) -> Vec<(bool, String)> {
    let Ok(notes) = Notes::new(root, config) else {
        return Vec::new();
    };
    let git = notes.code();
    let mut out = Vec::new();
    for (name, own) in [("notes", FREE), ("rules", RULES)] {
        let (good, fix) = match git.id(own) {
            Some(_) => (true, ""),
            None => (false, ". undercar sync fetches them"),
        };
        out.push((
            good,
            format!("notes of the branch {}/{name}{fix}", notes.prefix),
        ));
    }
    let there = mounted(root, config);
    out.push((
        there,
        format!(
            "folder {}/ that shows them. undercar sync creates it",
            config.notes
        ),
    ));
    if let Some(why) = trouble(root) {
        let what = match overwritten(&why) {
            true => why,
            false => format!(
                "newest notes, because the last fetch failed: {why}. When the server can be reached, run undercar sync"
            ),
        };
        out.push((false, what));
    }
    let own = notes.unsaved().unwrap_or_default();
    let kept = git.run(&["for-each-ref", "--format=%(refname)", UNSAVED]);
    for name in kept
        .iter()
        .flat_map(|l| l.lines())
        .filter(|n| !n.starts_with(&own))
    {
        out.push((true, format!("edits from another folder that were never saved: git show {name}. To forget them: git update-ref -d {name}")));
    }
    out.extend(notes.waits().into_iter().map(|w| (true, w)));
    if there {
        let changed = notes.edits().map_or(0, |c| c.len());
        out.push((
            true,
            format!("{} not saved yet", report::count(changed, "note")),
        ));
        let proposed = notes.proposed().unwrap_or_default();
        if !proposed.is_empty() {
            out.push((true, format!("not approved yet: {}", proposed.join(", "))));
        }
    }
    out
}

/// Gives the notes their own branches, with the history they had. Only on this machine.
pub fn start(files: &Snapshot, prefix: &str) -> Result<String> {
    let config = files
        .config
        .as_ref()
        .ok_or("Undercar is not set up here. Run undercar init")?;
    if config.branch.is_some() {
        return Err("the notes already have branches of their own".into());
    }
    if files.uncommitted > 0 {
        return Err("commit or stash your changes first, so that nothing gets mixed up".into());
    }
    let root = files.root();
    let git = Git {
        folder: root,
        index: None,
    };
    if git.run(&["rev-parse", "--is-shallow-repository"])? == "true" {
        return Err("this clone lacks older commits, so the notes would lose their history. Run git fetch --unshallow first".into());
    }
    if git.id(FREE).is_some()
        || git
            .id(&format!("refs/remotes/origin/{prefix}/notes"))
            .is_some()
    {
        return Err(format!("the branch {prefix}/notes already exists").into());
    }
    for name in [
        format!("refs/heads/{prefix}"),
        format!("refs/remotes/origin/{prefix}"),
    ] {
        if git.id(&name).is_some() {
            return Err(format!("Git cannot keep a branch {prefix} beside {prefix}/notes. Rename it, or choose another --name").into());
        }
    }
    let raw = fs::read_to_string(root.join(".undercar.toml"))?;
    let raw = format!(
        "# Notes live on the branches {prefix}/notes and {prefix}/rules. undercar sync fetches them.\nbranch = {prefix:?}\n{raw}"
    );
    let after = Config::parse(&raw)?;
    let inside = format!("{}/", config.notes);
    let log = git.run(&[
        "rev-list",
        "--reverse",
        "--first-parent",
        "HEAD",
        "--",
        &config.notes,
    ])?;
    // A rule that became a free note keeps its history there, under its earlier codes.
    let mut freed = BTreeSet::new();
    for (path, text) in files.texts() {
        let inside = path.strip_prefix(&inside);
        if inside.is_some_and(|p| Code::of_file(p).is_some() && !after.needs_yes(p))
            && let Ok((header, _)) = Header::parse(text)
        {
            freed.extend(header.was);
        }
    }
    let rule = |path: &str| {
        let code = Code::of_file(path).map(|c| c.to_string());
        after.needs_yes(path) && code.is_none_or(|c| !freed.contains(&c))
    };
    let mut tips: [Option<(String, String)>; 2] = [None, None];
    let (mut count, start) = (
        [0, 0],
        git.run(&["hash-object", "-t", "tree", "/dev/null"])?,
    );
    for commit in log.lines() {
        let all = git.run(&["ls-tree", "-r", "-z", commit, "--", &inside])?;
        let author = git.run(&["show", "-s", "--format=%an%x00%ae%x00%aI%x00%B", commit])?;
        let mut author = author.splitn(4, '\0');
        let (name, mail, date) = (author.next(), author.next(), author.next());
        let message = format!(
            "{}\n\nCode: {commit}",
            author.next().unwrap_or_default().trim()
        );
        for (i, tip) in tips.iter_mut().enumerate() {
            let lines = all.split_terminator('\0').filter_map(|l| {
                let (meta, path) = l.split_once('\t')?;
                let path = path.strip_prefix(&inside)?;
                (path != "CODES.md" && rule(path) == (i == 1)).then_some((meta, path))
            });
            let tree = git.build(None, |git| {
                for (meta, path) in lines {
                    let mut meta = meta.split(' ');
                    let (mode, id) = (
                        meta.next().unwrap_or_default(),
                        meta.nth(1).unwrap_or_default(),
                    );
                    git.run(&[
                        "update-index",
                        "--add",
                        "--cacheinfo",
                        &format!("{mode},{id},{path}"),
                    ])?;
                }
                Ok(())
            })?;
            if tip.as_ref().map_or(&start, |(_, t)| t) == &tree {
                continue;
            }
            let mut command = clean_git(root);
            command.args([
                "-c",
                "commit.gpgsign=false",
                "commit-tree",
                &tree,
                "-m",
                &message,
            ]);
            if let Some((parent, _)) = tip {
                command.args(["-p", parent]);
            }
            for (key, value) in [("NAME", name), ("EMAIL", mail), ("DATE", date)] {
                let value = value.unwrap_or_default();
                command.env(format!("GIT_AUTHOR_{key}"), value);
                command.env(format!("GIT_COMMITTER_{key}"), value);
            }
            let made = command.output()?;
            if !made.status.success() {
                return Err(String::from_utf8_lossy(&made.stderr).into_owned().into());
            }
            count[i] += 1;
            *tip = Some((String::from_utf8(made.stdout)?.trim().to_owned(), tree));
        }
    }
    for (tip, own) in tips.iter().zip([FREE, RULES]) {
        let id = match tip {
            Some((id, _)) => id.clone(),
            // An empty branch is still there to be protected.
            None => git.commit(&start, &[], "Start")?,
        };
        git.run(&["update-ref", own, &id])?;
    }
    fs::write(root.join(".undercar.toml"), raw)?;
    for (file, line) in [
        (".gitignore", format!("/{inside}")),
        (".ignore", format!("!/{inside}")),
    ] {
        let path = root.join(file);
        let old = fs::read_to_string(&path).unwrap_or_default();
        if !old.lines().any(|l| l == line) {
            let gap = if old.is_empty() || old.ends_with('\n') {
                ""
            } else {
                "\n"
            };
            fs::write(path, format!("{old}{gap}{line}\n"))?;
        }
    }
    // Files that Git already follows are not ignored, so the code has to let go of them.
    git.run(&["rm", "-r", "--quiet", "--cached", "--", &config.notes])?;
    fs::remove_dir_all(root.join(&config.notes))?;
    let notes = Notes::new(root, &after)?;
    let target = git.id(FREE).ok_or("expected the new branch")?;
    notes.mount(&target, &mut String::new())?;
    notes.place_rules(&mut String::new())?;
    notes.write("CODES.md", after.list().as_bytes())?;
    Ok(format!(
        "{inside} now shows two new branches, with their history: {} in {prefix}/notes and {} in {prefix}/rules.\n\
         Nothing was sent to a server, and nothing is committed on the branch of the code. For that, a person can run:\n\
         \x20 git push origin {FREE}:refs/heads/{prefix}/notes {RULES}:refs/heads/{prefix}/rules\n\
         \x20 undercar upgrade\n\
         \x20 git add -A && git commit\n\
         Then protect both branches on the server against overwriting and deleting, and let {prefix}/rules change only through pull requests. A job that runs undercar check needs undercar sync first.\n\
         Merge other branches that change notes before this one.\n",
        report::count(count[0], "change"),
        report::count(count[1], "change"),
    ))
}

fn hash(value: impl Hash) -> String {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::secret;

    #[test]
    fn secrets_are_told_from_words_about_them() {
        let key = format!("token ghp_{}", "a1".repeat(18));
        assert_eq!(secret(&key), Some("a GitHub token"));
        assert_eq!(
            secret(&format!("AKIA{}", "Z7".repeat(8))),
            Some("an AWS key")
        );
        assert_eq!(secret("Tokens start with ghp_ or sk-ant-."), None);
        assert_eq!(
            secret("the task-list-with-a-very-long-name-that-goes-on-and-on"),
            None
        );
    }
}
