//! Sets Undercar up in a repository, and takes it out again.
//! Both work out every change first, so a person can read them before anything is written.
use crate::{
    Result,
    codes::{Code, Config, TYPES},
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
const INSTALL: &str = "cargo install --locked --git https://github.com/unset-sh/undercar";
const CLAUDE: &str = "@AGENTS.md\n";
const AGENTS: &str = include_str!("templates/agents.txt");
/// Added when the notes are in the same branch. The start hook sends an agent without Undercar here.
const SAME_BRANCH: &str = "- **Without Undercar,** search `{notes}/` for the path of a file before you change it, and read the notes that name it.\n";
/// Added when the notes have branches of their own. The last line has to work without Undercar.
const OWN_BRANCH: &str = include_str!("templates/own-branch.txt");

/// The hooks file of each client. Both use the same format and the same names.
const HOOKS: [(&str, &str); 2] = [
    ("claude", ".claude/settings.json"),
    ("codex", ".codex/hooks.json"),
];
/// Each event, and one line that runs `undercar hook` for it. Someone who has not installed
/// Undercar gets no errors from it, and one message when a session starts.
const EVENTS: [(&str, &str); 5] = [
    (
        "PreToolUse",
        "\n      { \"matcher\": \"^(Read|Edit|Write|NotebookEdit|Bash|apply_patch)$|^mcp__serena__\", \"hooks\": [{ \"type\": \"command\", \"command\": \"if command -v undercar >/dev/null; then undercar hook; fi\", \"timeout\": 20 }] }",
    ),
    (
        "PostToolUse",
        "\n      { \"matcher\": \"^Bash$\", \"hooks\": [{ \"type\": \"command\", \"command\": \"if command -v undercar >/dev/null; then undercar hook; fi\", \"timeout\": 20 }] }",
    ),
    (
        "UserPromptSubmit",
        "\n      { \"hooks\": [{ \"type\": \"command\", \"command\": \"if command -v undercar >/dev/null; then undercar hook; fi\", \"timeout\": 20 }] }",
    ),
    ("SessionStart", include_str!("templates/session-start.txt")),
    (
        // Tests may have to be built first. `undercar hook` stops them before this ends.
        "Stop",
        "\n      { \"hooks\": [{ \"type\": \"command\", \"command\": \"if command -v undercar >/dev/null; then undercar hook; fi\", \"timeout\": 150 }] }",
    ),
];
/// How earlier versions wrote the line for a session start. It said nothing without Undercar.
const OLD_START: &str = "\n      { \"matcher\": \"^compact$\", \"hooks\": [{ \"type\": \"command\", \"command\": \"if command -v undercar >/dev/null; then undercar hook; fi\", \"timeout\": 20 }] }";
type Events = [(&'static str, &'static str)];

/// The events that this repository wants, or does not want.
fn events(config: &Config, wanted: bool) -> Vec<(&'static str, &'static str)> {
    let on = |name: &str| match name {
        "Stop" => config.finish,
        "UserPromptSubmit" => config.task,
        // Whoever lacks Undercar misses all of them, and hears that from this one.
        "SessionStart" => config.task || config.file_open || config.finish,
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

    /// The text of a file, with what this plan already changes in it.
    pub(crate) fn read(&self, path: &str) -> Result<Option<String>> {
        if let Some(c) = self.changes.iter().find(|c| c.path == path) {
            return Ok(c.after.clone());
        }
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
        if let Some(c) = self.changes.iter_mut().find(|c| c.path == path) {
            c.after = after;
            self.changes.retain(|c| c.before != c.after);
        } else if before != after {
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
        let folder = |c: &Change| c.path.rsplit_once('/').map_or("", |(f, _)| f).to_owned();
        // New files in one folder, such as the templates, are one thing to a person.
        let mut new: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for c in self.changes.iter().filter(|c| c.before.is_none()) {
            new.entry(folder(c)).or_default().push(c);
        }
        new.retain(|folder, all| !folder.is_empty() && all.len() > 4);
        for c in &self.changes {
            if let Some(all) = new.get(&folder(c)).filter(|_| c.before.is_none()) {
                if all[0].path == c.path {
                    let names = all.iter().filter_map(|c| c.path.rsplit('/').next());
                    let names: Vec<_> = names.collect();
                    let _ = writeln!(
                        out,
                        "create {}/ with {} files: {}",
                        folder(c),
                        names.len(),
                        names.join(", ")
                    );
                }
                continue;
            }
            let word = match (&c.before, &c.after) {
                (None, _) => "create",
                (_, None) => "delete",
                _ => "change",
            };
            let _ = writeln!(out, "{word} {}", c.path);
            if c.after.is_none() {
                continue;
            }
            let all = differ(
                c.before.as_deref().unwrap_or_default(),
                c.after.as_deref().unwrap_or_default(),
            );
            // Of a new file, the start says what it is.
            let most = if c.before.is_none() { 15 } else { 30 };
            for line in all.iter().take(most) {
                // The line of a hook can be longer than a screen.
                let short: String = line.trim_end().chars().take(200).collect();
                let more = if short.len() < line.trim_end().len() {
                    " …"
                } else {
                    ""
                };
                let _ = writeln!(out, "{short}{more}");
            }
            if all.len() > most {
                let _ = writeln!(out, "  and {}", count(all.len() - most, "more line"));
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

/// The lines that go and come, each with its sign. Between two places stands an empty line.
fn differ(old: &str, new: &str) -> Vec<String> {
    use gix::diff::blob::{Algorithm, InternedInput, diff_with_slider_heuristics};
    let mut input = InternedInput::default();
    // A line stays the same when only the end of the file gets one more.
    input.update_before(old.lines());
    input.update_after(new.lines());
    let diff = diff_with_slider_heuristics(Algorithm::Histogram, &input);
    let mut out = Vec::new();
    for hunk in diff.hunks() {
        if !out.is_empty() {
            out.push(String::new());
        }
        let line = |sign, token| format!("  {sign} {}", input.interner[token]);
        let gone = &input.before[hunk.before.start as usize..hunk.before.end as usize];
        let come = &input.after[hunk.after.start as usize..hunk.after.end as usize];
        out.extend(gone.iter().map(|t| line('-', *t)));
        out.extend(come.iter().map(|t| line('+', *t)));
    }
    out
}

/// Where Undercar's part of a file starts and ends.
fn part(text: &str) -> Option<(usize, usize)> {
    let start = text.find(START)?;
    let end = start + text[start..].find(END)? + END.len();
    Some((start, end))
}

fn marked(body: &str) -> String {
    // Formatters of Markdown put these empty lines there, and then the part would look outdated.
    format!("{START}\n{body}\n{END}")
}

fn agents_part(config: &Config) -> String {
    let own = match &config.branch {
        Some(prefix) => OWN_BRANCH.replace("{prefix}", prefix),
        None => SAME_BRANCH.to_owned(),
    };
    let text = AGENTS.replace("{branch}", &own);
    let text = text.replace("{notes}", &config.notes);
    marked(&text.replace("{tools}", &tools::lines(config)))
}

/// The clients that Undercar was set up for, or all if it cannot tell.
fn clients(plan: &Plan) -> Result<Vec<&'static str>> {
    let mut found = Vec::new();
    for (client, path) in HOOKS {
        if plan.read(path)?.is_some_and(|t| t.contains("undercar")) {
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
            let mut fits = given.unwrap_or_else(|| tool.fits(files));
            if fits.is_empty() {
                fits.extend(tool.asked.map(str::to_owned));
            }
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
    if !plan.changes.is_empty() {
        plan.says.extend(tools::format(files));
    }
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

/// Where a repository already keeps its decisions or plans: folders and files with a usual name,
/// those of tools for it, and headings in the instructions for agents.
fn kept(files: &Snapshot) -> Vec<String> {
    const FOLDERS: [&str; 6] = [
        "adr",
        "adrs",
        "decisions",
        "decision-records",
        "architecture-decisions",
        "rfcs",
    ];
    /// These say something only below a folder for documents.
    const DOCS: [&str; 4] = ["rfc", "plans", "proposals", "design-decisions"];
    const FILES: [&str; 5] = [
        "decisions.md",
        "decision-log.md",
        "adr.md",
        "plan.md",
        "plans.md",
    ];
    const TOOLS: [(&str, &str); 7] = [
        (".beads/", "Beads"),
        (".taskmaster/", "Task Master"),
        (".specify/", "Spec Kit"),
        (".kiro/specs/", "Kiro"),
        (".cursor/plans/", "Cursor"),
        ("openspec/", "OpenSpec"),
        ("backlog/config.yml", "Backlog.md"),
    ];
    let mut out = BTreeSet::new();
    for path in files.files.keys() {
        if let Some((at, name)) = TOOLS.iter().find(|(at, _)| path.starts_with(at)) {
            out.insert(format!("{at} ({name})"));
            continue;
        }
        let parts: Vec<_> = path
            .split('/')
            .map(|p| p.to_ascii_lowercase().replace('_', "-"))
            .collect();
        let Some((name, folders)) = parts.split_last() else {
            continue;
        };
        let text = [".md", ".mdx", ".rst", ".adoc", ".txt"];
        // A test can hold a copy of one, and a site or a game can have such data.
        let other = |f: &String| {
            let parts = ["test", "example", "fixture", "sample", "template"];
            let whole = [
                "vendor",
                "third-party",
                "node-modules",
                "content",
                "data",
                "src",
            ];
            parts.iter().any(|p| f.contains(p)) || whole.contains(&f.as_str())
        };
        if !text.iter().any(|end| name.ends_with(end)) || folders.iter().any(other) {
            continue;
        }
        let docs = |at: usize| {
            folders[..at]
                .iter()
                .any(|f| ["docs", "doc"].contains(&f.as_str()))
        };
        let own = |(at, f): (usize, &String)| {
            FOLDERS.contains(&f.as_str()) || docs(at) && DOCS.contains(&f.as_str())
        };
        let record = name
            .strip_prefix("adr-")
            .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
        if let Some(at) = folders.iter().enumerate().position(own) {
            let real: Vec<_> = path.split('/').take(at + 1).collect();
            out.insert(format!("{}/", real.join("/")));
        } else if record {
            out.insert(
                path.rsplit_once('/')
                    .map_or(path.clone(), |(f, _)| format!("{f}/")),
            );
        } else if FILES.contains(&name.as_str()) && folders.len() < 2 {
            out.insert(path.clone());
        }
    }
    for path in ["AGENTS.md", "CLAUDE.md"] {
        let mut code = false;
        for (n, line) in files.text(path).unwrap_or_default().lines().enumerate() {
            code ^= line.trim_start().starts_with("```");
            let low = line.to_lowercase();
            let about = ["decisions", "decision record", "decision log"];
            if !code && line.starts_with('#') && about.iter().any(|a| low.contains(a)) {
                let title = line.trim_start_matches('#').trim();
                out.insert(format!("{path}:{} (\"{title}\")", n + 1));
                break;
            }
        }
    }
    out.into_iter().collect()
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
    let saved = mine(files);
    let fresh = saved.is_none();
    let raw = if let Some((path, saved)) = saved {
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
    templates_in(&mut plan, &config)?;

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

    hooks_in(&mut plan, clients, &events(&config, true))?;
    let kept = kept(files);
    if !kept.is_empty() {
        let more = match kept.len() {
            0..=5 => String::new(),
            many => format!(" and {}", count(many - 5, "more place")),
        };
        plan.says.push(format!(
            "This repository may already keep decisions or plans: {}{more}. Undercar tells agents to save theirs in {}/. Choose where new ones go and write it in AGENTS.md, outside Undercar's section, or agents get two answers.",
            kept[..kept.len().min(5)].join(", "),
            config.notes
        ));
    }
    if config.tools.is_empty() && TOOLS.iter().any(|t| !t.fits(files).is_empty()) {
        plan.says
            .push("undercar tools and undercar hooks list what else fits this repository.".into());
    }
    plan.says.extend(tools::format(files));
    if !tools::on_path("undercar") {
        plan.says.push(
            "The clients start a program named undercar, and none is on your PATH. Install it with cargo install --locked --path FOLDER, from Undercar's own repository.".into(),
        );
    }
    if fresh {
        plan.says.push(
            "Next, let an agent explore this repository once: undercar skill explore-repository. The agent asks you first, installs what the project needs, runs its tests on unchanged code, which can take minutes, and shows you what it would save.".into(),
        );
    }
    Ok(plan)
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
        let now = old.as_deref().map(renew);
        let here = |name: &str| now.as_deref().is_some_and(|t| has_hook(t, name));
        let missing: Vec<_> = events.iter().filter(|e| !here(e.0)).copied().collect();
        if missing.is_empty() && now == old {
            continue;
        }
        codex |= *client == "codex";
        match add_hooks(now.as_deref(), &missing) {
            Some(new) => {
                if old.as_deref().is_some_and(others) {
                    plan.says
                        .push(format!("The other hooks in {path} stay as they are."));
                }
                plan.set(path, old, Some(new));
            }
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
        let now = renew(&old);
        let here = |events: &Events| -> Vec<_> {
            let here = events.iter().filter(|e| has_hook(&now, e.0));
            here.copied().collect()
        };
        let (out, all) = (here(events), here(&EVENTS));
        if out.is_empty() && !all.is_empty() {
            continue;
        }
        let new = cut_hooks(&now, &out);
        // Nothing is left of a file that `init` created. The order can differ from its own.
        let own = out == all && add_hooks(None, &all).as_ref() == Some(&now)
            || new.is_some() && new == add_hooks(None, &[])
            // After a formatter, the text can't tell who made the file.
            || new.as_ref().is_some_and(|n| {
                serde_json::from_str(n).is_ok_and(|v: serde_json::Value| v == serde_json::json!({}))
                    && add_hooks(Some(n), &all).as_ref() != Some(&now)
            });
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

/// The text with the line of an earlier version replaced by that of this one.
fn renew(text: &str) -> String {
    let new = EVENTS.iter().find(|e| e.0 == "SessionStart");
    text.replace(OLD_START, new.map_or(OLD_START, |e| e.1))
}

fn has_hooks(text: &str) -> bool {
    text.contains("undercar hook")
}

/// Whether a file runs hooks that are not Undercar's.
fn others(text: &str) -> bool {
    let all: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let events = all["hooks"].as_object().into_iter().flatten();
    let mut entries = events.filter_map(|(_, list)| list.as_array()).flatten();
    entries.any(|entry| !has_hooks(&entry.to_string()))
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
    let mut new = old.to_owned();
    let mut left = true;
    for cut in [cut, cut_formatted] {
        if !left {
            break;
        }
        new = cut(&new, &all_hooks(events)).unwrap_or(new);
        for (name, line) in events.iter().copied() {
            for part in [&event(name, line), line] {
                new = cut(&new, part).unwrap_or(new);
            }
        }
        left = events.iter().any(|e| has_hook(&new, e.0));
    }
    let good = !left && new != old && serde_json::from_str::<serde_json::Value>(&new).is_ok();
    good.then_some(new)
}

/// Takes out exactly what `init` put in. `None` if it was changed since.
fn cut(text: &str, entry: &str) -> Option<String> {
    let with_comma = commas(entry).into_iter().find(|e| text.contains(e));
    let (before, after) = text.split_once(with_comma.as_deref().unwrap_or(entry))?;
    Some(format!("{before}{after}"))
}

/// The same after a formatter, which only moves spaces and lines.
fn cut_formatted(text: &str, entry: &str) -> Option<String> {
    let with_comma = commas(entry).iter().find_map(|e| spaced(text, e));
    let (start, end) = with_comma.or_else(|| spaced(text, entry))?;
    Some(format!("{}{}", text[..start].trim_end(), &text[end..]))
}

fn commas(entry: &str) -> [String; 2] {
    [format!("{entry},"), format!(",{entry}")]
}

/// Where some JSON is in a text, whatever the space between its parts.
fn spaced(text: &str, entry: &str) -> Option<(usize, usize)> {
    fn parts(text: &str) -> impl Iterator<Item = (usize, char)> {
        let (mut inside, mut escaped) = (false, false);
        text.char_indices().filter(move |(_, c)| {
            let kept = inside || !c.is_whitespace();
            inside ^= *c == '"' && !escaped;
            escaped = inside && *c == '\\' && !escaped;
            kept
        })
    }
    let want: Vec<_> = parts(entry).collect();
    let all: Vec<_> = parts(text).collect();
    let same = |w: &&[(usize, char)]| w.iter().map(|p| p.1).eq(want.iter().map(|p| p.1));
    let found = all.windows(want.len().max(1)).find(same)?;
    let (last, c) = found.last()?;
    Some((found[0].0, last + c.len_utf8()))
}

/// Plans to write the templates that are missing. Those that people changed stay as they are.
fn templates_in(plan: &mut Plan, config: &Config) -> Result<()> {
    for kind in TYPES {
        let path = config.template_path(kind);
        if plan.read(&path)?.is_none() {
            plan.set(&path, None, Some(kind.template.to_owned()));
        }
    }
    Ok(())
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
    if config.branch.is_none() {
        let codes = config.codes_path();
        let old = plan.read(&codes)?;
        plan.set(&codes, old, Some(config.list()));
        templates_in(&mut plan, config)?;
    }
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
                for name in &config.unknown {
                    say(
                        false,
                        &format!("a setting called {name}, so that line in {CONFIG} does nothing"),
                    );
                }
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
        let wrong = |part| crate::sync::mode(root, Some(config), part).err();
        let wrong: BTreeSet<_> = crate::sync::PARTS
            .into_iter()
            .filter_map(wrong)
            .map(|e| e.to_string())
            .collect();
        for e in wrong {
            say(false, &format!("sending and fetching, because {e}"));
        }
        for (good, what) in crate::branch::status(root, config) {
            say(good, &what);
        }
        match list.is_some_and(|t| t == config.list()) {
            false if config.branch.is_some() => {
                say(
                    false,
                    &format!("current list of topics in {codes}, run undercar sync"),
                );
            }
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
        }
        let claude = plan.read("CLAUDE.md").ok().flatten();
        let loads = claude.is_some_and(|t| t.contains("@AGENTS.md") || part(&t).is_some());
        match loads {
            true => say(true, "CLAUDE.md loads them"),
            false => say(
                false,
                "line in CLAUDE.md that loads AGENTS.md. Add @AGENTS.md there",
            ),
        }
    }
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
        let has = has.filter(|t| has_hooks(t));
        let current = |t: &String| renew(t) == *t && wanted.iter().all(|e| has_hook(t, e.0));
        let (good, words) = match has {
            Some(t) if current(&t) => (true, format!("hooks for {client} in {path}")),
            Some(_) => (
                false,
                format!("current hooks for {client} in {path}, run undercar upgrade"),
            ),
            None => (
                false,
                format!("hooks for {client} in {path}. undercar remove, then init, adds them"),
            ),
        };
        say(good, &words);
    }
    match tools::on_path("undercar") {
        true => say(
            true,
            "undercar is on the PATH, where the clients look for it",
        ),
        false => say(
            false,
            &format!(
                "undercar on the PATH, where the clients look for it. To install it: {INSTALL}"
            ),
        ),
    }
    // An older Git cannot be told to leave missing objects alone.
    match crate::git(&["--version"]) {
        Ok(_) => say(true, "a Git that is new enough"),
        Err(_) => say(false, "Git 2.45 or newer, which a partial clone needs"),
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
    hooks_out(&mut plan, &EVENTS)?;
    hooks::remove(&mut plan)?;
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
    if let Some((config, _)) = config.as_ref().filter(|(c, _)| c.branch.is_some()) {
        let prefix = config.branch.as_deref().unwrap_or_default();
        plan.says.push(format!(
            "The notes stay on the branches {prefix}/notes and {prefix}/rules. Once they are saved, git worktree remove --force {} takes the folder away.",
            config.notes
        ));
        for (path, line) in [(".gitignore", "/"), (".ignore", "!/")] {
            let line = format!("{line}{}/\n", config.notes);
            if let Some(old) = plan.read(path)? {
                let new = old.replacen(&line, "", 1);
                plan.set(path, Some(old), Some(new).filter(|n| !n.is_empty()));
            }
        }
    } else if let Some((config, raw)) = config {
        let inside = format!("{}/", config.notes);
        let own = |p: &&String| {
            p.starts_with(&inside) && Code::of_file(p).is_some()
                || config.is_guide(p)
                || config.is_skill(p)
        };
        let own: BTreeSet<_> = files.files.keys().filter(own).collect();
        let codes = config.codes_path();
        if notes || own.is_empty() {
            let templates = TYPES.iter().map(|t| (config.template_path(t), t.template));
            let templates: Vec<_> = templates
                .filter(|(p, _)| files.files.contains_key(p))
                .collect();
            let edited = templates
                .iter()
                .filter(|(p, own)| files.text(p) != Some(own));
            let edited = edited.map(|(p, _)| p);
            let new = own.iter().copied().chain(edited);
            let new: Vec<_> = new.filter(|p| files.files[*p].uncommitted).collect();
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
            for (path, _) in &templates {
                let old = plan.read(path)?;
                plan.set(path, old, None);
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
}
