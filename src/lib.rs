pub mod branch;
pub mod checkout;
mod client;
pub mod codes;
pub mod connect;
pub mod fields;
pub mod find;
pub mod finish;
pub mod github;
pub mod graph;
pub mod header;
pub mod history;
pub mod hook;
pub mod hooks;
pub mod import;
pub mod install;
pub mod links;
pub mod log;
mod named;
mod others;
pub mod passages;
mod related;
pub mod report;
pub mod reports;
pub mod review;
pub mod rules;
pub mod setup;
pub mod share;
pub mod snapshot;
pub mod symbols;
pub mod tools;
pub mod usage;
mod weigh;

use std::{
    process::{Command as Git, Output},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

pub const BUDGET: usize = 8192;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Whether Git could fetch objects of this repository while it reads. A Git before 2.45 cannot
/// be told not to, so there it has to be a repository that has all of its objects.
fn may_fetch(args: &[&str]) -> Result<bool> {
    let place = match args {
        ["-C", _, ..] => &args[..2],
        _ => &[],
    };
    let keys = r"^(remote\..*\.(promisor|partialclonefilter)|extensions\.partialclone)$";
    let found = Git::new("git")
        .args(place)
        .args(["config", "--get-regexp", keys])
        .output()?;
    // Git exits with 1 if no setting matches, and otherwise if it could not tell.
    Ok(found.status.code() != Some(1))
}

pub fn git(args: &[&str]) -> Result<String> {
    let output = git_output(args)?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

/// What Git answered, for commands whose exit code is part of the answer. It never fetches.
pub(crate) fn git_output(args: &[&str]) -> Result<Output> {
    static OLD: AtomicBool = AtomicBool::new(false);
    let run = |first: &[&str]| {
        let mut git = Git::new("git");
        git.args(first);
        git.args(["--no-replace-objects", "--literal-pathspecs"]);
        git.args(args).output()
    };
    let mut output = None;
    if !OLD.load(Relaxed) {
        let new = run(&["--no-lazy-fetch"])?;
        let error = String::from_utf8_lossy(&new.stderr);
        match error.starts_with("unknown option: --no-lazy-fetch") {
            true => OLD.store(true, Relaxed),
            false => output = Some(new),
        }
    }
    match output {
        Some(output) => Ok(output),
        None if may_fetch(args)? => {
            Err("this is a partial clone, and Undercar needs Git 2.45 or newer for it".into())
        }
        None => Ok(run(&[])?),
    }
}

pub fn read_blob(commit: &str, path: &str, code: bool) -> Result<String> {
    let allowed = if code {
        matches!(path.rsplit_once('.'), Some((_, "rs" | "py" | "ts")))
    } else {
        path.ends_with(".md")
    };
    if !allowed
        || path.chars().any(char::is_control)
        || path.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return Err(format!("expected an approved repository-relative file: {path:?}").into());
    }
    let entry = git(&["ls-tree", "--full-tree", "-z", commit, "--", path])?;
    let (meta, name) = entry
        .split_once('\t')
        .ok_or_else(|| format!("missing path: {path}"))?;
    let oid = meta
        .strip_prefix("100644 blob ")
        .or_else(|| meta.strip_prefix("100755 blob "))
        .ok_or_else(|| format!("expected a regular file: {path}"))?;
    if name.strip_suffix('\0') != Some(path) {
        return Err(format!("expected a regular file: {path}").into());
    }
    git(&["cat-file", "blob", oid])
}

/// Fails with the reason, because an old Git and a wrong ID need different help.
pub fn check_commit(commit: &str) -> Result<()> {
    if commit.len() != 40 || !commit.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("expected a full 40-digit commit ID".into());
    }
    match git(&["cat-file", "-t", commit])?.trim() {
        "commit" => Ok(()),
        kind => Err(format!("{commit} is a {kind} and not a commit").into()),
    }
}
