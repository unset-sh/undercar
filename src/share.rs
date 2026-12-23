//! Collects the logs of several machines on one branch, because a cloud agent's own disk is
//! deleted. Off until `.undercar.toml` names a place under `[log]`.
use crate::{
    Result,
    connect::{address, git},
    log::{self, Event, Row},
    report::count,
    snapshot::Snapshot,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

/// The branch on the shared place.
const BRANCH: &str = "refs/heads/undercar/logs";
/// The copy of it here. As it is not a branch, `git branch` does not list it.
const COPY: &str = "refs/undercar/logs";
/// How long a session's newest lines may exist on this machine only.
pub const EVERY: Duration = Duration::from_secs(10 * 60);

/// Holds why the last sharing failed. It runs in the background, where nobody sees an error.
fn note() -> Result<std::path::PathBuf> {
    Ok(log::folder()?.join("sharing-failed.txt"))
}

pub fn failure() -> Option<String> {
    fs::read_to_string(note().ok()?).ok()
}

/// What may leave this machine: no reasons of failures, which can quote anything, and no names of
/// files that the last commit does not have.
fn clean(row: Row, here: &Snapshot, branches: &BTreeSet<String>) -> Row {
    let known = |path: &String| match here.files.contains_key(path) {
        true => path.clone(),
        false => String::new(),
    };
    let detail = match row.event {
        Event::Shown => known(&row.detail),
        Event::Start | Event::Change => row.detail.clone(),
        _ => String::new(),
    };
    let target = match row.event {
        Event::Run => row.target.clone(),
        // The name of a branch that nobody has pushed is not meant for others yet.
        Event::Branch if !branches.contains(&row.target) => String::new(),
        Event::Branch => row.target.clone(),
        _ => known(&row.target),
    };
    Row {
        target,
        detail,
        ..row
    }
}

/// The files of this checkout's sessions, by their path on the branch.
fn mine(here: &Snapshot, place: &str) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    let root = fs::canonicalize(here.root())?;
    let args = [
        "for-each-ref",
        "--format=%(refname:lstrip=3)",
        "refs/remotes/origin",
    ];
    let mut branches = BTreeSet::new();
    // Those who read the log somewhere else may not know the branches of this repository.
    if place == "origin" {
        let there = git(&root, &args, &[], None)?;
        branches.extend(there.lines().map(str::to_owned));
        // A branch is often deleted once it is merged, and then its name still counts.
        for (_, text) in fetched(&root) {
            let (rows, _) = log::parse(&text);
            let named = rows.into_iter().filter(|r| r.event == Event::Branch);
            branches.extend(named.map(|r| r.target).filter(|b| !b.is_empty()));
        }
    }
    for path in log::files(&log::folder()?) {
        let (rows, _) = log::parse(&fs::read_to_string(&path)?);
        let rows: Vec<_> = rows
            .into_iter()
            .map(|r| clean(r, here, &branches))
            .collect();
        let (Some(first), Some(name)) = (rows.first(), path.file_name()) else {
            continue;
        };
        // Any repository can claim the name of another one, but not its folder.
        if *name != *log::name(&first.session, &root) {
            continue;
        }
        let month = first.time.get(..7).unwrap_or("unknown");
        let name = format!("{month}/{}", name.to_string_lossy());
        out.insert(name, log::write(&rows, true)?);
    }
    Ok(out)
}

/// Adds these files to the branch in one commit. Returns whether there was anything new.
fn push(root: &Path, place: &str, files: &BTreeMap<String, String>) -> Result<bool> {
    let there = !git(root, &["ls-remote", place, BRANCH], &[], None)?.is_empty();
    if there {
        let refs = format!("+{BRANCH}:{COPY}");
        let args = ["fetch", "--quiet", "--no-tags", "--no-write-fetch-head"];
        git(root, &[&args[..], &[place, &refs]].concat(), &[], None)?;
    }
    // An index of its own, so the person's staged changes stay as they are.
    let folder = tempfile::tempdir()?;
    let index = folder.path().join("index");
    let index = index.to_str().ok_or("expected a plain path")?;
    let who = "Undercar";
    let env = [
        ("GIT_INDEX_FILE", index),
        ("GIT_AUTHOR_NAME", who),
        ("GIT_AUTHOR_EMAIL", "undercar@localhost"),
        ("GIT_COMMITTER_NAME", who),
        ("GIT_COMMITTER_EMAIL", "undercar@localhost"),
    ];
    if there {
        git(root, &["read-tree", COPY], &env, None)?;
    }
    let mut lines = String::new();
    for (path, text) in files {
        let id = git(root, &["hash-object", "-w", "--stdin"], &env, Some(text))?;
        lines += &format!("100644 {id}\t{path}\n");
    }
    git(root, &["update-index", "--index-info"], &env, Some(&lines))?;
    let tree = git(root, &["write-tree"], &env, None)?;
    if there && git(root, &["rev-parse", &format!("{COPY}^{{tree}}")], &[], None)? == tree {
        return Ok(false);
    }
    let mut args = vec!["commit-tree", &tree, "-m", "Add logs of agents' sessions"];
    if there {
        args.extend(["-p", COPY]);
    }
    let commit = git(root, &args, &env, None)?;
    let refs = format!("{commit}:{BRANCH}");
    git(
        root,
        &["push", "--quiet", "--no-verify", place, &refs],
        &[],
        None,
    )?;
    git(root, &["update-ref", COPY, &commit], &[], None)?;
    Ok(true)
}

/// Sends the logs of this checkout and fetches those of the others. Running it agrees to the
/// place, and only then the hook sends logs there too.
pub fn sync(root: &Path) -> Result<String> {
    // Files as committed, because names of new files may not be meant for others yet.
    let here = Snapshot::at_in(root, "HEAD")?;
    let place = here.config.as_ref().and_then(|c| c.share.clone());
    let Some(place) = place else {
        return Ok(String::new());
    };
    let url = match place.as_str() {
        "origin" => place.clone(),
        other => address(other).ok_or("share under [log] is no address")?.0,
    };
    git(
        root,
        &["config", "--local", "undercar.share", &place],
        &[],
        None,
    )?;
    let files = mine(&here, &place)?;
    if files.is_empty() {
        return Ok("no log of an agent to share yet\n".into());
    }
    // Another machine can be faster, and then its lines have to come in first.
    let mut tries = (0..3).map(|_| push(root, &url, &files));
    let done = tries
        .find(Result::is_ok)
        .unwrap_or_else(|| push(root, &url, &files));
    match &done {
        Ok(_) => drop(fs::remove_file(note()?)),
        Err(e) => fs::write(note()?, format!("{place}: {e}"))?,
    }
    let state = match done.map_err(|e| format!("cannot share logs with {place}: {e}"))? {
        true => "shared",
        false => "nothing new in",
    };
    Ok(format!(
        "{state} {} with {place}, branch undercar/logs\n",
        count(files.len(), "log")
    ))
}

/// The files that the last sync fetched, by name.
pub fn fetched(root: &Path) -> Vec<(String, String)> {
    let Ok(there) = Snapshot::at_in(root, COPY) else {
        return Vec::new();
    };
    let name = |p: &String| p.rsplit('/').next().unwrap_or(p).to_owned();
    let files = there.files.iter();
    files
        .filter_map(|(p, f)| Some((name(p), f.text.as_deref().ok()?.to_owned())))
        .collect()
}

/// Shares in a process of its own, so that no agent waits for the network.
pub fn start(root: &Path) -> Result<()> {
    let mut sync = Command::new(std::env::current_exe()?);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut sync, 0);
    sync.args(["sync", "--log"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}
