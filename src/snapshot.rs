//! Reads a repository through `gix`: the checkout as the agent sees it, or one commit.
use crate::{
    Result,
    codes::Config,
    connect,
    header::Header,
    links::{Pinned, Source},
    share, sync,
};
use gix::{
    objs::tree::EntryKind,
    status::{Item, UntrackedFiles, index_worktree::iter::Summary, tree_index::TrackRenames},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    rc::Rc,
};

/// Larger files are data, and would crowd out everything else.
const MAX_BYTES: usize = 1 << 20;

pub struct File {
    /// `Err` says why the content was not read. The file still exists as a link target.
    pub text: std::result::Result<Rc<str>, &'static str>,
    pub uncommitted: bool,
}

pub struct Snapshot {
    repo: gix::Repository,
    /// `owner/repository`, as pinned links name it.
    pub name: String,
    pub commit: gix::ObjectId,
    pub worktree: bool,
    /// Paths that exist, in a fixed order.
    pub files: BTreeMap<String, File>,
    /// Changed or new files, deleted ones included.
    pub uncommitted: usize,
    /// New files left out because their names suggest a secret.
    pub withheld: Vec<String>,
    /// `None` without `.undercar.toml`. Links work without it, names do not.
    pub config: Option<Config>,
    /// Connected repositories. Links are followed into them.
    pub others: Vec<Rc<Snapshot>>,
    /// What every answer says about connected repositories.
    pub notices: Vec<String>,
    /// What people wrote on GitHub about this repository, if a person connected it.
    pub github: Option<crate::github::Pages>,
    /// Where the notes come from, if they have branches of their own.
    pub notes: Option<Notes>,
    /// What agents said about notes, guides and skills, the oldest first. They are not in `files`.
    pub marks: Vec<crate::marks::Mark>,
    /// Texts of notes that wait for code. They are not in `files`.
    pub later: Vec<crate::branch::Later>,
    pinned: RefCell<HashMap<(String, String), Pinned>>,
}

/// The commits of the notes' own branches.
#[derive(Default)]
pub struct Notes {
    pub free: Option<gix::ObjectId>,
    /// Holds exactly the rules that a person approved.
    pub rules: Option<gix::ObjectId>,
    /// Rules whose text is not approved. The flag says whether an approved version exists.
    pub proposed: BTreeMap<String, bool>,
}

pub(crate) fn open(folder: &Path) -> Result<gix::Repository> {
    open_with(folder, gix::open::Permissions::default())
}

/// Reads the repository at the folder, also inside a Git hook, whose variables name another one.
pub(crate) fn open_here(folder: &Path) -> Result<gix::Repository> {
    let mut may = gix::open::Permissions::default();
    may.env.git_prefix = gix::sec::Permission::Deny;
    may.env.objects = gix::sec::Permission::Deny;
    open_with(folder, may)
}

fn open_with(folder: &Path, may: gix::open::Permissions) -> Result<gix::Repository> {
    let open = |options: gix::open::Options, _| {
        let options = options.permissions(may);
        options.config_overrides(["core.useReplaceRefs=false"])
    };
    let repo = gix::ThreadSafeRepository::discover_opts(folder, Default::default(), open)?;
    Ok(repo.to_thread_local())
}

fn read(bytes: &[u8]) -> std::result::Result<Rc<str>, &'static str> {
    if bytes.iter().take(8000).any(|b| *b == 0) {
        return Err("binary");
    }
    if bytes.len() > MAX_BYTES {
        return Err("larger than 1 MiB");
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "not UTF-8")?;
    Ok(text.into())
}

/// The top folder of the checkout, also when its config cannot be read.
pub fn root(folder: &Path) -> Result<PathBuf> {
    let repo = open(folder)?;
    let root = repo.workdir();
    let root = root.ok_or("expected a checkout, not a bare repository")?;
    Ok(std::fs::canonicalize(root)?)
}

/// A Git setting of this machine, from the clone or from the person.
pub fn setting(root: &Path, key: &str) -> Result<Option<String>> {
    let value = open(root)?.config_snapshot().string(key);
    Ok(value.map(|v| v.to_string()))
}

/// The names of all Git settings of this machine in a section, such as `sync.logs`.
pub fn settings(root: &Path, section: &str) -> Result<Vec<String>> {
    let repo = open(root)?;
    let config = repo.config_snapshot();
    let mut all = Vec::new();
    for part in config.sections_by_name(section).into_iter().flatten() {
        let inside = part.header().subsection_name();
        let inside = inside.map(|n| format!("{n}.")).unwrap_or_default();
        all.extend(part.value_names().map(|n| format!("{inside}{n}")));
    }
    Ok(all)
}

/// The top folder, name and commit of a checkout, without reading its files.
pub struct Here {
    pub root: PathBuf,
    pub name: String,
    pub commit: String,
    /// Where logs are collected, if a person agreed to that place here and nothing
    /// keeps logs on this machine.
    pub share: Option<String>,
}

pub fn here(folder: &Path) -> Result<Here> {
    let repo = open(folder)?;
    let root = repo.workdir();
    let root = root.ok_or("expected a checkout, not a bare repository")?;
    let root = std::fs::canonicalize(root)?;
    let config = std::fs::read_to_string(root.join(".undercar.toml")).ok();
    let config = config.and_then(|raw| Config::parse(&raw).ok());
    let folder = root.file_name().map(|n| n.to_string_lossy().into_owned());
    let send = sync::mode(&root, config.as_ref(), "logs").is_ok_and(|m| m == sync::Mode::Both);
    let (name, share) = config.map(|c| (c.name, c.share)).unzip();
    let name = name.or_else(|| remote_name(&repo));
    Ok(Here {
        // A repository can only suggest a place, because it may belong to a stranger.
        share: share.flatten().filter(|place| {
            let agreed = repo.config_snapshot().string(share::AGREED);
            send && agreed.is_some_and(|a| **a == *connect::shown(&root, place, true).as_bytes())
        }),
        name: name.or(folder).unwrap_or_default(),
        commit: repo.head_id().map(|c| c.to_string()).unwrap_or_default(),
        root,
    })
}

/// A new file that Git does not ignore yet can still hold a secret.
fn looks_secret(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let ends = [".pem", ".key", ".p12", ".pfx", ".keystore", ".jks"];
    name.starts_with(".env")
        || name.starts_with("id_rsa")
        || name.starts_with("id_ed25519")
        || name.starts_with("credentials")
        || name.starts_with("secrets")
        || matches!(name.as_str(), ".netrc" | ".npmrc" | ".pypirc")
        || ends.iter().any(|e| name.ends_with(e))
}

/// `git@host:owner/repository.git` and URLs end in the same two parts.
fn remote_name(repo: &gix::Repository) -> Option<String> {
    let url = repo
        .config_snapshot()
        .string("remote.origin.url")?
        .to_string();
    let url = url
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .to_owned();
    let mut parts = url.rsplit(['/', ':']);
    let (name, owner) = (parts.next()?, parts.next()?);
    (!name.is_empty() && !owner.is_empty()).then(|| format!("{owner}/{name}"))
}

/// The host and path of a Git address, as in `github.com/acme/shop`, however it is written. It
/// leaves out who signs in and with what. `None` for a folder and for what is no address.
pub(crate) fn address(url: &gix::Url) -> Option<String> {
    let path = url.path.to_string();
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let host = url.host().filter(|h| !h.is_empty() && !path.is_empty())?;
    Some(format!("{host}/{path}").to_lowercase())
}

/// The address that a checkout came from. The person's own Git settings say it, also with
/// `insteadOf`. A repository can call itself anything in its files.
pub(crate) fn origin(folder: &Path) -> Option<String> {
    let repo = open(folder).ok()?;
    let origin = repo.try_find_remote("origin")?.ok()?;
    address(origin.url(gix::remote::Direction::Fetch)?)
}

impl Snapshot {
    /// The current checkout, with uncommitted and new files.
    pub fn worktree() -> Result<Self> {
        Self::worktree_in(Path::new("."))
    }

    pub fn worktree_in(folder: &Path) -> Result<Self> {
        Self::worktree_of(open(folder)?)
    }

    /// The checkout in exactly this folder. A Git hook names its own repository in variables,
    /// which count everywhere else.
    pub fn worktree_at(folder: &Path) -> Result<Self> {
        let options = gix::open::Options::isolated();
        let options = options.config_overrides(["core.useReplaceRefs=false"]);
        let files = Self::worktree_of(gix::open_opts(folder, options)?)?;
        match std::fs::canonicalize(files.root())? == std::fs::canonicalize(folder)? {
            true => Ok(files),
            false => Err("the copy leads to another folder".into()),
        }
    }

    fn worktree_of(repo: gix::Repository) -> Result<Self> {
        let root = repo
            .workdir()
            .ok_or("expected a checkout, not a bare repository")?;
        let root = root.to_owned();
        let commit = repo.head_id()?.detach();
        let (files, uncommitted, withheld) = on_disk(&repo, &root, commit)?;
        Self::new(repo, commit, true, files, uncommitted, withheld)
    }

    /// Puts the notes from their own branches where the notes folder is.
    fn add_notes(&mut self) -> Result<()> {
        let Some(config) = self.config.clone().filter(|c| c.branch.is_some()) else {
            return Ok(());
        };
        let prefix = config.branch.as_deref().unwrap_or_default();
        let inside = format!("{}/", config.notes);
        self.files
            .retain(|p, _| *p != config.notes && !p.starts_with(&inside));
        // Whichever is newer, what Undercar fetched or what a person did.
        let find = |own: &str, name: &str| {
            let get = |r: &str| Some(self.repo.rev_parse_single(r).ok()?.detach());
            let theirs = get(&format!("refs/remotes/origin/{prefix}/{name}"));
            match (get(own), theirs) {
                (Some(own), Some(theirs)) => {
                    let base = self.repo.merge_base(own, theirs).ok()?.map(|b| b.detach());
                    Some(if base == Some(own) { theirs } else { own })
                }
                (own, theirs) => own.or(theirs),
            }
        };
        let mut notes = Notes {
            free: find(crate::branch::FREE, "notes"),
            rules: find(crate::branch::RULES, "rules"),
            proposed: BTreeMap::new(),
        };
        let folder = self.root().join(&config.notes);
        let there = self.worktree && crate::branch::mounted(self.root(), &config);
        let mut free = match (there, notes.free) {
            (true, _) => {
                let repo = open(&folder)?;
                let commit = repo.head_id()?.detach();
                notes.free = Some(commit);
                let (files, _, withheld) = on_disk(&repo, &folder, commit)?;
                self.withheld.extend(withheld);
                files
            }
            (_, Some(commit)) => committed(&self.repo, commit)?,
            _ => {
                self.notices.push(format!(
                    "WARNING: the notes of this repository are not here, so its rules are unknown. Run undercar sync. They are on the branches {prefix}/notes and {prefix}/rules"
                ));
                self.notes = Some(notes);
                return Ok(());
            }
        };
        // Generated for each checkout, because its topics belong to the code.
        let list = File {
            text: Ok(config.list().into()),
            uncommitted: false,
        };
        free.insert("CODES.md".into(), list);
        let accepted = match notes.rules {
            Some(commit) => committed(&self.repo, commit)?,
            None => BTreeMap::new(),
        };
        let rules: Vec<_> = free
            .keys()
            .filter(|p| config.needs_yes(p))
            .cloned()
            .collect();
        for path in rules {
            let mine = &free[&path];
            let approved = accepted.get(&path).map(|f| &f.text);
            let old = |text: &str| self.was_in(notes.rules, &path, text);
            let keep = match &mine.text {
                text if Some(text) == approved => false,
                // Someone put it on the wrong branch, which needs no approval.
                _ if !mine.uncommitted && approved.is_some() => false,
                Ok(text) => !old(text),
                Err(_) => true,
            };
            if keep {
                notes
                    .proposed
                    .insert(format!("{inside}{path}"), approved.is_some());
            } else {
                free.remove(&path);
            }
        }
        // A rule with a new name replaces the approved one, although a person has to agree first.
        let id = |f: &File| Some(Header::parse(f.text.as_deref().ok()?).ok()?.0.id);
        // One that is already on the branch of the free notes hides nothing, because nobody agreed.
        let new = notes.proposed.iter().filter(|(_, approved)| !**approved);
        let new = new.filter_map(|(p, _)| {
            let file = free.get(p.strip_prefix(&inside)?)?;
            Some((id(file).filter(|_| file.uncommitted)?, p))
        });
        let new: BTreeMap<_, _> = new.map(|(id, p)| (id, p.clone())).collect();
        for (path, file) in accepted {
            let renamed = (!new.is_empty()).then(|| new.get(&id(&file)?)).flatten();
            match renamed {
                Some(now) if !free.contains_key(&path) => {
                    notes.proposed.insert(now.clone(), true);
                }
                _ => drop(free.entry(path).or_insert(file)),
            }
        }
        self.uncommitted += free.values().filter(|f| f.uncommitted).count();
        let all = free.into_iter().map(|(p, f)| (format!("{inside}{p}"), f));
        self.files.extend(all);
        self.notes = Some(notes);
        Ok(())
    }

    /// Whether any version of a branch held exactly this text.
    fn was_in(&self, tip: Option<gix::ObjectId>, path: &str, text: &str) -> bool {
        let walk = tip.and_then(|tip| self.repo.rev_walk([tip]).all().ok());
        walk.into_iter().flatten().flatten().any(|c| {
            matches!(self.read_pinned(&c.id.to_string(), path), Some(Pinned::Text(t)) if &*t == text)
        })
    }

    /// The commit that a path belongs to, and its path there.
    pub(crate) fn home_of<'p>(&self, path: &'p str) -> (gix::ObjectId, &'p str) {
        let inside = self.config.as_ref().and_then(|c| c.on_branch(path));
        let found = inside.zip(self.notes.as_ref()).and_then(|(inside, notes)| {
            let rule = self.config.as_ref().is_some_and(|c| c.needs_yes(inside));
            let commit = if rule { notes.rules } else { notes.free };
            Some((commit?, inside))
        });
        found.unwrap_or((self.commit, path))
    }

    /// The files as they were at a commit, tag or branch.
    pub fn at(revision: &str) -> Result<Self> {
        Self::at_in(Path::new("."), revision)
    }

    pub fn at_in(folder: &Path, revision: &str) -> Result<Self> {
        let repo = open(folder)?;
        let commit = repo
            .rev_parse_single(revision)
            .and_then(|id| Ok(id.object()?.peel_to_commit()?.id))
            .map_err(|_| format!("no commit {revision:?} in this repository"))?;
        let files = committed(&repo, commit)?;
        Self::new(repo, commit, false, files, 0, Vec::new())
    }

    fn new(
        repo: gix::Repository,
        commit: gix::ObjectId,
        worktree: bool,
        files: BTreeMap<String, File>,
        uncommitted: usize,
        withheld: Vec<String>,
    ) -> Result<Self> {
        let config = match files.get(".undercar.toml").map(|f| &f.text) {
            Some(Ok(raw)) => Some(Config::parse(raw)),
            // Settings that cannot be read are not the same as none, which would switch off every
            // rule. A link is followed as the hook does it. An old commit cannot be repaired.
            Some(Err(why)) if worktree => {
                let linked = repo.workdir().filter(|_| *why == "symbolic link");
                let raw = linked.map(|root| std::fs::read_to_string(root.join(".undercar.toml")));
                Some(match raw {
                    Some(raw) => raw.map_err(Into::into).and_then(|raw| Config::parse(&raw)),
                    None => Err((*why).into()),
                })
            }
            _ => None,
        };
        let config = config.transpose().map_err(|e| match worktree {
            true => format!("cannot read .undercar.toml: {e}"),
            false => format!("cannot read .undercar.toml at commit {commit}: {e}"),
        })?;
        let folder = repo.workdir().unwrap_or(repo.git_dir());
        let folder = std::fs::canonicalize(folder)?;
        let folder = folder.file_name().map(|n| n.to_string_lossy().into_owned());
        let name = config.as_ref().map(|c| c.name.clone());
        let name = name.or_else(|| remote_name(&repo)).or(folder);
        let mut out = Self {
            name: name.unwrap_or_default(),
            repo,
            commit,
            worktree,
            files,
            uncommitted,
            withheld,
            config,
            others: Vec::new(),
            notices: Vec::new(),
            github: None,
            notes: None,
            marks: Vec::new(),
            later: Vec::new(),
            pinned: RefCell::default(),
        };
        out.add_notes()?;
        if let Some(config) = &out.config {
            let (marks, bad) = crate::marks::take(&mut out.files, &config.notes);
            out.marks = marks;
            let branch = || {
                let head = out.repo.head_name().ok()??;
                Some(head.shorten().to_string())
            };
            let (later, lost) = crate::branch::take(&mut out.files, &config.notes, branch);
            out.later = later;
            for (bad, place) in [(bad, "marks"), (lost, "waiting")] {
                if bad > 0 {
                    let what = crate::report::count(bad, "file");
                    let place = format!("{}/{place}/", config.notes);
                    out.notices
                        .push(format!("{what} in {place} cannot be read"));
                }
            }
        }
        Ok(out)
    }

    /// Whether the notes have branches of their own and one of the two is not here, so nobody knows the rules.
    pub fn lacks_notes(&self) -> bool {
        self.notes
            .as_ref()
            .is_some_and(|n| n.free.is_none() || n.rules.is_none())
    }

    pub fn root(&self) -> &Path {
        self.repo.workdir().unwrap_or(self.repo.git_dir())
    }

    pub(crate) fn repository(&self) -> &gix::Repository {
        &self.repo
    }

    /// The folder that holds the history. All worktrees of one clone share it.
    pub fn git_folder(&self) -> Result<PathBuf> {
        Ok(std::fs::canonicalize(self.repo.common_dir())?)
    }

    pub fn has_origin(&self) -> bool {
        let config = self.repo.config_snapshot();
        config.string("remote.origin.url").is_some()
    }

    /// The address where issues are kept. In a fork that is the original.
    pub fn address(&self) -> Option<String> {
        let config = self.repo.config_snapshot();
        let of = |name: &str| config.string(&format!("remote.{name}.url"));
        Some(of("upstream").or_else(|| of("origin"))?.to_string())
    }

    /// The page of this repository on GitHub, if its clone came from there.
    pub fn page(&self) -> Option<String> {
        let url = self
            .repo
            .config_snapshot()
            .string("remote.origin.url")?
            .to_string();
        let (before, rest) = url.split_once("github.com")?;
        // Not `mygithub.com`, and not a folder that is called so.
        let here = before.is_empty() || before.ends_with("//") || before.ends_with('@');
        (here && rest.starts_with([':', '/']))
            .then(|| remote_name(&self.repo))
            .flatten()
            .map(|name| format!("https://github.com/{name}"))
    }

    /// The short commit of the main branch at the last fetch.
    pub fn main(&self) -> Option<String> {
        let id = self.main_id()?.to_string();
        Some(id[..7].to_owned())
    }

    fn main_id(&self) -> Option<gix::Id<'_>> {
        let names = ["origin/HEAD", "origin/main", "origin/master"];
        let mut names = names.iter();
        names.find_map(|r| self.repo.rev_parse_single(*r).ok())
    }

    /// Where this work began: the last commit shared with a revision, or with the main branch.
    pub fn base(&self, revision: Option<&str>) -> Result<String> {
        let other = match revision {
            Some(name) => self.repo.rev_parse_single(name).ok(),
            None => self.main_id(),
        };
        let other = other.ok_or_else(|| match revision {
            Some(name) => format!("no commit {name:?} in this repository"),
            None => "no main branch was fetched here. Name a commit with --since".to_owned(),
        })?;
        let base = self.repo.merge_base(self.commit, other);
        let base = base.ok().flatten();
        Ok(base.ok_or("the two versions share no commit")?.to_string())
    }

    /// Whether the commit holds this path, whatever the checkout has there.
    pub fn committed(&self, path: &str) -> bool {
        !matches!(
            self.read_pinned(&self.commit.to_string(), path),
            None | Some(Pinned::NoFile)
        )
    }

    fn version(&self, commit: &gix::ObjectId, path: &str) -> Option<gix::ObjectId> {
        let tree = self.repo.find_object(*commit).ok()?.peel_to_tree().ok()?;
        Some(tree.lookup_entry_by_path(path).ok()??.object_id())
    }

    /// Whether a file whose content was not read is the same in another version.
    pub fn same(&self, other: &Self, path: &str) -> bool {
        let loose = |files: &Self| files.files.get(path).is_some_and(|f| f.uncommitted);
        let config = self.config.as_ref();
        // Notes on their own branches are in none of these commits.
        config.and_then(|c| c.on_branch(path)).is_some()
            || !loose(self)
                && !loose(other)
                && self.version(&self.commit, path) == self.version(&other.commit, path)
    }

    /// Whether the work at `seen` had changed this file since it left the history of `base`.
    pub fn had_changed(&self, path: &str, seen: &Self, base: &Self) -> bool {
        let start = self.repo.merge_base(seen.commit, base.commit);
        let start = start.ok().flatten().map(|id| id.detach());
        start.is_some_and(|id| self.version(&id, path) != self.version(&seen.commit, path))
    }

    /// Parts these files: those that a commit after `seen` changed, or that no commit holds yet,
    /// and those that are different only because a merge combined two versions. The history of
    /// `base` does not count.
    pub fn edited_since(
        &self,
        paths: Vec<String>,
        seen: &Self,
        base: &Self,
    ) -> (Vec<String>, Vec<String>) {
        let walk = self.repo.rev_walk([self.commit]);
        let Ok(walk) = walk.with_hidden([seen.commit, base.commit]).all() else {
            return (paths, Vec::new());
        };
        let mut commits = Vec::new();
        for commit in walk {
            // Without the whole history every file counts.
            let Ok(commit) = commit else {
                return (paths, Vec::new());
            };
            let parents: Vec<_> = commit.parent_ids().map(|p| p.detach()).collect();
            if parents.len() < 2 {
                commits.push((commit.id, parents));
            }
        }
        paths.into_iter().partition(|path| {
            let loose = self.files.get(path).is_some_and(|f| f.uncommitted);
            let gone = !self.files.contains_key(path) && self.committed(path);
            loose
                || gone
                || commits.iter().any(|(commit, parents)| {
                    let here = self.version(commit, path);
                    parents.iter().all(|p| self.version(p, path) != here)
                })
        })
    }

    fn read_pinned(&self, commit: &str, path: &str) -> Option<Pinned> {
        let id = gix::ObjectId::from_hex(commit.as_bytes()).ok()?;
        let tree = self
            .repo
            .find_object(id)
            .ok()?
            .try_into_commit()
            .ok()?
            .tree()
            .ok()?;
        let mut entry = tree.lookup_entry_by_path(path).ok()?;
        // A commit of the notes' own branch has no folder around them.
        if let (None, Some(inside)) = (&entry, self.config.as_ref().and_then(|c| c.on_branch(path)))
        {
            entry = tree.lookup_entry_by_path(inside).ok()?;
        }
        let Some(entry) = entry else {
            return Some(Pinned::NoFile);
        };
        let bytes = entry.object().ok()?;
        Some(match std::str::from_utf8(&bytes.data) {
            Ok(text) if entry.mode().is_blob() => Pinned::Text(text.into()),
            _ => Pinned::NoFile,
        })
    }

    /// A commit for a new citation. One that is already on the main branch survives a squash
    /// merge, so it comes before `HEAD`. Returns `None` if neither holds the text there.
    pub fn commit_with(&self, path: &str, lines: (usize, usize), text: &[&str]) -> Option<String> {
        let head = self.repo.head_id().ok()?.detach();
        let shared = self
            .main_id()
            .and_then(|m| self.repo.merge_base(head, m).ok()?);
        let commits = shared.map(|id| id.detach()).into_iter().chain([head]);
        commits.map(|id| id.to_string()).find(|id| {
            matches!(self.pinned(id, path), Pinned::Text(t)
                if t.lines().skip(lines.0 - 1).take(lines.1 + 1 - lines.0).eq(text.iter().copied()))
        })
    }

    /// Which version of the files this is.
    pub fn state(&self) -> String {
        let commit = &self.commit.to_string()[..7];
        let state = match self.uncommitted {
            _ if !self.worktree => "as committed".to_owned(),
            0 => "no uncommitted changes".to_owned(),
            1 => "1 uncommitted file".to_owned(),
            n => format!("{n} uncommitted files"),
        };
        let mut out = format!("{} @ {commit}, {state}", self.name);
        if let Some(notes) = &self.notes {
            for (name, id) in [("notes", notes.free), ("rules", notes.rules)] {
                if let Some(id) = id {
                    out += &format!(", {name} @ {}", &id.to_string()[..7]);
                }
            }
        }
        out
    }

    /// The first lines of every answer: which files it is about, and how many were read.
    pub fn headline(&self) -> String {
        let read = self.files.values().filter(|f| f.text.is_ok()).count();
        let all = self.files.len();
        let mut out = format!("{}, {read} of {all} files read", self.state());
        let mut skipped = BTreeMap::new();
        for why in self.files.values().filter_map(|f| f.text.as_ref().err()) {
            *skipped.entry(*why).or_insert(0) += 1;
        }
        if !self.withheld.is_empty() {
            skipped.insert("new and named like a secret", self.withheld.len());
        }
        if !skipped.is_empty() {
            let list: Vec<_> = skipped
                .iter()
                .map(|(why, n)| format!("{n} {why}"))
                .collect();
            out += &format!("\nnot read: {}", list.join(", "));
        }
        for notice in &self.notices {
            out += &format!("\n{notice}");
        }
        out
    }
}

impl Source for Snapshot {
    fn name(&self) -> &str {
        &self.name
    }

    fn texts(&self) -> Box<dyn Iterator<Item = (&str, &str)> + '_> {
        let config = self.config.as_ref();
        let template = move |p: &str| config.is_some_and(|c| c.is_template(p));
        let files = self.files.iter().filter(move |(p, _)| !template(p));
        Box::new(files.filter_map(|(p, f)| Some((p.as_str(), f.text.as_deref().ok()?))))
    }

    fn others(&self) -> Vec<&Self> {
        self.others.iter().map(Rc::as_ref).collect()
    }

    fn text(&self, path: &str) -> Option<&str> {
        self.files.get(path)?.text.as_deref().ok()
    }

    fn exists(&self, path: &str) -> bool {
        let inside = format!("{path}/");
        path.is_empty()
            || self.files.contains_key(path)
            || self
                .files
                .range(inside.clone()..)
                .next()
                .is_some_and(|(p, _)| p.starts_with(&inside))
    }

    /// The text a pinned link points to. Never fetches.
    fn pinned(&self, commit: &str, path: &str) -> Pinned {
        let key = (commit.to_owned(), path.to_owned());
        if let Some(found) = self.pinned.borrow().get(&key) {
            return found.clone();
        }
        let found = self
            .read_pinned(commit, path)
            .unwrap_or(Pinned::Unavailable);
        self.pinned.borrow_mut().insert(key, found.clone());
        found
    }
}

fn committed(repo: &gix::Repository, commit: gix::ObjectId) -> Result<BTreeMap<String, File>> {
    let tree = repo.find_object(commit)?.try_into_commit()?.tree()?;
    let mut files = BTreeMap::new();
    for entry in tree.traverse().breadthfirst.files()? {
        let text = match entry.mode.kind() {
            EntryKind::Blob | EntryKind::BlobExecutable => read(&repo.find_object(entry.oid)?.data),
            EntryKind::Link => Err("symbolic link"),
            EntryKind::Commit => Err("another repository"),
            EntryKind::Tree => continue,
        };
        let uncommitted = false;
        files.insert(entry.filepath.to_string(), File { text, uncommitted });
    }
    Ok(files)
}

/// The files of a working tree, how many of them differ from its commit, and how many new ones
/// were left out.
fn on_disk(
    repo: &gix::Repository,
    root: &Path,
    commit: gix::ObjectId,
) -> Result<(BTreeMap<String, File>, usize, Vec<String>)> {
    let mut files = committed(repo, commit)?;
    let status = repo
        .status(gix::progress::Discard)?
        .untracked_files(UntrackedFiles::Files)
        .index_worktree_rewrites(None)
        .tree_index_track_renames(TrackRenames::Disabled);
    let (mut uncommitted, mut withheld) = (std::collections::BTreeSet::new(), Vec::new());
    for item in status.into_iter(None)? {
        let (path, new) = match item? {
            Item::TreeIndex(change) => (change.location().to_string(), false),
            Item::IndexWorktree(item) => {
                let Some(summary) = item.summary() else {
                    continue;
                };
                (item.rela_path().to_string(), summary == Summary::Added)
            }
        };
        if new && !files.contains_key(&path) && looks_secret(&path) {
            withheld.push(path);
            continue;
        }
        let on_disk = root.join(&path);
        match std::fs::symlink_metadata(&on_disk) {
            // A directory here is another repository.
            Ok(meta) => {
                let text = if meta.is_symlink() {
                    Err("symbolic link")
                } else if meta.is_dir() {
                    Err("another repository")
                } else if meta.len() > MAX_BYTES as u64 {
                    Err("larger than 1 MiB")
                } else {
                    read(&std::fs::read(&on_disk)?)
                };
                let uncommitted = true;
                files.insert(path.clone(), File { text, uncommitted });
            }
            // A folder above it can be a file now.
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                files.remove(&path);
            }
            Err(e) => return Err(format!("cannot read {path}: {e}").into()),
        }
        uncommitted.insert(path);
    }
    Ok((files, uncommitted.len(), withheld))
}
