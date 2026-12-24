//! Secrets that a project declares for SecretSpec, a program that keeps their values elsewhere.
//! Only the names are read here, from `secretspec.toml`. Undercar never starts that program: it
//! would get the values, could ask the person for a password and could use the network.
use crate::{links::Source, snapshot::Snapshot};
use std::{collections::BTreeSet, fmt::Write as _, path::Path};

const FILE: &str = "secretspec.toml";
/// How many names an agent is told. The file has the others.
const NAMES: usize = 12;

/// Whether a name can stand in a text for agents. It comes from the repository, and one could
/// carry a command or a sentence.
fn plain(name: &str) -> bool {
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
    !name.starts_with('-') && (1..=60).contains(&name.len()) && name.chars().all(part)
}

/// The names for a text, and how many are not in it.
fn list(names: &BTreeSet<&str>) -> String {
    let good: Vec<_> = names
        .iter()
        .filter(|n| plain(n))
        .take(NAMES)
        .copied()
        .collect();
    match (good.len(), names.len() - good.len()) {
        (_, 0) => good.join(", "),
        (0, more) => format!("{more} with unusual names"),
        (_, more) => format!("{} and {more} more", good.join(", ")),
    }
}

/// The file that counts in a folder, as SecretSpec finds it: there or in a folder above.
/// `None` for the second part if it is elsewhere in the repository.
fn nearest<'a>(files: &'a Snapshot, folder: &str) -> Option<(&'a str, bool)> {
    let mut above = Some(folder);
    while let Some(folder) = above {
        let path = match folder {
            "" => FILE.to_owned(),
            folder => format!("{folder}/{FILE}"),
        };
        if let Some((path, _)) = files.files.get_key_value(&path) {
            return Some((path, true));
        }
        let up = folder.rsplit_once('/').map_or("", |f| f.0);
        above = (!folder.is_empty()).then_some(up);
    }
    let mut others = files
        .files
        .keys()
        .filter(|p| p.ends_with(&format!("/{FILE}")));
    others.next().map(|p| (p.as_str(), false))
}

/// What an agent is told once with its first task, if the project declares secrets. `folder` is
/// the one that it works in, from the top of the repository.
pub(crate) fn brief(files: &Snapshot, folder: &str) -> Option<String> {
    let (path, here) = nearest(files, folder)?;
    let place = match path.strip_suffix(&format!("/{FILE}")) {
        Some(folder) if !folder.split('/').all(plain) => format!("a {FILE} in another folder"),
        _ => path.to_owned(),
    };
    let Some(doc) = files.text(path)?.parse::<toml_edit::DocumentMut>().ok() else {
        return Some(format!(
            "{place} should declare the secrets of this project, but it is no valid TOML.\n"
        ));
    };
    let (mut names, mut profiles) = (BTreeSet::new(), BTreeSet::new());
    for (profile, all) in doc.get("profiles").and_then(|p| p.as_table_like())?.iter() {
        profiles.insert(profile);
        let all = all.as_table_like().into_iter().flat_map(|t| t.iter());
        names.extend(all.map(|(name, _)| name).filter(|name| *name != "defaults"));
    }
    let extends = doc.get("project").and_then(|p| p.get("extends")).is_some();
    if names.is_empty() && !extends {
        return None;
    }
    let mut all = list(&names);
    if extends {
        all += match names.is_empty() {
            true => "those of the files under extends",
            false => ", and those of the files under extends",
        };
    }
    let mut out = format!(
        "{place} declares the secrets of this project, without their values: {all}. To give them to a command without seeing them, run secretspec run --reason \"WHY\" -- COMMAND{}. It says which one is missing. Never run secretspec get or export, and never print a secret or write one to a file. The person sets one in a terminal of their own, with secretspec set NAME.",
        if here { "" } else { " in that folder" }
    );
    if profiles.len() > 1 {
        let _ = write!(out, " Profiles, for --profile: {}.", list(&profiles));
    }
    if profiles.iter().any(|p| p.contains("prod")) {
        out += " Ask the person before you use one for production.";
    }
    if !installed() {
        out += " The program secretspec is not on this computer, so ask the person.";
    }
    Some(out + "\n")
}

fn installed() -> bool {
    let name = format!("secretspec{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|folder| folder.join(&name).is_file())
}

/// The folder that an agent works in, from the top of the repository.
pub(crate) fn folder(root: &Path, cwd: &Path) -> String {
    let cwd = std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.into());
    let inside = cwd.strip_prefix(root).unwrap_or(Path::new(""));
    let parts = inside.iter().map(|p| p.to_string_lossy());
    parts.collect::<Vec<_>>().join("/")
}
