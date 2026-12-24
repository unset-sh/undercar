//! Secrets that a project declares for SecretSpec, a program that keeps their values elsewhere.
//! Only the names are read here, from `secretspec.toml`. Undercar never starts that program: it
//! would get the values, could ask the person for a password and could use the network.
use crate::{links::Source, snapshot::Snapshot};
use std::{collections::BTreeSet, fmt::Write as _, fs, path::Path};

const FILE: &str = "secretspec.toml";
/// How many names an agent is told. The file has the others.
const NAMES: usize = 12;
/// A list of names is never as large as this.
const LARGE: u64 = 1 << 20;

/// Whether SecretSpec takes this for the name of a secret. Any other could be a sentence.
fn secret(name: &str) -> bool {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    !name.starts_with(|c: char| c.is_ascii_digit()) && name.len() <= 80 && name.chars().all(part)
}

/// Whether the name of a profile or folder can stand in a text for agents. It comes from the
/// repository, and one could carry a command.
fn plain(name: &str) -> bool {
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
    !name.starts_with('-') && (1..=40).contains(&name.len()) && name.chars().all(part)
}

/// The names for a text, and how many are not in it.
fn list(names: &BTreeSet<String>, good: fn(&str) -> bool) -> String {
    let few = names.iter().filter(|n| good(n)).take(NAMES);
    let few: Vec<&str> = few.map(String::as_str).collect();
    match (few.len(), names.len() - few.len()) {
        (_, 0) => few.join(", "),
        (0, more) => format!("{more} with unusual names"),
        (_, more) => format!("{} and {more} more", few.join(", ")),
    }
}

/// What the file says, or why nobody read it. Its text is never part of the answer.
fn text(files: &Snapshot, path: &str) -> Result<String, &'static str> {
    if let Some(text) = files.text(path) {
        return Ok(text.to_owned());
    }
    // The snapshot holds back a new file with such a name, or a value in it could be shown.
    let whole = files.root().join(path);
    let about = fs::symlink_metadata(&whole).map_err(|_| "it cannot be read")?;
    if about.is_symlink() {
        return Err("it is a link to another file");
    }
    // Git lists the file unless it ignores it. `check-ignore` refuses literal paths.
    let root = files.root().to_string_lossy();
    let args = [
        "-C",
        &root,
        "ls-files",
        "-co",
        "--exclude-standard",
        "--",
        path,
    ];
    match crate::git(&args) {
        Ok(listed) if listed.is_empty() => return Err("Git ignores it"),
        Ok(_) => {}
        Err(_) => return Err("Git did not say whether it ignores it"),
    }
    if about.len() > LARGE {
        return Err("it is too large");
    }
    fs::read_to_string(whole).map_err(|_| "it cannot be read")
}

/// What an agent is told once with its first task, if the project declares secrets. `folder` is
/// the one that it works in, from the top of the repository.
pub(crate) fn brief(files: &Snapshot, folder: &str) -> Option<String> {
    // SecretSpec takes the first one in this folder or above.
    let mut above = Some(folder);
    let mut found = None;
    while let Some(folder) = above {
        let path = match folder {
            "" => FILE.to_owned(),
            folder => format!("{folder}/{FILE}"),
        };
        if fs::symlink_metadata(files.root().join(&path)).is_ok() {
            found = Some(path);
            break;
        }
        let up = folder.rsplit_once('/').map_or("", |f| f.0);
        above = (!folder.is_empty()).then_some(up);
    }
    let all = files.files.keys().chain(&files.withheld);
    let all = all.filter_map(|p| p.strip_suffix(FILE));
    let all = all.filter(|p| p.is_empty() || p.ends_with('/'));
    let here = found.as_deref().and_then(|p| p.strip_suffix(FILE));
    let mut others: BTreeSet<_> = all
        .filter(|p| Some(*p) != here)
        .map(str::to_owned)
        .collect();
    let mut out = found.and_then(|path| one(files, &path)).unwrap_or_default();
    if !others.is_empty() {
        let top = others.remove("").then_some("the top folder".to_owned());
        let good = |p: &str| p.split_terminator('/').all(plain);
        let folders = (!others.is_empty()).then(|| list(&others, good));
        let all: Vec<_> = top.into_iter().chain(folders).collect();
        let all = all.join(", ");
        // The text about a nearer file has the command, unless nobody could read that file.
        out += &match out.contains("secretspec run") {
            false => format!(
                "There is a {FILE} for other folders: {all}. It lists the secrets of that part, without their values. {} The file says which profiles there are. Ask the person before you use one for production.\n",
                how("--profile PROFILE ").replacen("run secretspec", "run there secretspec", 1)
            ),
            true => format!("There is also a {FILE} for other folders: {all}.\n"),
        };
    }
    (!out.is_empty()).then_some(out)
}

/// How a command gets the secrets, and what nobody may do with them.
fn how(profile: &str) -> String {
    let missing = match installed() {
        true => "",
        false => " The program secretspec is not on this computer, so ask the person.",
    };
    format!(
        "To give them to a command without seeing them, run secretspec run {profile}--reason \"WHY\" -- COMMAND. It says which one is missing. Never run secretspec get or export, and never print a secret or write one to a file. The person sets one in a terminal of their own, with secretspec set {profile}NAME.{missing}"
    )
}

/// The text about the file that counts where the agent works.
fn one(files: &Snapshot, path: &str) -> Option<String> {
    let place = match path.split('/').all(plain) {
        true => path,
        false => "secretspec.toml, in this folder or one above,",
    };
    let doc = text(files, path).and_then(|text| {
        let doc = text.parse::<toml_edit::DocumentMut>();
        doc.map_err(|_| "it is no valid TOML")
    });
    let doc = match doc {
        Ok(doc) => doc,
        Err(why) => {
            return Some(format!(
                "{place} should list the secrets of this project, but {why}, so Undercar did not read it.\n"
            ));
        }
    };
    let (mut names, mut profiles) = (BTreeSet::new(), BTreeSet::new());
    let tables = doc.get("profiles").and_then(|p| p.as_table_like());
    for (profile, all) in tables.into_iter().flat_map(|t| t.iter()) {
        profiles.insert(profile.to_owned());
        let all = all.as_table_like().into_iter().flat_map(|t| t.iter());
        let all = all.map(|(name, _)| name).filter(|name| *name != "defaults");
        names.extend(all.map(str::to_owned));
    }
    let extends = doc.get("project").and_then(|p| p.get("extends")).is_some();
    if names.is_empty() && !extends {
        return None;
    }
    let mut all = list(&names, secret);
    if extends {
        all += match names.is_empty() {
            true => "those of the files under extends",
            false => ", and those of the files under extends",
        };
    }
    // Without the option it takes the profile `default`, which may not be there or not hold all.
    let only = profiles.len() == 1 && profiles.contains("default") && !extends;
    let profile = if only { "" } else { "--profile PROFILE " };
    let mut out = format!(
        "{place} lists the secrets of this project, without their values: {all}. {}",
        how(profile)
    );
    if !only {
        let mut all = list(&profiles, plain);
        if extends {
            all += if all.is_empty() {
                "those"
            } else {
                ", and those"
            };
            all += " of the files under extends";
        }
        let _ = write!(
            out,
            " Profiles: {all}. Ask the person before you use one for production."
        );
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
