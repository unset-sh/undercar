//! Which other repositories an agent may read from here, and how fresh their copies are.
//! The note UN-00-04-00-220-001 lists every part of Undercar that uses the network.
use crate::{Result, github::Pages, snapshot::Snapshot};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

/// One repository on this machine.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Place {
    /// Undercar made this copy. It has no files, only commits.
    copy: bool,
    /// Seconds since 1970 of the last fetch that worked, and of the last one that failed.
    synced: Option<u64>,
    failed: Option<u64>,
}

/// The list on this machine. It decides what agents may read, so it never goes into Git.
/// Repositories are told apart by their Git folder, which worktrees share. A name would not do:
/// it comes from a file in the repository, and any repository could claim it.
#[derive(Default, Serialize, Deserialize)]
struct Connections {
    /// For each Git folder, the names and paths it may read.
    connected: BTreeMap<PathBuf, BTreeMap<String, PathBuf>>,
    places: BTreeMap<PathBuf, Place>,
    /// For each Git folder, the place on GitHub whose issues and pull requests it may read.
    #[serde(default)]
    github: BTreeMap<PathBuf, String>,
}

/// What `connect` calls the issues and pull requests of this repository itself.
const GITHUB: &str = "github";

pub(crate) fn home() -> Result<PathBuf> {
    let set = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty());
    if let Some(own) = set("UNDERCAR_HOME") {
        return Ok(own.into());
    }
    let data = set("XDG_DATA_HOME").map(PathBuf::from);
    let data = data.or_else(|| Some(std::env::home_dir()?.join(".local/share")));
    let data = data.ok_or("cannot find a home folder. Set UNDERCAR_HOME")?;
    Ok(data.join("undercar"))
}

impl Connections {
    fn read() -> Result<Self> {
        let path = home()?.join("connections.json");
        match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw)
                .map_err(|e| format!("cannot read {}: {e}", path.display()).into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("cannot read {}: {e}", path.display()).into()),
        }
    }

    /// Changes the list while no other Undercar does, and replaces the file in one step.
    fn change<T>(edit: impl FnOnce(&mut Self) -> T) -> Result<T> {
        let home = home()?;
        fs::create_dir_all(&home)?;
        let lock = fs::File::create(home.join("connections.lock"))?;
        lock.lock()?;
        let mut all = Self::read()?;
        let out = edit(&mut all);
        let new = tempfile::NamedTempFile::new_in(&home)?;
        serde_json::to_writer_pretty(&new, &all)?;
        new.persist(home.join("connections.json"))?;
        Ok(out)
    }

    fn of(&self, here: &Snapshot) -> Result<Vec<(String, PathBuf, Place)>> {
        let mine = self.connected.get(&here.git_folder()?);
        let place = |path: &PathBuf| self.places.get(path).cloned().unwrap_or_default();
        let all = mine.into_iter().flatten();
        Ok(all.map(|(n, p)| (n.clone(), p.clone(), place(p))).collect())
    }
}

pub(crate) fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_secs())
}

pub(crate) fn ago(then: u64) -> String {
    let minutes = now().saturating_sub(then) / 60;
    match minutes {
        0 => "less than a minute ago".to_owned(),
        1..120 => format!("{minutes} min ago"),
        120..2880 => format!("{} hours ago", minutes / 60),
        _ => format!("{} days ago", minutes / 1440),
    }
}

impl Place {
    fn freshness(&self) -> String {
        match (self.synced, self.failed) {
            (Some(at), None) => format!("synced {}", ago(at)),
            (Some(at), Some(_)) => format!("last sync failed, synced {}", ago(at)),
            (None, Some(_)) => "last sync failed, never synced".to_owned(),
            (None, None) => "never synced".to_owned(),
        }
    }

    fn open(&self, path: &Path) -> Result<Snapshot> {
        let there = match self.copy {
            true => Snapshot::at_in(path, MAIN)?,
            false => Snapshot::worktree_in(path)?,
        };
        // Git looks in the folders above too, and those were never connected.
        match fs::canonicalize(there.root())? == path {
            true => Ok(there),
            false => Err("no repository there any more".into()),
        }
    }
}

const MAIN: &str = "refs/remotes/origin/HEAD";

/// Git with the login and settings the person already has, which never asks a question.
pub(crate) fn clean_git(folder: &Path) -> Command {
    let mut git = Command::new("git");
    // Inside a Git hook these name the repository of the hook.
    for (key, _) in std::env::vars_os() {
        let name = key.to_string_lossy();
        let of_repository = ["DIR", "WORK_TREE", "INDEX_FILE", "NAMESPACE", "PREFIX"];
        let of_objects = [
            "COMMON_DIR",
            "OBJECT_DIRECTORY",
            "ALTERNATE_OBJECT_DIRECTORIES",
        ];
        let mut names = of_repository.iter().chain(&of_objects);
        if names.any(|n| name.strip_prefix("GIT_") == Some(n)) {
            git.env_remove(&key);
        }
    }
    git.arg("-C")
        .arg(folder)
        // A hook would be code from the repository. A stalled server must not hold a job forever.
        .args(["-c", "core.hooksPath=/dev/null"])
        .args([
            "-c",
            "http.lowSpeedLimit=1000",
            "-c",
            "http.lowSpeedTime=30",
        ])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "false")
        .env("SSH_ASKPASS", "false")
        .env("SSH_ASKPASS_REQUIRE", "force")
        .stdin(Stdio::null());
    git
}

/// The page of the repository on GitHub.
pub(crate) fn web(root: &Path) -> Option<String> {
    let out = clean_git(root)
        .args(["config", "remote.origin.url"])
        .output()
        .ok()?;
    let (_, name, folder) = address(String::from_utf8(out.stdout).ok()?.trim())?;
    folder
        .starts_with("github.com")
        .then(|| format!("https://github.com/{name}"))
}

fn run_git(folder: &Path, args: &[&str]) -> Result<()> {
    git(folder, args, &[], None).map(drop)
}

/// Returns what Git printed.
pub(crate) fn git(
    folder: &Path,
    args: &[&str],
    env: &[(&str, &str)],
    input: Option<&str>,
) -> Result<String> {
    let mut child = clean_git(folder)
        .args(args)
        .envs(env.iter().copied())
        .stdin(match input {
            Some(_) => Stdio::piped(),
            None => Stdio::null(),
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin.write_all(text.as_bytes())?;
    }
    let out = child.wait_with_output()?;
    match out.status.success() {
        true => Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_owned()),
        false => {
            let text = String::from_utf8_lossy(&out.stderr);
            let line = text.lines().rfind(|l| !l.trim().is_empty());
            Err(line.unwrap_or("git failed").trim().to_owned().into())
        }
    }
}

/// Fetches branches to `origin/*` only, whatever the repository's own settings say, so a
/// person's branches and files stay as they are.
fn fetch(path: &Path, copy: bool) -> Result<()> {
    let mut args = vec!["-c", "fetch.pruneTags=false", "fetch", "--quiet"];
    args.extend(["--no-tags", "--no-write-fetch-head", "--no-auto-gc"]);
    // Without this, a mirror's own settings would also update its branches.
    args.extend(["--no-recurse-submodules", "--refmap="]);
    if copy {
        args.push("--prune");
    }
    args.extend(["origin", "+refs/heads/*:refs/remotes/origin/*"]);
    run_git(path, &args)?;
    if copy {
        run_git(path, &["remote", "set-head", "origin", "--auto"])?;
    }
    Ok(())
}

/// The address of a repository, its `owner/name`, and a folder for its copy.
pub(crate) fn address(raw: &str) -> Option<(String, String, PathBuf)> {
    let url = match raw.strip_prefix("github.com/") {
        Some(rest) => format!("https://github.com/{rest}"),
        None => raw.to_owned(),
    };
    // A password in an address would end up in a file, so only SSH may name a user.
    let place = match url.strip_prefix("https://") {
        Some(rest) => rest.to_owned(),
        None => match url.strip_prefix("ssh://") {
            Some(rest) => rest.rsplit_once('@').map_or(rest, |(_, r)| r).to_owned(),
            None => url.strip_prefix("git@")?.replacen(':', "/", 1),
        },
    };
    let place = place.trim_end_matches('/');
    let place = place.strip_suffix(".git").unwrap_or(place);
    let parts: Vec<_> = place.split('/').collect();
    let good = |s: &&str| {
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
        !s.is_empty() && !s.starts_with(['.', '-']) && s.chars().all(plain)
    };
    let [host, .., owner, name] = parts[..] else {
        return None;
    };
    let (host, port) = host.split_once(':').unwrap_or((host, ""));
    let all = parts[1..].iter().all(good) && good(&host);
    let all = all && port.chars().all(|c| c.is_ascii_digit());
    let name = format!("{owner}/{name}");
    all.then(|| (url, name, [&[host], &parts[1..]].concat().iter().collect()))
}

/// Another repository, open for one command. A copy that was fetched for it goes with it.
pub struct Lent {
    pub files: Snapshot,
    _copy: Option<tempfile::TempDir>,
}

/// Fetches one version of a repository into a folder that is deleted afterwards.
pub fn borrow(raw: &str, revision: Option<&str>) -> Result<Lent> {
    let (url, ..) = address(raw).ok_or("only https and ssh addresses can be fetched")?;
    let revision = revision.unwrap_or("HEAD");
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/');
    if revision.is_empty() || revision.starts_with('-') || !revision.chars().all(plain) {
        return Err("its version is not a plain name".into());
    }
    let copy = tempfile::tempdir()?;
    run_git(copy.path(), &["init", "--quiet", "--bare"])?;
    run_git(copy.path(), &["remote", "add", "origin", &url])?;
    let fetch = |from: &str| {
        let to = format!("+{from}:{MAIN}");
        run_git(
            copy.path(),
            &["fetch", "--quiet", "--depth=1", "--no-tags", "origin", &to],
        )
    };
    // A branch can have the name of a tag, and a hook's version is a tag.
    match revision {
        "HEAD" => fetch(revision)?,
        _ => fetch(&format!("refs/tags/{revision}")).or_else(|_| fetch(revision))?,
    }
    Ok(Lent {
        files: Snapshot::at_in(copy.path(), MAIN)?,
        _copy: Some(copy),
    })
}

/// Opens a repository that a person named: a folder, a connected repository or an address.
pub fn lend(here: &Snapshot, raw: &str, online: bool) -> Result<Lent> {
    let own = |files| Lent { files, _copy: None };
    if Path::new(raw).is_dir() {
        return Ok(own(Snapshot::at_in(Path::new(raw), "HEAD")?));
    }
    for (name, path, place) in Connections::read()?.of(here)? {
        if name.eq_ignore_ascii_case(raw) {
            let mut there = place.open(&path)?;
            there.name = name;
            return Ok(own(there));
        }
    }
    let known = address(raw).is_some();
    if known && !online {
        return Err(format!("{raw} has to be fetched, and only a person at a terminal can do that. They can also connect it first, with undercar connect {raw}").into());
    }
    borrow(raw, None).map_err(|e| match known {
        true => format!("cannot fetch {raw}: {e}").into(),
        false => format!("{raw:?} is not a folder, a connected repository or an address. Use github.com/OWNER/NAME").into(),
    })
}

fn connect_github(here: &Snapshot) -> Result<String> {
    let url = here.address().ok_or("this repository has no origin")?;
    let place = address(&url).map(|(_, _, folder)| folder);
    let place = place.filter(|p| p.components().count() == 3);
    let place = place.ok_or("the origin of this repository is not on GitHub")?;
    let place = place.to_string_lossy().replace('\\', "/");
    let pages = Pages::sync(&place, now()).map_err(|e| format!("cannot read {place}: {e}"))?;
    let mine = here.git_folder()?;
    Connections::change(|all| all.github.insert(mine, place))?;
    Ok(format!(
        "connected {}\nagents in {} can now read them. undercar sync fetches what is new. To end this: undercar disconnect {GITHUB}\n",
        pages.state(),
        here.name
    ))
}

/// Ends access, and deletes the texts unless another clone still reads them.
fn disconnect_github(here: &Snapshot) -> Result<String> {
    let mine = here.git_folder()?;
    let (place, used) = Connections::change(|all| {
        let place = all.github.remove(&mine);
        let used = all.github.values().any(|p| Some(p) == place.as_ref());
        (place, used)
    })?;
    let place = place.ok_or("GitHub is not connected here")?;
    if !used {
        Pages::delete(&place)?;
    }
    Ok(format!(
        "disconnected the issues and pull requests of {place}\n"
    ))
}

/// Lets agents in this repository read another one. Returns what to tell the person.
pub fn connect(here: &Snapshot, raw: &str) -> Result<String> {
    if raw == GITHUB {
        return connect_github(here);
    }
    let (name, path, copy) = if Path::new(raw).is_dir() {
        let there = Snapshot::worktree_in(Path::new(raw))?;
        let path = fs::canonicalize(there.root())?;
        (there.name, path, false)
    } else if let Some((url, name, folder)) = address(raw) {
        let path = home()?.join("repositories").join(folder);
        let fail = |e| format!("cannot fetch {url}: {e}");
        if path.exists() {
            fetch(&path, true).map_err(fail)?;
        } else {
            // Build it beside its final place, so a failed fetch leaves nothing half done.
            let parent = path.parent().ok_or("expected a folder")?;
            fs::create_dir_all(parent)?;
            let new = tempfile::tempdir_in(parent)?;
            run_git(new.path(), &["init", "--quiet", "--bare"])?;
            run_git(new.path(), &["remote", "add", "origin", &url])?;
            fetch(new.path(), true).map_err(fail)?;
            fs::rename(new.path(), &path)?;
        }
        (name, fs::canonicalize(path)?, true)
    } else {
        return Err(format!(
            "{raw:?} is not a folder or an address. Use a folder or github.com/OWNER/NAME"
        )
        .into());
    };
    if name.eq_ignore_ascii_case(&here.name) {
        return Err(format!("{name} is this repository, which agents here already read").into());
    }
    let mine = here.git_folder()?;
    let old = Connections::change(|all| {
        let place = all.places.entry(path.clone()).or_default();
        place.copy = copy;
        if copy {
            (place.synced, place.failed) = (Some(now()), None);
        }
        let mine = all.connected.entry(mine).or_default();
        mine.insert(name.clone(), path.clone())
    })?;
    let mut out = format!("connected {name}, in {}\n", path.display());
    if let Some(old) = old.filter(|old| *old != path) {
        out += &format!("it was connected in {} before\n", old.display());
    }
    out += &format!(
        "agents in {} can now read it. To end this: undercar disconnect {name}\n",
        here.name
    );
    Ok(out)
}

pub fn disconnect(here: &Snapshot, name: &str) -> Result<String> {
    if name == GITHUB {
        return disconnect_github(here);
    }
    let mine = here.git_folder()?;
    let found = Connections::change(|all| {
        let path = all.connected.get_mut(&mine)?.remove(name)?;
        let place = all.places.get(&path).cloned().unwrap_or_default();
        Some((path, place))
    })?;
    let (path, place) = found.ok_or_else(|| format!("{name:?} is not connected here"))?;
    let mut out = format!("disconnected {name}\n");
    if place.copy {
        out += &format!("its copy is still in {}\n", path.display());
    }
    Ok(out)
}

/// Opens every connected repository, so that links can be followed into it.
pub fn attach(here: &mut Snapshot) -> Result<()> {
    let list = Connections::read()?;
    if let Some(place) = list.github.get(&here.git_folder()?) {
        match Pages::read(place) {
            Ok(pages) => here.github = Some(pages),
            Err(e) => here.notices.push(e.to_string()),
        }
    }
    let all = list.of(here)?;
    for (name, path, place) in &all {
        let notice = match place.open(path) {
            Ok(mut there) => {
                // Links use the name it was connected by.
                there.name.clone_from(name);
                let mut notice = format!("connected: {}", there.state());
                if !place.copy
                    && let Some(main) = there.main()
                {
                    notice += &format!(", its main branch on the server @ {main}");
                }
                here.others.push(Rc::new(there));
                notice
            }
            Err(e) => format!("connected, but not readable: {name}: {e}"),
        };
        here.notices
            .push(format!("{notice}, {}", place.freshness()));
    }
    // Git is shared, so the config may only suggest what a person could connect.
    let related = here.config.iter().flat_map(|c| &c.related);
    let known = |name: &str| all.iter().any(|(n, ..)| n.eq_ignore_ascii_case(name));
    for name in related.filter(|n| !known(n)) {
        here.notices.push(format!(
            "related, but not connected: {name}. A person can run undercar connect github.com/{name}"
        ));
    }
    Ok(())
}

pub fn list(here: &mut Snapshot) -> Result<String> {
    attach(here)?;
    let mut out: String = here.notices.iter().map(|n| format!("{n}\n")).collect();
    for (name, path, _) in Connections::read()?.of(here)? {
        out += &format!("{name} is in {}\n", path.display());
    }
    if let Some(pages) = &here.github {
        out += &format!("connected: {}\n", pages.state());
    }
    if out.is_empty() {
        out = "no other repository is connected. undercar connect adds one\n".to_owned();
    }
    Ok(out)
}

/// An address without a password.
fn clean(url: &str) -> String {
    match url.split_once("://") {
        Some((kind, rest)) => {
            let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
            let host = host.rsplit('@').next().unwrap_or(host);
            format!("{kind}://{host}/{path}")
        }
        None => url.to_owned(),
    }
}

/// Where Git sends what is pushed to an address.
fn pushed(root: &Path, url: &str) -> String {
    let ask = |args: &[&str]| git(root, args, &[], None).unwrap_or_default();
    let real = |url: &str| {
        let real = ask(&["ls-remote", "--get-url", url]);
        if real.is_empty() {
            url.to_owned()
        } else {
            real.trim().to_owned()
        }
    };
    // Settings of a remote can also be written under its address.
    let own = ask(&["config", "--get-all", &format!("remote.{url}.pushurl")]);
    if !own.is_empty() {
        return own.lines().map(real).collect::<Vec<_>>().join(" and ");
    }
    let all = ask(&["config", "-z", "--get-regexp", r"^url\..*\.pushinsteadof$"]);
    let mut best: Option<(usize, String)> = None;
    for entry in all.split('\0') {
        let (key, start) = entry.split_once('\n').unwrap_or((entry, ""));
        let to = key.strip_prefix("url.").and_then(|k| k.rsplit_once('.'));
        if let (Some((to, _)), Some(rest)) = (to, url.strip_prefix(start))
            // The longest one counts, and the first of several.
            && best.as_ref().is_none_or(|(length, _)| start.len() > *length)
        {
            best = Some((start.len(), format!("{to}{rest}")));
        }
    }
    // It goes before `insteadOf`.
    best.map_or_else(|| real(url), |(_, to)| to)
}

/// A place for a person to read. An address in Git's settings can hold a password.
pub fn shown(root: &Path, place: &str, send: bool) -> String {
    if place != "origin" {
        // Git's settings can lead an address to another one.
        let Some((url, ..)) = address(place).filter(|_| send) else {
            return place.to_owned();
        };
        let real = pushed(root, &url);
        return match real == url {
            true => place.to_owned(),
            false => format!("{place} ({})", clean(&real)),
        };
    }
    // Git can send to another address than it fetches from, and to several at once.
    let args: &[_] = match send {
        true => &["remote", "get-url", "--push", "--all", "origin"],
        false => &["remote", "get-url", "origin"],
    };
    let urls = git(root, args, &[], None).unwrap_or_default();
    let urls: Vec<_> = urls.lines().map(|u| clean(u.trim())).collect();
    format!("origin ({})", urls.join(" and "))
}

/// What `sync` would fetch.
pub fn plan(here: &Snapshot, repos: bool, github: bool) -> Result<String> {
    let mut out = String::new();
    let all = Connections::read()?;
    for (name, path, _) in all.of(here)?.into_iter().filter(|_| repos) {
        out += &format!(
            "repos: fetch {name} from {}\n",
            shown(&path, "origin", false)
        );
    }
    if let Some(place) = all.github.get(&here.git_folder()?).filter(|_| github) {
        out += &format!("github: fetch new issues and pull requests of {place}\n");
    }
    Ok(out)
}

/// Fetches the connected repositories and the texts from GitHub, or only one of both. Returns a
/// report and whether all of them worked.
pub fn sync(here: &Snapshot, repos: bool, github: bool) -> Result<(String, bool)> {
    let (mut out, mut good) = (String::new(), true);
    let all = Connections::read()?.of(here)?;
    for (name, path, place) in all.into_iter().filter(|_| repos) {
        if !place.copy && place.open(&path).is_ok_and(|there| !there.has_origin()) {
            out += &format!("skipped {name}: it has no origin to fetch from\n");
            continue;
        }
        let result = place.open(&path).and_then(|_| fetch(&path, place.copy));
        let time = now();
        // Another command may have changed the list during a long fetch.
        Connections::change(|all| {
            if let Some(p) = all.places.get_mut(&path) {
                match &result {
                    Ok(()) => (p.synced, p.failed) = (Some(time), None),
                    Err(_) => p.failed = Some(time),
                }
            }
        })?;
        match result {
            Ok(()) => out += &format!("synced {name}\n"),
            Err(e) => {
                good = false;
                out += &format!("failed {name}: {e}\n");
            }
        }
    }
    let all = Connections::read()?;
    if let Some(place) = all.github.get(&here.git_folder()?).filter(|_| github) {
        match Pages::sync(place, now()) {
            Ok(pages) => out += &format!("synced {}\n", pages.state()),
            Err(e) => {
                good = false;
                out += &format!("failed {place}: {e}\n");
            }
        }
    }
    if out.is_empty() {
        out = "nothing is connected\n".to_owned();
    }
    Ok((out, good))
}

#[cfg(test)]
mod tests {
    use super::address;

    #[test]
    fn only_web_and_ssh_addresses_are_fetched() {
        for (raw, url) in [
            ("github.com/a/b", "https://github.com/a/b"),
            ("https://github.com/a/b.git", "https://github.com/a/b.git"),
            ("git@github.com:a/b.git", "git@github.com:a/b.git"),
        ] {
            let found = address(raw).unwrap();
            assert_eq!(
                found,
                (url.to_owned(), "a/b".to_owned(), "github.com/a/b".into())
            );
        }
        for bad in [
            "a/b",
            "github.com/a",
            "https://github.com/a",
            "http://github.com/a/b",
            "ext::sh -c x/y",
            "--upload-pack=x",
            "https://me:secret@github.com/a/b",
            "https://github.com/-a/b",
            "file:///a/b",
            "https://github.com/a/..",
        ] {
            assert_eq!(address(bad), None, "{bad}");
        }
    }
}
