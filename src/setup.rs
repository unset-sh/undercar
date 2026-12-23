//! Sets Undercar up in a repository, and takes it out again.
//! Both work out every change first, so a person can read them before anything is written.
use crate::{
    Result,
    codes::{Code, Config},
    hooks,
    links::{Index, Source},
    report::count,
    snapshot::Snapshot,
    tools::{self, TOOLS},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

const CONFIG: &str = ".undercar.toml";
/// Where `remove` leaves the config beside notes that stay, so that `init` can continue.
const SAVED: &str = "saved-undercar.toml";
const START: &str = "<!-- undercar:start -->\n";
const END: &str = "<!-- undercar:end -->\n";
const CLAUDE: &str = "@AGENTS.md\n";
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

/// The hooks file of each client. Both use the same format and the same names.
const HOOKS: [(&str, &str); 2] = [
    ("claude", ".claude/settings.json"),
    ("codex", ".codex/hooks.json"),
];
/// Each event, and one line that runs `undercar hook` for it. Someone who has not installed
/// Undercar gets no errors from it.
const EVENTS: [(&str, &str); 4] = [
    (
        "PreToolUse",
        "\n      { \"matcher\": \"^(Read|Edit|Write|NotebookEdit|Bash|apply_patch)$|^mcp__serena__\", \"hooks\": [{ \"type\": \"command\", \"command\": \"if command -v undercar >/dev/null; then undercar hook; fi\", \"timeout\": 20 }] }",
    ),
    (
        "UserPromptSubmit",
        "\n      { \"hooks\": [{ \"type\": \"command\", \"command\": \"if command -v undercar >/dev/null; then undercar hook; fi\", \"timeout\": 20 }] }",
    ),
    (
        "SessionStart",
        "\n      { \"matcher\": \"^compact$\", \"hooks\": [{ \"type\": \"command\", \"command\": \"if command -v undercar >/dev/null; then undercar hook; fi\", \"timeout\": 20 }] }",
    ),
    (
        // Tests may have to be built first. `undercar hook` stops them before this ends.
        "Stop",
        "\n      { \"hooks\": [{ \"type\": \"command\", \"command\": \"if command -v undercar >/dev/null; then undercar hook; fi\", \"timeout\": 150 }] }",
    ),
];
type Events = [(&'static str, &'static str)];

/// The events that this repository wants, or does not want.
fn events(config: &Config, wanted: bool) -> Vec<(&'static str, &'static str)> {
    let on = |name: &str| match name {
        "Stop" => config.finish,
        "UserPromptSubmit" => config.task,
        _ => config.file_open,
    };
    let events = EVENTS.into_iter();
    events.filter(|(name, _)| on(name) == wanted).collect()
}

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
    pub(crate) fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            changes: Vec::new(),
            says: Vec::new(),
        }
    }

    pub(crate) fn read(&self, path: &str) -> Result<Option<String>> {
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

    pub(crate) fn set(&mut self, path: &str, before: Option<String>, after: Option<String>) {
        if before != after {
            let path = path.to_owned();
            self.changes.push(Change {
                path,
                before,
                after,
            });
        }
    }

    pub(crate) fn say(&mut self, line: String) {
        self.says.push(line);
    }

    /// Whether there is nothing to write.
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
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
            let gap = if out.is_empty() { "" } else { "\n" };
            let _ = writeln!(out, "{gap}{line}");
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

fn agents_part(config: &Config) -> String {
    let text = AGENTS.replace("{notes}", &config.notes);
    marked(&text.replace("{tools}", &tools::lines(config)))
}

/// Plans the files of the tools that are set up, for these clients.
fn tool_files(plan: &mut Plan, config: &Config, clients: &[&str]) -> Result<()> {
    for tool in &TOOLS {
        let entries = tool.chosen(config);
        for (client, path, text) in tool.files(entries.unwrap_or_default()) {
            let old = plan.read(&path)?;
            let ours = old.as_deref().is_none_or(tools::is_ours);
            match entries {
                Some(_) if !clients.contains(&client) => {}
                Some(_) if ours => plan.set(&path, old, Some(text)),
                Some(_) => plan
                    .says
                    .push(format!("{path} is not from Undercar and stays as it is.")),
                None if ours => plan.set(&path, old, None),
                None => {}
            }
        }
    }
    Ok(())
}

/// The clients that Undercar was set up for, or all if it cannot tell.
fn clients(plan: &Plan) -> Result<Vec<&'static str>> {
    let mut found = Vec::new();
    for ((client, hooks), server) in HOOKS.into_iter().zip([JSON.0, TOML.0]) {
        let has = |path: &str| {
            Ok::<_, Box<dyn std::error::Error>>(
                plan.read(path)?.is_some_and(|t| t.contains("undercar")),
            )
        };
        if has(hooks)? || has(server)? {
            found.push(client);
        }
    }
    if found.is_empty() {
        found = HOOKS.map(|(client, _)| client).into();
    }
    Ok(found)
}

/// Plans to set up tools with the entries that a person agreed to.
pub fn adopt(files: &Snapshot, tools: BTreeMap<String, Vec<String>>) -> Result<Plan> {
    let names: Vec<_> = tools.keys().map(String::as_str).collect();
    change(files, &names, false, &tools)
}

/// Plans what sets existing tools up for agents, or takes them out again.
pub fn choose(files: &Snapshot, names: &[&str], out: bool) -> Result<Plan> {
    change(files, names, out, &BTreeMap::new())
}

fn change(
    files: &Snapshot,
    names: &[&str],
    out: bool,
    given: &BTreeMap<String, Vec<String>>,
) -> Result<Plan> {
    let mut plan = Plan::new(files.root());
    let raw = plan.read(CONFIG)?;
    let raw = raw.ok_or("Undercar is not set up here. Run undercar init")?;
    let mut config = Config::parse(&raw)?;
    for name in names {
        let tool = tools::find(name).ok_or_else(|| format!("there is no tool {name}"))?;
        if out {
            config.tools.remove(*name);
        } else if tool.chosen(&config).is_none() {
            let given = given.get(*name).cloned();
            let fits = given.unwrap_or_else(|| tool.fits(files));
            if fits.is_empty() {
                return Err(format!("{name} does not fit: no known project file is here").into());
            }
            config.tools.insert((*name).to_owned(), fits);
            plan.says.extend((tool.advice)(files));
        }
        if !out {
            let missing = tool.missing(tool.chosen(&config).unwrap_or_default());
            plan.says.extend(missing);
        }
    }
    let new = tools::write(&raw, &config.tools);
    Config::parse(&new)?;
    plan.set(CONFIG, Some(raw), Some(new));
    if let Some(old) = plan.read("AGENTS.md")?
        && let Some((start, end)) = part(&old)
    {
        let text = format!("{}{}{}", &old[..start], agents_part(&config), &old[end..]);
        plan.set("AGENTS.md", Some(old), Some(text));
    } else {
        plan.says.push(format!(
            "AGENTS.md has no section of Undercar, so add this by hand:\n{}",
            tools::lines(&config)
        ));
    }
    let clients = clients(&plan)?;
    tool_files(&mut plan, &config, &clients)?;
    if plan.changes.is_empty() {
        plan.says.push("Nothing to change.".into());
    }
    Ok(plan)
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

/// Whether CLAUDE.md is only another name of AGENTS.md.
fn one_file(root: &Path) -> bool {
    let real = |name| fs::canonicalize(root.join(name)).ok();
    real("CLAUDE.md").is_some_and(|claude| real("AGENTS.md") == Some(claude))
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
    text += &agents_part(&config);
    plan.set("AGENTS.md", agents, Some(text));

    let claude = plan.read("CLAUDE.md")?;
    if !one_file(files.root()) && !claude.as_ref().is_some_and(|t| t.contains("@AGENTS.md")) {
        let mut text = marked(CLAUDE);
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
    hooks_in(&mut plan, clients, &events(&config, true))?;
    tool_files(&mut plan, &config, clients)?;
    if config.tools.is_empty() && TOOLS.iter().any(|t| !t.fits(files).is_empty()) {
        plan.says
            .push("undercar tools and undercar hooks list what else fits this repository.".into());
    }
    if !tools::on_path("undercar") {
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

/// One event with nothing but our line, and a `hooks` object with nothing but our events.
fn event(name: &str, line: &str) -> String {
    format!("\n    \"{name}\": [{line}\n    ]")
}

fn all_hooks(events: &Events) -> String {
    let events: Vec<_> = events
        .iter()
        .map(|(name, line)| event(name, line))
        .collect();
    format!("\n  \"hooks\": {{{}\n  }}", events.join(","))
}

/// Puts an entry first in the object or list that the keys lead to.
fn put(text: &str, keys: &[&str], entry: &str) -> Option<String> {
    let mut at = 0;
    for key in keys {
        at += text[at..].find(&format!("\"{key}\""))?;
    }
    at += text[at..].find(['{', '['])? + 1;
    let empty = text[at..].trim_start().starts_with(['}', ']']);
    let comma = if empty { "" } else { "," };
    Some(format!("{}{entry}{comma}{}", &text[..at], &text[at..]))
}

/// Plans the hooks of these clients for these events.
fn hooks_in(plan: &mut Plan, clients: &[&str], events: &Events) -> Result<()> {
    let mut codex = false;
    for (client, path) in HOOKS.iter().filter(|(client, _)| clients.contains(client)) {
        let old = plan.read(path)?;
        let here = |name: &str| old.as_deref().is_some_and(|t| has_hook(t, name));
        let missing: Vec<_> = events.iter().filter(|e| !here(e.0)).copied().collect();
        if missing.is_empty() {
            continue;
        }
        codex |= *client == "codex";
        match add_hooks(old.as_deref(), &missing) {
            Some(new) => plan.set(path, old, Some(new)),
            None => plan.says.push(format!(
                "Add this to {path} by hand:{}",
                all_hooks(&missing)
            )),
        }
    }
    if codex {
        plan.says
            .push("Codex runs the hooks after you approve them once with /hooks, and again after they change.".into());
    }
    Ok(())
}

/// Plans to take the hooks for these events out of all clients.
fn hooks_out(plan: &mut Plan, events: &Events) -> Result<()> {
    for (_, path) in HOOKS {
        let Some(old) = plan.read(path)?.filter(|t| has_hooks(t)) else {
            continue;
        };
        let here = |events: &Events| -> Vec<_> {
            let here = events.iter().filter(|e| has_hook(&old, e.0));
            here.copied().collect()
        };
        let (out, all) = (here(events), here(&EVENTS));
        if out.is_empty() && !all.is_empty() {
            continue;
        }
        let new = cut_hooks(&old, &out);
        // Nothing is left of a file that `init` created. The order can differ from its own.
        let own = out == all && add_hooks(None, &all).as_ref() == Some(&old)
            || new.is_some() && new == add_hooks(None, &[]);
        match new {
            _ if own => plan.set(path, Some(old), None),
            Some(new) => plan.set(path, Some(old), Some(new)),
            None => plan.says.push(format!(
                "Remove undercar hook from {path} by hand. It was edited."
            )),
        }
    }
    Ok(())
}

/// Plans to turn what the clients run on or off: `task`, `file_open` or `finish`.
pub(crate) fn client_hooks(plan: &mut Plan, names: &[&str], on: bool) -> Result<()> {
    let raw = plan.read(CONFIG)?.ok_or("Undercar is not set up here")?;
    let mut config = Config::parse(&raw)?;
    for name in names {
        match *name {
            "finish" => config.finish = on,
            "task" => config.task = on,
            _ => config.file_open = on,
        }
    }
    // Being on is the usual state and needs no line.
    let mut body = String::new();
    for (name, on) in [
        ("task", config.task),
        ("file_open", config.file_open),
        ("finish", config.finish),
    ] {
        if !on {
            let _ = writeln!(body, "{name} = false");
        }
    }
    let head = "# What runs by itself. `undercar hooks` lists all of it.\n[hooks]\n";
    let new = tools::section(&raw, head, &body);
    plan.set(CONFIG, Some(raw), Some(new));
    if on {
        let clients = clients(plan)?;
        hooks_in(plan, &clients, &events(&config, true))
    } else {
        hooks_out(plan, &events(&config, false))
    }
}

fn has_hooks(text: &str) -> bool {
    text.contains("undercar hook")
}

fn has_hook(text: &str, event: &str) -> bool {
    let all: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    has_hooks(&all["hooks"][event].to_string())
}

/// Adds our hooks without touching the rest of the file. `None` if that is not possible.
fn add_hooks(old: Option<&str>, events: &Events) -> Option<String> {
    let old = old.unwrap_or("{\n}\n");
    let before: serde_json::Value = serde_json::from_str(old).ok()?;
    let mut want = before.clone();
    let hooks = want.as_object_mut()?;
    let hooks = hooks
        .entry("hooks")
        .or_insert_with(|| serde_json::json!({}));
    let hooks = hooks.as_object_mut()?;
    let mut new = match before.get("hooks") {
        Some(_) => old.to_owned(),
        None => put(old, &[], &all_hooks(events))?,
    };
    for (name, line) in events.iter().copied() {
        let list = hooks.entry(name).or_insert_with(|| serde_json::json!([]));
        list.as_array_mut()?
            .insert(0, serde_json::from_str(line).ok()?);
        new = match before.get("hooks").map(|h| h.get(name)) {
            Some(Some(_)) => put(&new, &["hooks", name], line)?,
            Some(None) => put(&new, &["hooks"], &event(name, line))?,
            None => new,
        };
    }
    // The text was edited by position, so make sure that it now says what it should.
    (serde_json::from_str::<serde_json::Value>(&new).ok()? == want).then_some(new)
}

/// Takes our hooks out. The largest part that is still as `init` wrote it goes first.
fn cut_hooks(old: &str, events: &Events) -> Option<String> {
    let mut new = cut(old, &all_hooks(events)).unwrap_or_else(|| old.to_owned());
    for (name, line) in events.iter().copied() {
        for part in [&event(name, line), line] {
            new = cut(&new, part).unwrap_or(new);
        }
    }
    let left = events.iter().any(|e| has_hook(&new, e.0));
    let good = !left && new != old && serde_json::from_str::<serde_json::Value>(&new).is_ok();
    good.then_some(new)
}

/// Takes out exactly what `init` put in. `None` if it was changed since.
fn cut(text: &str, entry: &str) -> Option<String> {
    let after = format!("{entry},");
    let before = format!(",{entry}");
    let with_comma = [&after, &before].into_iter().find(|e| text.contains(*e));
    let entry = with_comma.map_or(entry, String::as_str);
    let (before, after) = text.split_once(entry)?;
    Some(format!("{before}{after}"))
}

/// Plans what brings an existing setup up to this version of Undercar.
pub fn upgrade(files: &Snapshot) -> Result<Plan> {
    let config = files.config.as_ref();
    let config = config.ok_or("Undercar is not set up here. Run undercar init")?;
    let mut plan = Plan::new(files.root());
    let parts = [
        ("AGENTS.md", agents_part(config)),
        ("CLAUDE.md", marked(CLAUDE)),
    ];
    for (path, new) in parts {
        // As a link, CLAUDE.md would lose the instructions that AGENTS.md just got.
        if path == "CLAUDE.md" && one_file(files.root()) {
            continue;
        }
        // A section that a person took out stays out.
        if let Some(old) = plan.read(path)?
            && let Some((start, end)) = part(&old)
        {
            let text = format!("{}{new}{}", &old[..start], &old[end..]);
            plan.set(path, Some(old), Some(text));
        }
    }
    let codes = config.codes_path();
    let old = plan.read(&codes)?;
    plan.set(&codes, old, Some(config.list()));
    let clients = clients(&plan)?;
    tool_files(&mut plan, config, &clients)?;
    // Only a client that already runs the hook gets what is new.
    let runs = |(_, path): &(&str, &str)| {
        let text = plan.read(path).ok().flatten();
        text.is_some_and(|t| has_hooks(&t))
    };
    let running: Vec<_> = HOOKS.into_iter().filter(runs).map(|h| h.0).collect();
    hooks_out(&mut plan, &events(config, false))?;
    hooks_in(&mut plan, &running, &events(config, true))?;
    if plan.changes.is_empty() {
        plan.says.push("This setup is already up to date.".into());
    }
    Ok(plan)
}

/// Says whether Undercar works here, and what to do about each part that does not.
/// It has to answer in a broken setup too, so no part stops the others.
pub fn status(root: &Path) -> String {
    let plan = Plan::new(root);
    let mut out = format!(
        "undercar {} in {}\n",
        env!("CARGO_PKG_VERSION"),
        root.display()
    );
    let mut say = |good: bool, what: &str| {
        let _ = writeln!(out, "  {} {what}", if good { "ok     " } else { "missing" });
    };
    let config = match plan.read(CONFIG) {
        Ok(Some(raw)) => match Config::parse(&raw) {
            Ok(config) => {
                say(
                    true,
                    &format!("settings in {CONFIG}, codes start with {}", config.product),
                );
                Some(config)
            }
            Err(e) => {
                say(false, &format!("readable settings: {e}"));
                None
            }
        },
        Ok(None) => {
            say(
                false,
                "settings. Run undercar init. search, read, links and check work without",
            );
            None
        }
        Err(e) => {
            say(false, &format!("readable settings: {e}"));
            None
        }
    };
    if let Some(config) = &config {
        let old = "run undercar upgrade";
        let codes = config.codes_path();
        let list = plan.read(&codes).ok().flatten();
        match list.is_some_and(|t| t == config.list()) {
            true => say(true, &format!("list of topics in {codes}")),
            false => say(false, &format!("current list of topics in {codes}, {old}")),
        }
        let agents = plan.read("AGENTS.md").ok().flatten().unwrap_or_default();
        match part(&agents).map(|(a, b)| agents[a..b] == agents_part(config)) {
            Some(true) => say(true, "instructions in AGENTS.md"),
            Some(false) => say(false, &format!("current instructions in AGENTS.md, {old}")),
            None => say(
                false,
                "instructions in AGENTS.md. undercar remove, then init, adds them",
            ),
        }
        for tool in &TOOLS {
            let Some(entries) = tool.chosen(config) else {
                continue;
            };
            say(
                true,
                &format!("{} for agents: {}", tool.name, entries.join(", ")),
            );
            for line in tool.missing(entries) {
                say(false, &format!("a program for it: {line}"));
            }
            let there = clients(&plan).unwrap_or_default();
            for (client, path, text) in tool.files(entries) {
                if there.contains(&client) && plan.read(&path).ok().flatten() != Some(text) {
                    say(false, &format!("current {path}, {old}"));
                }
            }
        }
        let claude = plan.read("CLAUDE.md").ok().flatten();
        let loads = claude.is_some_and(|t| t.contains("@AGENTS.md") || part(&t).is_some());
        match loads {
            true => say(true, "CLAUDE.md loads them"),
            false => say(false, "line in CLAUDE.md that loads AGENTS.md"),
        }
    }
    match cfg!(feature = "mcp") {
        true => say(true, "MCP server in this program"),
        false => say(
            false,
            "MCP server in this program. It was built without the mcp feature",
        ),
    }
    let json = plan.read(JSON.0).ok().flatten();
    let json = json.and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let json = json.is_some_and(|v| v["mcpServers"].get("undercar").is_some());
    say(json, &format!("entry for Claude Code in {}", JSON.0));
    let toml = plan.read(TOML.0).ok().flatten();
    let toml = toml.and_then(|t| t.parse::<toml_edit::DocumentMut>().ok());
    let toml = toml.is_some_and(|d| {
        let servers = d.get("mcp_servers");
        servers.and_then(|s| s.get("undercar")).is_some()
    });
    say(toml, &format!("entry for Codex in {}", TOML.0));
    let wanted = config.as_ref().map_or(EVENTS.into(), |c| events(c, true));
    let wants = |name| wanted.iter().any(|e| e.0 == name);
    if !wants("PreToolUse") {
        say(true, "notes on opening a file are turned off");
    }
    if !wants("UserPromptSubmit") {
        say(true, "the text at the start of a task is turned off");
    }
    if !wants("Stop") {
        say(true, "the check when an agent finishes is turned off");
    }
    for (client, path) in HOOKS.into_iter().filter(|_| !wanted.is_empty()) {
        let has = plan.read(path).ok().flatten();
        let client = if client == "claude" {
            "Claude Code"
        } else {
            "Codex"
        };
        say(
            has.is_some_and(|t| wanted.iter().all(|e| has_hook(&t, e.0))),
            &format!("hooks for {client} in {path}"),
        );
    }
    match tools::on_path("undercar") {
        true => say(
            true,
            "undercar is on the PATH, where the clients look for it",
        ),
        false => say(false, "undercar on the PATH, where the clients look for it"),
    }
    // `new`, `move` and the older search need an option of newer versions.
    match crate::git(&["--version"]) {
        Ok(_) => say(true, "a Git that is new enough"),
        Err(_) => say(false, "a Git that knows --no-lazy-fetch, 2.45 or newer"),
    }
    out += "\nThere is no index to refresh. Every call reads the files as they are.\n";
    out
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
    hooks_out(&mut plan, &EVENTS)?;
    hooks::remove(&mut plan)?;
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

    for tool in &TOOLS {
        for (_, path, _) in tool.files(&[]) {
            let old = plan.read(&path)?.filter(|t| tools::is_ours(t));
            plan.set(&path, old, None);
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
    fn hooks_go_in_and_out_without_a_trace() {
        for old in [
            "{}",
            "{\n}\n",
            "{\n  \"model\": \"x\",\n  \"env\": { \"A\": \"b\" }\n}\n",
            "{\n\t\"hooks\": {\n\t\t\"PreToolUse\": [\n\t\t\t{ \"hooks\": [] }\n\t\t]\n\t}\n}\n",
            "{\"hooks\": {\"Stop\": [], \"PreToolUse\": [{\"hooks\": []}]}, \"x\": 1}",
            "{\"hooks\": {\"Notification\": [{\"hooks\": []}]}}",
        ] {
            let new = add_hooks(Some(old), &EVENTS).unwrap();
            let v: serde_json::Value = serde_json::from_str(&new).unwrap();
            for (name, _) in EVENTS {
                let ours = v["hooks"][name][0]["hooks"][0]["command"].as_str();
                assert!(has_hooks(ours.unwrap()), "{new}");
            }
            assert_eq!(cut_hooks(&new, &EVENTS).as_deref(), Some(old));
        }
        for odd in [
            "",
            "[]",
            "{\"hooks\": []}",
            "{\"hooks\": {\"PreToolUse\": 1}}",
            "{\"a\": {\"hooks\": {}}, \"hooks\": {}}",
        ] {
            assert_eq!(add_hooks(Some(odd), &EVENTS), None, "{odd}");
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
