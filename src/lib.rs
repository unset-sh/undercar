#[macro_use]
pub mod say;

pub mod branch;
mod built;
pub mod checkout;
mod client;
pub mod codes;
pub mod collect;
mod compare;
pub mod computer;
pub mod connect;
mod edited;
pub mod environment;
pub mod fields;
pub mod find;
pub mod finish;
pub mod github;
pub mod graph;
pub mod guides;
pub mod header;
pub mod history;
pub mod hook;
pub mod hooks;
pub mod import;
mod imports;
pub mod install;
pub mod interview;
mod layout;
pub mod links;
pub mod log;
pub mod marks;
mod named;
mod near;
mod need;
pub mod new_repository;
mod others;
mod outcome;
pub mod page;
mod passages;
mod personal;
mod plan;
mod procedures;
mod proof;
mod ran;
mod related;
mod remind;
pub mod report;
pub mod reports;
pub mod review;
pub mod rules;
mod secrets;
pub mod setup;
pub mod share;
mod shell;
pub mod since;
mod size;
pub mod skills;
pub mod snapshot;
pub mod symbols;
pub mod sync;
pub mod tasks;
pub mod tools;
mod touched;
pub mod usage;
mod weigh;
pub mod work;
mod written;
pub mod written_rules;

use std::{
    process::{Command as Git, Output},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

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
