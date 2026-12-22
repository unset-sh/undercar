//! Sets Undercar up in a repository, and takes it out again.
//! Both work out every change first, so a person can read them before anything is written.
use crate::{
    Result,
    codes::{Code, Config},
    links::{Index, Source},
    report::count,
    snapshot::Snapshot,
};
use std::{
    collections::BTreeSet,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

const CONFIG: &str = ".undercar.toml";
/// Where `remove` leaves the config beside notes that stay, so that `init` can continue.
const SAVED: &str = "saved-undercar.toml";
const START: &str = "<!-- undercar:start -->\n";
const END: &str = "<!-- undercar:end -->\n";
const AGENTS: &str = include_str!("templates/agents.txt");

/// Entries for the clients that read settings from the repository, and the file each uses.
const JSON: (&str, &str) = (
    ".mcp.json",
    "\n    \"undercar\": { \"type\": \"stdio\", \"command\": \"undercar\", \"args\": [\"mcp\"] }",
);
const TOML: (&str, &str) = (
    ".codex/config.toml",
    "[mcp_servers.undercar]\ncommand = \"undercar\"\nargs = [\"mcp\"]\n",
);

struct Change {
    path: String,
    /// `None` when the file does not exist before or after.
    before: Option<String>,
    after: Option<String>,
}

/// Changes to files, worked out but not written.
pub struct Plan {
    root: PathBuf,
    changes: Vec<Change>,
    /// What a person should know or do.
    says: Vec<String>,
}

impl Plan {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            changes: Vec::new(),
            says: Vec::new(),
        }
    }

    fn read(&self, path: &str) -> Result<Option<String>> {
        let file = self.root.join(path);
        if fs::symlink_metadata(&file).is_err() {
            return Ok(None);
        }
        // Writing through a link could change a file outside the repository.
        if !fs::canonicalize(&file)?.starts_with(fs::canonicalize(&self.root)?) {
            return Err(format!("{path} leads outside this repository").into());
        }
        let text = fs::read_to_string(&file).map_err(|e| format!("cannot read {path}: {e}"))?;
        Ok(Some(text))
    }

    fn set(&mut self, path: &str, before: Option<String>, after: Option<String>) {
        if before != after {
            let path = path.to_owned();
            self.changes.push(Change {
                path,
                before,
                after,
            });
        }
    }

    /// What would change, line by line.
    pub fn preview(&self) -> String {
        let mut out = String::new();
        for c in &self.changes {
            let word = match (&c.before, &c.after) {
                (None, _) => "create",
                (_, None) => "delete",
                _ => "change",
            };
            let _ = writeln!(out, "{word} {}", c.path);
            if c.after.is_none() {
                continue;
            }
            let lines = |t: &Option<String>| -> Vec<String> {
                let text = t.as_deref().unwrap_or_default();
                text.lines().map(str::to_owned).collect()
            };
            let (old, new) = (lines(&c.before), lines(&c.after));
            let same = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
            let (old, new) = (&old[same..], &new[same..]);
            let tail = old.iter().rev().zip(new.iter().rev());
            let tail = tail.take_while(|(a, b)| a == b).count();
            let gone = old[..old.len() - tail].iter().map(|l| format!("  - {l}"));
            let added = new[..new.len() - tail].iter().map(|l| format!("  + {l}"));
            let all: Vec<_> = gone.chain(added).collect();
            for line in all.iter().take(30) {
                let _ = writeln!(out, "{}", line.trim_end());
            }
            if all.len() > 30 {
                let _ = writeln!(out, "  and {}", count(all.len() - 30, "more line"));
            }
        }
        self.end(out)
    }

    fn end(&self, mut out: String) -> String {
        for line in &self.says {
            let _ = writeln!(out, "\n{line}");
        }
        out
    }

    pub fn apply(&self) -> Result<String> {
        let mut out = String::new();
        for c in &self.changes {
            let file = self.root.join(&c.path);
            let word = match &c.after {
                Some(text) => {
                    fs::create_dir_all(file.parent().ok_or("expected a folder")?)?;
                    fs::write(&file, text)?;
                    if c.before.is_none() {
                        "created"
                    } else {
                        "changed"
                    }
                }
                None => {
                    fs::remove_file(&file)?;
                    // Leave no empty folder behind. This fails, as it should, if one is not empty.
                    let mut folder = Path::new(&c.path).parent();
                    while let Some(f) = folder.filter(|f| !f.as_os_str().is_empty()) {
                        if fs::remove_dir(self.root.join(f)).is_err() {
                            break;
                        }
                        folder = f.parent();
                    }
                    "deleted"
                }
            };
            let _ = writeln!(out, "{word} {}", c.path);
        }
        Ok(self.end(out))
    }
}

/// Where Undercar's part of a file starts and ends.
fn part(text: &str) -> Option<(usize, usize)> {
    let start = text.find(START)?;
    let end = start + text[start..].find(END)? + END.len();
    Some((start, end))
}

fn marked(body: &str) -> String {
    format!("{START}{body}{END}")
}

fn mine(files: &Snapshot) -> Option<(&str, &str)> {
    let saved = |p: &&str| p.rsplit_once('/').is_some_and(|(_, name)| name == SAVED);
    let path = files.files.keys().map(String::as_str).find(saved)?;
    Some((path, files.text(path)?))
}

/// Two letters from a repository's name: the first of two words, or of one.
fn letters(name: &str) -> Option<String> {
    let name = name.rsplit('/').next()?;
    let words = name.split(|c: char| !c.is_ascii_alphabetic());
    let words: Vec<_> = words.filter(|w| !w.is_empty()).collect();
    let two: String = match words[..] {
        [one] => one.get(..2)?.to_owned(),
        [one, two, ..] => format!("{}{}", &one[..1], &two[..1]),
        [] => return None,
    };
    Some(two.to_uppercase())
}

/// Plans what adds Undercar to this repository. Refuses where it already is.
pub fn init(
    files: &Snapshot,
    product: Option<&str>,
    folder: &str,
    clients: &[&str],
) -> Result<Plan> {
    let mut plan = Plan::new(files.root());
    let there = |path: &str| fs::symlink_metadata(files.root().join(path)).is_ok();
    for path in [CONFIG, "AGENTS.md", "CLAUDE.md"] {
        let has = path == CONFIG || plan.read(path)?.is_some_and(|t| part(&t).is_some());
        if has && there(path) {
            return Err(format!(
                "Undercar is already set up here, see {path}. undercar remove takes it out"
            )
            .into());
        }
    }
    let raw = if let Some((path, saved)) = mine(files) {
        if product.is_some() {
            return Err(format!("{path} already holds the settings of the notes here").into());
        }
        plan.set(path, Some(saved.to_owned()), None);
        plan.says
            .push("The notes that are already here keep their codes and topics.".into());
        saved.to_owned()
    } else {
        if there(folder) {
            return Err(format!(
                "{folder}/ already exists. Name another folder with --folder. If it holds notes, restore their {CONFIG} from Git"
            )
            .into());
        }
        let name = &files.name;
        let product = product.map(str::to_owned).or_else(|| letters(name));
        let product = product.ok_or("give the two letters of this repository with --product")?;
        let quoted = serde_json::to_string(name)?;
        format!(
            "# Undercar's names. Run `undercar codes --write` after a change here.\n\
             # The two letters start every code, and cannot change once there are notes.\n\
             name = {quoted}\nproduct = \"{product}\"\nnotes = \"{folder}\"\n\n\
             # Topics of this repository. System 00 is built in and enough to begin with.\n\
             # [systems]\n# 01 = \"short-name\"\n\n\
             # [components]\n# 01-01-01 = {{ name = \"Topic\", holds = \"what belongs here, in one sentence\", status = \"proposed\" }}\n"
        )
    };
    let config = Config::parse(&raw)?;
    plan.set(CONFIG, None, Some(raw));
    let codes = config.codes_path();
    let old = plan.read(&codes)?;
    plan.set(&codes, old, Some(config.list()));

    let agents = plan.read("AGENTS.md")?;
    let mut text = agents.clone().unwrap_or_default();
    if !text.is_empty() {
        text = text.trim_end().to_owned() + "\n\n";
    }
    text += &marked(&AGENTS.replace("{notes}", &config.notes));
    plan.set("AGENTS.md", agents, Some(text));

    let claude = plan.read("CLAUDE.md")?;
    let same = |a, b| {
        fs::canonicalize(files.root().join(a)).ok() == fs::canonicalize(files.root().join(b)).ok()
    };
    let one_file = there("CLAUDE.md") && there("AGENTS.md") && same("CLAUDE.md", "AGENTS.md");
    if !one_file && !claude.as_ref().is_some_and(|t| t.contains("@AGENTS.md")) {
        let mut text = marked("@AGENTS.md\n");
        if let Some(old) = &claude {
            text = format!("{text}\n{old}");
        }
        plan.set("CLAUDE.md", claude, Some(text));
    }

    if clients.contains(&"claude") {
        let (path, entry) = JSON;
        let old = plan.read(path)?;
        match add_json(old.as_deref(), entry) {
            Some(new) => plan.set(path, old, Some(new)),
            None => plan
                .says
                .push(format!("Add this to {path} by hand:{entry}")),
        }
        plan.says
            .push("Claude Code asks once whether to use the server in .mcp.json.".into());
    }
    if clients.contains(&"codex") {
        let (path, entry) = TOML;
        let old = plan.read(path)?;
        let mut new = old.clone().unwrap_or_default();
        if !new.is_empty() {
            new = new.trim_end().to_owned() + "\n\n";
        }
        new += entry;
        match new.parse::<toml_edit::DocumentMut>() {
            Ok(_) => plan.set(path, old, Some(new)),
            Err(_) => plan
                .says
                .push(format!("Add this to {path} by hand:\n{entry}")),
        }
        plan.says
            .push("Codex reads .codex/config.toml only in a project you trust.".into());
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    if !std::env::split_paths(&path).any(|p| p.join("undercar").is_file()) {
        plan.says.push(
            "The clients start a program named undercar, and none is on your PATH. Install it with cargo install --locked --path FOLDER, from Undercar's own repository.".into(),
        );
    }
    if config.components.keys().all(|c| c.starts_with("00-")) {
        plan.says.push(format!(
            "Next, ask an agent to propose topics in {CONFIG}. It has to read the code to name them, so init does not guess."
        ));
    }
    Ok(plan)
}

/// Adds an entry without touching the rest of the file. `None` if that is not possible.
fn add_json(old: Option<&str>, entry: &str) -> Option<String> {
    let Some(old) = old else {
        return Some(format!("{{\n  \"mcpServers\": {{{entry}\n  }}\n}}\n"));
    };
    let mut want: serde_json::Value = serde_json::from_str(old).ok()?;
    let servers = want.get_mut("mcpServers")?.as_object_mut()?;
    let comma = if servers.is_empty() { "" } else { "," };
    let ours: serde_json::Value = serde_json::from_str(&format!("{{{entry}}}")).ok()?;
    if servers
        .insert("undercar".into(), ours["undercar"].clone())
        .is_some()
    {
        return None;
    }
    let at = old.find("\"mcpServers\"")?;
    let at = at + old[at..].find('{')? + 1;
    let new = format!("{}{entry}{comma}{}", &old[..at], &old[at..]);
    (serde_json::from_str::<serde_json::Value>(&new).ok()? == want).then_some(new)
}

/// Takes out exactly what `init` put in. `None` if it was changed since.
fn cut(text: &str, entry: &str) -> Option<String> {
    let with_comma = format!("{entry},");
    let entry = if text.contains(&with_comma) {
        &with_comma
    } else {
        entry
    };
    let (before, after) = text.split_once(entry)?;
    Some(format!("{before}{after}"))
}

/// Plans what takes Undercar out. The notes stay unless `notes` is set.
pub fn remove(files: &Snapshot, notes: bool) -> Result<Plan> {
    let mut plan = Plan::new(files.root());
    for path in ["AGENTS.md", "CLAUDE.md"] {
        let Some(old) = plan.read(path)? else {
            continue;
        };
        let Some((start, end)) = part(&old) else {
            continue;
        };
        let (before, after) = (old[..start].trim_end(), old[end..].trim_start_matches('\n'));
        let rest = match (before.is_empty(), after.is_empty()) {
            (true, _) => after.to_owned(),
            (false, true) => format!("{before}\n"),
            (false, false) => format!("{before}\n\n{after}"),
        };
        plan.set(path, Some(old), Some(rest).filter(|r| !r.is_empty()));
    }
    let path = JSON.0;
    if let Some(old) = plan.read(path)? {
        let parsed = serde_json::from_str::<serde_json::Value>(&old).ok();
        let has = parsed.is_some_and(|v| v["mcpServers"].get("undercar").is_some());
        let own = add_json(None, JSON.1).as_ref() == Some(&old);
        match cut(&old, JSON.1) {
            _ if own => plan.set(path, Some(old), None),
            Some(new) if serde_json::from_str::<serde_json::Value>(&new).is_ok() => {
                plan.set(path, Some(old), Some(new));
            }
            _ if has => plan.says.push(format!(
                "Remove undercar from {path} by hand. It was edited."
            )),
            _ => {}
        }
    }
    let path = TOML.0;
    if let Some(old) = plan.read(path)? {
        let parsed = old.parse::<toml_edit::DocumentMut>().ok();
        let servers = parsed.as_ref().and_then(|d| d.get("mcp_servers"));
        let has = servers.and_then(|s| s.get("undercar")).is_some();
        match cut(&old, TOML.1) {
            Some(new) => {
                let new = new.trim_end();
                let new = (!new.is_empty()).then(|| format!("{new}\n"));
                plan.set(path, Some(old), new);
            }
            None if has => plan.says.push(format!(
                "Remove undercar from {path} by hand. It was edited."
            )),
            None => {}
        }
    }

    let config = match (plan.read(CONFIG)?, mine(files)) {
        (Some(raw), _) => {
            plan.set(CONFIG, Some(raw.clone()), None);
            Some((Config::parse(&raw)?, raw))
        }
        (None, Some((path, raw))) if notes => {
            plan.set(path, Some(raw.to_owned()), None);
            Some((Config::parse(raw)?, raw.to_owned()))
        }
        _ => None,
    };
    if let Some((config, raw)) = config {
        let inside = format!("{}/", config.notes);
        let own = |p: &&String| p.starts_with(&inside) && Code::of_file(p).is_some();
        let own: BTreeSet<_> = files.files.keys().filter(own).collect();
        let codes = config.codes_path();
        if notes || own.is_empty() {
            let new: Vec<_> = own
                .iter()
                .filter(|p| files.files[**p].uncommitted)
                .collect();
            if let Some(first) = new.first() {
                return Err(format!(
                    "{} not committed, such as {first}. Git could not bring them back",
                    match new.len() {
                        1 => "1 note file is".to_owned(),
                        n => format!("{n} note files are"),
                    }
                )
                .into());
            }
            let index = Index::build(files);
            let into = |p: &&String| {
                index
                    .to(p)
                    .any(|l| !own.contains(&l.from) && l.from != codes)
            };
            let cited = own.iter().filter(|p| into(p)).count();
            if cited > 0 {
                plan.says.push(format!(
                    "Files outside {inside} link to {} of these notes. Those links will lead nowhere.",
                    cited
                ));
            }
            for path in &own {
                plan.set(path, Some(String::new()), None);
            }
            if let Some(old) = plan.read(&codes)? {
                plan.set(&codes, Some(old), None);
            }
        } else {
            plan.set(&format!("{inside}{SAVED}"), None, Some(raw));
            plan.says.push(format!(
                "{} in {inside} with their list of topics. undercar init continues with them, and undercar remove --notes deletes them.",
                match own.len() {
                    1 => "1 note file stays".to_owned(),
                    n => format!("{n} note files stay"),
                }
            ));
        }
    }
    if plan.changes.is_empty() && plan.says.is_empty() {
        return Err("Undercar is not set up here".into());
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_letters_come_from_the_name() {
        for (name, want) in [
            ("unset-sh/undercar", Some("UN")),
            ("unset-sh/agent-kit", Some("AK")),
            ("a/b.c-d", Some("BC")),
            ("x/y", None),
            ("x/été", None),
            ("x/42", None),
        ] {
            assert_eq!(letters(name).as_deref(), want, "{name}");
        }
    }

    #[test]
    fn an_mcp_entry_goes_in_and_out_without_a_trace() {
        for old in [
            "{\"mcpServers\":{}}",
            "{\n\t\"mcpServers\": {\n\t\t\"a\": {\"command\": \"b\"}\n\t}\n}\n",
            "{ \"x\": [1], \"mcpServers\" : { \"a\": {} } }",
        ] {
            let new = add_json(Some(old), JSON.1).unwrap();
            assert_eq!(cut(&new, JSON.1).as_deref(), Some(old));
        }
        for odd in [
            "",
            "[]",
            "{\"other\": 1}",
            "{\"mcpServers\": {\"undercar\": {}}}",
            "{\"a\": {\"mcpServers\": {}}, \"mcpServers\": {}}",
        ] {
            assert_eq!(add_json(Some(odd), JSON.1), None, "{odd}");
        }
    }
}
