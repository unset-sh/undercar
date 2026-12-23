pub mod checkout;
pub mod codes;
pub mod connect;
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
pub mod passages;
mod related;
pub mod report;
pub mod reports;
pub mod rules;
pub mod setup;
pub mod share;
pub mod snapshot;
pub mod symbols;
pub mod tools;
pub mod trace;
pub mod usage;

use std::process::Command as Git;
/// What an agent should remember. The MCP server says it, and `undercar init` writes it.
pub const HABIT: &str = "Where Undercar's hook runs, the rules, decisions and planned work about a file appear when you open it, and you \
need no call for that. Use search for a question about why or how. Without the hook, call links before you change a \
file. Call check before you finish a change. If a citation says changed or gone, trust the code and not the note.";
pub const BUDGET: usize = 8192;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn git(args: &[&str]) -> Result<String> {
    let output = Git::new("git")
        .args([
            "--no-lazy-fetch",
            "--no-replace-objects",
            "--literal-pathspecs",
        ])
        .args(args)
        .output()?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        if error.starts_with("unknown option: --no-lazy-fetch") {
            return Err("this Git is too old. Undercar needs 2.45 or newer for this".into());
        }
        return Err(error.into_owned().into());
    }
    Ok(String::from_utf8(output.stdout)?)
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
