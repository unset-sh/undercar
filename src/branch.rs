//! Keeps notes on branches of their own, so that the history of the code holds only code.
//! `PREFIX/notes` takes notes that need no approval, `PREFIX/rules` only what a person approved.
//! The notes folder shows both. Git ignores it on the branches of the code.
use crate::{
    Result,
    checkout::rename,
    codes::{Code, Config},
    connect::clean_git,
    header::Header,
    links::Source,
    report,
    report::learned,
    snapshot::Snapshot,
    sync,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

/// Copies of the branches that only move forward. A fetch by a person or a client writes
/// `origin/*` and would take over a history that someone rewrote.
pub const FREE: &str = "refs/undercar/notes";
pub const RULES: &str = "refs/undercar/rules";
/// Edits that were not saved, kept before a command that could delete the folder.
const UNSAVED: &str = "refs/undercar/unsaved/";
/// The change of a rule that this working tree proposed. Git keeps these per working tree.
const MINE: &str = "refs/worktree/undercar/";
/// The approved rules that this working tree had last.
const PLACED: &str = "refs/worktree/undercar-placed";
/// Changed rules that wait for a person's yes, from every folder and clone.
const WAITING: &str = "refs/undercar/change/";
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

    fn id(&self, name: &str) -> Option<String> {
        let name = format!("{name}^{{commit}}");
        self.run(&["rev-parse", "--verify", "--quiet", &name]).ok()
    }

    fn has(&self, old: &str, new: &str) -> bool {
        self.run(&["merge-base", "--is-ancestor", old, new]).is_ok()
    }

    /// Paths and blobs of a commit.
    fn tree(&self, commit: &str) -> Result<BTreeMap<String, String>> {
        let out = self.run(&["ls-tree", "-r", "-z", "--full-tree", commit])?;
        let entries = out.split_terminator('\0').filter_map(|l| {
            let (meta, path) = l.split_once('\t')?;
            Some((path.to_owned(), meta.rsplit(' ').next()?.to_owned()))
        });
        Ok(entries.collect())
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
    let args = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    let file = Path::new(&git.run(&args).ok()?).join("hooks/pre-push");
    (fs::symlink_metadata(&file).is_err() || is_guard(&file)).then_some(file)
}

fn is_guard(file: &Path) -> bool {
    fs::read_to_string(file).is_ok_and(|text| text.contains("# Written by Undercar. It stops"))
}

/// Takes the hook before a push away.
pub fn unguard(root: &Path) -> Result<()> {
    let git = Git {
        folder: root,
        index: None,
    };
    let args = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    let hooks = Path::new(&git.run(&args)?).join("hooks");
    // prek and pre-commit keep an earlier hook under the second name and go on running it.
    for file in [hooks.join("pre-push"), hooks.join("pre-push.legacy")] {
        if is_guard(&file) {
            fs::remove_file(file)?;
        }
    }
    Ok(())
}

/// Holds why the last fetch of the notes failed. All worktrees of a clone share it.
fn trouble_file(root: &Path) -> Option<PathBuf> {
    let git = Git {
        folder: root,
        index: None,
    };
    let args = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    Some(Path::new(&git.run(&args).ok()?).join("undercar-fetch-failed"))
}

/// Whether the folder is a working tree of its own.
pub(crate) fn mounted(root: &Path, config: &Config) -> bool {
    root.join(&config.notes).join(".git").is_file()
}

/// Texts that are almost certainly a secret. A note reaches the server without a review.
fn secret(text: &str) -> Option<&'static str> {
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

    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.folder.join(path)).ok()
    }

    fn write(&self, path: &str, text: &[u8]) -> Result<()> {
        let file = self.folder.join(path);
        fs::create_dir_all(file.parent().ok_or("expected a folder")?)?;
        Ok(fs::write(file, text)?)
    }

    /// Fetches both branches. A history that was rewritten on the server is not taken over.
    fn fetch(&self, limit: Duration) -> Result<Option<String>> {
        let done = self.fetch_now(limit);
        self.remember(done.as_ref().err().map(ToString::to_string));
        done
    }

    fn fetch_now(&self, limit: Duration) -> Result<Option<String>> {
        let git = self.code();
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
        match git.bytes(&[&args[..], &more].concat(), Some(limit)) {
            Ok(_) => Ok(None),
            Err(Failed(text)) if text.contains("[rejected]") => {
                let of = |name: &str| {
                    let mut lines = text.lines().filter(|l| l.contains("[rejected]"));
                    lines.any(|l| l.split_whitespace().any(|w| w.ends_with(name)))
                };
                let names = ["notes", "rules"]
                    .into_iter()
                    .filter(|n| of(&format!("/{n}")));
                let names: Vec<_> = names.map(|n| format!("{}/{n}", self.prefix)).collect();
                Ok((!names.is_empty()).then(|| format!(
                    "WARNING: someone overwrote the history of {} on the server. The notes here keep the old history. Ask a person which one is right",
                    names.join(" and ")
                )))
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Whether a rule in the folder is only an approved version that is old by now, and nobody's
    /// edit. An even earlier text is an edit, as `undercar restore` makes.
    fn was_approved(&self, path: &str, id: &str) -> bool {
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
        let accepted = self.rules()?;
        let saved = self.git().tree("HEAD")?;
        let mut out = Vec::new();
        for (path, id) in self.rules_on_disk()? {
            // Whoever put a rule on the branch of the free notes did not ask anyone.
            let strange = saved.get(&path) == Some(&id) && accepted.contains_key(&path);
            if accepted.get(&path) != Some(&id) && !strange && !self.was_approved(&path, &id) {
                out.push(path);
            }
        }
        Ok(out)
    }

    /// The rules in the folder, with the blob that each text would be.
    fn rules_on_disk(&self) -> Result<BTreeMap<String, String>> {
        let files = self.files()?.into_iter();
        let there = |p: &String| self.config.needs_yes(p) && self.folder.join(p).is_file();
        let paths: Vec<_> = files.filter(there).collect();
        if paths.is_empty() {
            return Ok(BTreeMap::new());
        }
        let args = ["hash-object", "--no-filters", "--"].into_iter();
        let args: Vec<_> = args.chain(paths.iter().map(String::as_str)).collect();
        let out = self.git().run(&args)?;
        let ids = out.lines().map(str::to_owned);
        Ok(paths.iter().cloned().zip(ids).collect())
    }

    fn blob(&self, id: &str) -> Option<Vec<u8>> {
        self.code().bytes(&["cat-file", "blob", id], None).ok()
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

    /// Fetches the notes and shows the newest ones in the folder. Edits that are not saved stay.
    pub fn sync(&self, limit: Duration) -> Result<Report> {
        let begin = Instant::now();
        let mut out = String::new();
        let mut good = true;
        match self.fetch(limit) {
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
        let git = self.code();
        let Some(target) = git.id(FREE) else {
            return Err(format!(
                "{out}The notes of this repository are not here, so its rules are unknown. They are on the branches {0}/notes and {0}/rules",
                self.prefix
            ).into());
        };
        let lost = self.mount(&target, &mut out)?;
        self.restore(&lost, &mut out)?;
        let head = self
            .git()
            .id("HEAD")
            .ok_or("the notes folder has no commit")?;
        if head != target {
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
        self.place_rules(&mut out)?;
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
        let proposed = self.proposed()?;
        if !proposed.is_empty() {
            let _ = writeln!(
                out,
                "changed here and not approved: {}",
                proposed.join(", ")
            );
        }
        Ok(Report {
            text: out,
            good,
            lessons: Vec::new(),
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
        let was = self.earlier()?;
        let gone = gone.into_iter().map(|(p, _)| p).filter(|p| {
            !left.contains(p) && Code::of_file(p).is_none_or(|c| !was.contains(&c.to_string()))
        });
        Ok(gone.collect())
    }

    /// Codes that a note in the folder had before.
    fn earlier(&self) -> Result<BTreeSet<String>> {
        let files = self.files()?;
        let texts = files
            .iter()
            .filter(|p| p.ends_with(".md"))
            .filter_map(|p| self.read(p));
        let headers = texts.filter_map(|t| Header::parse(&t).ok());
        Ok(headers.flat_map(|(h, _)| h.was).collect())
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
                if !self.folder.join(&path).exists()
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
        for (path, id) in self.rules_on_disk()? {
            match new.get(&path) {
                Some(b) if *b != id && self.was_approved(&path, &id) => {
                    self.write(&path, &self.blob(b).ok_or("cannot read a rule")?)?;
                }
                None if self.was_approved(&path, &id) => fs::remove_file(self.folder.join(&path))?,
                _ => {}
            }
        }
        git.run(&["update-ref", PLACED, &now])?;
        Ok(())
    }

    /// Writes approved rules into the folder. A text that was never approved is someone's edit.
    fn place_rules(&self, out: &mut String) -> Result<()> {
        self.join_rules(out)?;
        let accepted = self.rules()?;
        let saved = self.git().tree("HEAD")?;
        let was = self.earlier()?;
        let left = self.left(&self.proposed()?, &accepted)?;
        let here = self.rules_on_disk()?;
        for (path, id) in &accepted {
            let write = match here.get(path) {
                Some(old) => {
                    old != id && (saved.get(path) == Some(old) || self.was_approved(path, old))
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
            if !accepted.contains_key(path) && self.was_approved(path, old) {
                fs::remove_file(self.folder.join(path))?;
            }
        }
        Ok(())
    }

    /// Takes approved rules out of the way of a checkout that brings files of the same name.
    fn make_room(&self, target: &str) -> Result<()> {
        let (coming, accepted) = (self.git().tree(target)?, self.rules()?);
        let saved = self.git().tree("HEAD")?;
        let mut ours = self.rules_on_disk()?;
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

    /// Keeps what is not saved yet in Git, on this machine only. A command such as
    /// `git worktree remove` deletes an ignored folder without a question.
    pub fn keep(&self) -> Result<()> {
        if !mounted(self.root, self.config) {
            return Ok(());
        }
        let (changed, rules) = (self.changed()?, self.proposed()?);
        if rules.is_empty() && !changed.values().any(|gone| !gone) {
            return Ok(());
        }
        let git = self.git();
        let tree = git.build(Some("HEAD"), |git| {
            for path in changed
                .iter()
                .filter(|(_, gone)| !**gone)
                .map(|(p, _)| p)
                .chain(&rules)
            {
                git.run(&["add", "--force", "--", path])?;
            }
            Ok(())
        })?;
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
    ) -> Result<()> {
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
        }
        Ok(())
    }

    /// Everything that would make a note unsafe or useless for others.
    fn refuse(&self, mine: &[String]) -> Result<()> {
        let mut bad = Vec::new();
        for path in mine {
            let text = self
                .read(path)
                .ok_or_else(|| format!("cannot read {path} as text"))?;
            if let Some(what) = secret(&text) {
                bad.push(format!("{path}: looks as if it holds {what}"));
            }
            if text.contains('\0') {
                bad.push(format!(
                    "{path}: holds a NUL character, so Git takes it for no text"
                ));
            }
            if marked(&text) {
                bad.push(format!("{path}: two versions are still to be joined"));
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

    /// Shares edited notes, and puts changed rules on a branch for a pull request.
    pub fn save(&self, why: &str, limit: Duration) -> Result<Report> {
        if !mounted(self.root, self.config) {
            return Err("there is no notes folder here yet. Run undercar sync".into());
        }
        if why.trim().is_empty() {
            return Err("say why the notes changed".into());
        }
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
        if let Some(what) = secret(why) {
            return Err(
                format!("nothing was saved. The reason looks as if it holds {what}").into(),
            );
        }
        self.join_rules(&mut out)?;
        let head = git.id("HEAD").ok_or("the notes folder has no commit")?;
        self.check_commits(&head, &git.id(FREE).ok_or("no notes branch")?)?;
        let (rules, ours) = (self.rules()?, git.tree(&head)?);
        if let Some(path) = self.lost()?.first() {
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
        let taken = self.taken()?;
        let free = |notes: &Self| -> Result<Vec<String>> {
            let all = notes.changed()?.into_iter().filter(|(_, gone)| !gone);
            Ok(all.map(|(p, _)| p).collect())
        };
        let new = free(self)?.into_iter().chain(self.proposed()?);
        let new: Vec<_> = new.filter(|p| !ours.contains_key(p)).collect();
        self.renumber(&new, &taken, &mut out)?;
        let (mine, proposed) = (free(self)?, self.proposed()?);
        self.refuse(&[&mine[..], &proposed].concat())?;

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
        let mut good = self.share(&mine, why, &mut out, limit)?;
        self.hold()?;
        if !proposed.is_empty() {
            good &= self.propose(&proposed, why, &mut out)?;
        }
        self.place_rules(&mut out)?;
        if out.is_empty() {
            out = "nothing to save\n".into();
        }
        if good && self.proposed()?.is_empty() {
            let _ = git.run(&["update-ref", "-d", &self.unsaved()?]);
        }
        Ok(Report {
            text: out,
            good,
            lessons,
        })
    }

    /// Commits every changed note that needs no approval.
    fn record(&self, why: &str) -> Result<()> {
        let (git, changed) = (self.git(), self.changed()?);
        if changed.is_empty() {
            return Ok(());
        }
        let tree = git.build(Some("HEAD"), |git| {
            for path in changed.keys() {
                git.run(&["add", "--all", "--force", "--", path])?;
            }
            Ok(())
        })?;
        let commit = git.commit(&tree, &["HEAD"], why)?;
        // The files already are as in this commit.
        git.run(&["reset", "--quiet", &commit])?;
        Ok(())
    }

    /// Every note that is shared, with rules that wait for approval.
    fn taken(&self) -> Result<BTreeMap<String, String>> {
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

    fn share(&self, mine: &[String], why: &str, out: &mut String, limit: Duration) -> Result<bool> {
        let git = self.git();
        self.record(why)?;
        let shared = self.code().run(&["config", "remote.origin.url"]).is_ok();
        for _ in 0..TRIES {
            let (head, target) = (git.id("HEAD"), git.id(FREE));
            let (head, target) = (head.ok_or("no commit")?, target.ok_or("no notes branch")?);
            if git.has(&head, &target) {
                self.show(&target)?;
                return Ok(true);
            }
            if let Some(base) = self.same_numbers(&head, &target)? {
                let range = format!("{base}..{head}");
                let messages = git.run(&["log", "--reverse", "--format=%B", &range])?;
                git.run(&["reset", "--quiet", &base])?;
                let new = git.tree(&head)?.into_keys();
                let old = git.tree(&base)?;
                let new: Vec<_> = new.filter(|p| !old.contains_key(p)).collect();
                self.renumber(&new, &self.taken()?, out)?;
                self.record(messages.trim())?;
                continue;
            }
            let commit = match git.has(&target, &head) {
                true => head,
                false => match self.join(&head, &target)? {
                    Ok(commit) => commit,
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
            if !self.send {
                self.show(&commit)?;
                let _ = writeln!(out, "Saved {KEPT}");
                return Ok(true);
            }
            if shared {
                let to = format!("{commit}:refs/heads/{}/notes", self.prefix);
                if let Err(Failed(e)) = git.run(&["push", "--quiet", "origin", &to]) {
                    let late = [
                        "fetch first",
                        "non-fast-forward",
                        "cannot lock ref",
                        "failed to update ref",
                        "incorrect old value",
                    ];
                    if late.iter().any(|w| e.contains(w))
                        && self.fetch(limit).is_ok_and(|w| w.is_none())
                    {
                        continue;
                    }
                    let _ = writeln!(
                        out,
                        "Saved on this machine only, because the server refused it or did not answer: {}. The next undercar sync or session shares it, unless there are unsaved edits then",
                        Failed(e).reason()
                    );
                    return Ok(false);
                }
            }
            git.run(&["update-ref", FREE, &commit])?;
            self.show(&commit)?;
            let what = report::count(mine.len().max(1), "note");
            let place = if shared {
                "for everyone"
            } else {
                "here, because this repository has no origin"
            };
            let _ = writeln!(out, "saved {what} {place}, at {}", &commit[..7]);
            return Ok(true);
        }
        let _ = writeln!(
            out,
            "Saved on this machine only, because others kept saving at the same time. Run undercar save again"
        );
        Ok(false)
    }

    /// Shares notes that were saved while the server did not answer. Nobody asked for it at this
    /// moment, so whatever needs a choice is left to `save`. Returns why they stay here.
    fn deliver(&self, head: &str, target: &str, limit: Duration) -> Result<Option<String>> {
        let git = self.git();
        let ask = |why: &str| Ok(Some(format!("{why}. Run undercar save")));
        if !self.changed()?.is_empty() {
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
                git.commit(&tree, &[target], &self.messages(head, target)?)?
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
            if let Some(what) = secret(&String::from_utf8_lossy(&text)) {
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
    fn join(&self, head: &str, target: &str) -> Result<std::result::Result<String, Vec<String>>> {
        let git = self.git();
        let (tree, both) = self.merged(head, target)?;
        if both.is_empty() {
            let messages = self.messages(head, target)?;
            return Ok(Ok(git.commit(&tree, &[target], &messages)?));
        }
        self.show(target)?;
        git.run(&["restore", "--source", &tree, "--worktree", "--", "."])?;
        Ok(Err(both))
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

    /// Puts changed rules on a branch of their own. Only a merged pull request makes them count.
    fn propose(&self, paths: &[String], why: &str, out: &mut String) -> Result<bool> {
        let git = self.git();
        let base = git.id(RULES);
        let accepted = self.rules()?;
        let was = self.earlier()?;
        let left = self.left(paths, &accepted)?;
        let tree = git.build(base.as_deref(), |git| {
            for path in paths {
                git.run(&["add", "--force", "--", path])?;
            }
            // A moved rule leaves its old name.
            for old in accepted.keys().filter(|p| self.read(p).is_none()) {
                let moved = Code::of_file(old).is_some_and(|c| was.contains(&c.to_string()));
                if moved || left.contains(old) {
                    git.run(&["rm", "--cached", "--quiet", "--", old])?;
                }
            }
            Ok(())
        })?;
        let mine = self
            .code()
            .run(&["for-each-ref", "--format=%(refname)", MINE])?;
        let mine = mine.lines().next().map(str::to_owned);
        let tip = mine.as_ref().and_then(|m| self.code().id(m));
        // Once a proposal is merged, the next one starts anew.
        let tip = tip.filter(|t| base.as_ref().is_none_or(|b| !git.has(t, b)));
        let merged = |t: &String| {
            git.run(&["rev-parse", &format!("{t}^{{tree}}")]).ok()
                == base
                    .as_ref()
                    .and_then(|b| git.run(&["rev-parse", &format!("{b}^{{tree}}")]).ok())
        };
        let tip = tip.filter(|t| !merged(t));
        let branch = match (&tip, &mine) {
            (Some(_), Some(mine)) => mine[MINE.len()..].to_owned(),
            _ => {
                let id = uuid::Uuid::now_v7().simple().to_string();
                let code = paths.first().and_then(|p| Code::of_file(p));
                let folder = paths.first().and_then(|p| p.split_once('/'));
                let folder = folder.map_or("templates", |(folder, _)| folder);
                let code = code.map_or(folder.to_owned(), |c| c.to_string());
                format!("change/{code}-{}", &id[id.len() - 6..])
            }
        };
        let to = format!("{}/{branch}", self.prefix);
        let how = match crate::connect::web(self.root) {
            Some(place) => format!(
                "Open a pull request: {place}/compare/{}/rules...{to}?expand=1",
                self.prefix
            ),
            None => format!("It is on {to} and a person agrees to it with undercar approve"),
        };
        let tree_of = |t: &String| git.run(&["rev-parse", &format!("{t}^{{tree}}")]).ok();
        if tip.as_ref().and_then(tree_of).as_ref() != Some(&tree) {
            if !self.send {
                // Not even a branch, or a later save would take it for one that was sent.
                let _ = writeln!(out, "The changed rules stay {KEPT}");
                return Ok(true);
            }
            let parents = match (&tip, &base) {
                (Some(t), Some(b)) if !git.has(b, t) => vec![t.as_str(), b.as_str()],
                (Some(t), _) => vec![t.as_str()],
                (None, Some(b)) => vec![b.as_str()],
                (None, None) => vec![],
            };
            let commit = git.commit(&tree, &parents, why)?;
            if self.code().run(&["config", "remote.origin.url"]).is_ok()
                && let Err(e) = git.run(&[
                    "push",
                    "--quiet",
                    "origin",
                    &format!("{commit}:refs/heads/{to}"),
                ])
            {
                let e: Box<dyn std::error::Error> = e.into();
                let _ = writeln!(
                    out,
                    "The changed rules are only on this machine, because the server refused them: {e}"
                );
                return Ok(false);
            }
            if let Some(old) = &mine {
                self.code().run(&["update-ref", "-d", old])?;
            }
            self.code()
                .run(&["update-ref", &format!("{MINE}{branch}"), &commit])?;
            // Without a server, this is where other folders of this repository find it.
            self.code().run(&[
                "update-ref",
                &format!("{WAITING}{}", &branch["change/".len()..]),
                &commit,
            ])?;
        }
        let _ = writeln!(
            out,
            "{} a person's yes: {}. Until then other agents keep the approved version. {how}",
            if paths.len() == 1 {
                "1 rule needs"
            } else {
                "These rules need"
            },
            paths.join(", ")
        );
        Ok(true)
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
        if let Some(place) = crate::connect::web(self.root) {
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
        let commit = git.commit(&tree, &[&base, &change.commit], "Approve a changed rule")?;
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
    if let Some(why) = trouble_file(root).and_then(|f| fs::read_to_string(f).ok()) {
        let why = why.lines().next().unwrap_or_default();
        out.push((
            false,
            format!("newest notes, because the last fetch failed: {why}. When the server can be reached, run undercar sync"),
        ));
    }
    let own = notes.unsaved().unwrap_or_default();
    if let Err(e) = sync::mode(root, Some(config), "notes") {
        out.push((false, format!("sending notes, because {e}")));
    }
    let kept = git.run(&["for-each-ref", "--format=%(refname)", UNSAVED]);
    for name in kept
        .iter()
        .flat_map(|l| l.lines())
        .filter(|n| !n.starts_with(&own))
    {
        out.push((true, format!("edits from another folder that were never saved: git show {name}. To forget them: git update-ref -d {name}")));
    }
    if there {
        let changed = notes.changed().map_or(0, |c| c.len());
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
