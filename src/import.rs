//! Takes hooks and tools over from another repository, one by one, with a person's yes to each.
//! They are other people's commands, so a person sees what each runs before it is added.
use crate::{
    Result, connect,
    hooks::{self, Entry},
    links::Source,
    setup::{self, Plan},
    snapshot::Snapshot,
    tools,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    io::{BufRead, BufReader, Write as _},
};

/// The settings of a hook that are taken over. Any other is left out and named.
const KNOWN: [&str; 20] = [
    "id",
    "alias",
    "name",
    "description",
    "entry",
    "language",
    "language_version",
    "args",
    "additional_dependencies",
    "files",
    "exclude",
    "types",
    "types_or",
    "exclude_types",
    "pass_filenames",
    "always_run",
    "require_serial",
    "stages",
    "verbose",
    "priority",
];
/// Variables that clients set for the commands of their agents.
const AGENTS: [&str; 5] = [
    "CLAUDECODE",
    "CODEX_SANDBOX_NETWORK_DISABLED",
    "CODEX_THREAD_ID",
    "CURSOR_AGENT",
    "GEMINI_CLI",
];

enum Part {
    Hook(Entry),
    Tool(&'static str, Vec<String>),
}

/// Something that can be taken over, and what a person has to know first.
struct Offer {
    part: Part,
    title: String,
    about: Vec<String>,
}

/// The same for a text with several lines.
pub(crate) fn lines(text: &str) -> String {
    let line = |l: &str| l.split('\t').map(safe).collect::<Vec<_>>().join("\t");
    text.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

/// Text from elsewhere that cannot move the cursor or hide a part of itself.
fn safe(text: &str) -> String {
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{ad}' | '\u{e0000}'..='\u{e007f}')
    };
    let show = |c: char| match odd(c) {
        true => c.escape_unicode().to_string(),
        false => c.to_string(),
    };
    text.chars().map(show).collect()
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// What a hook runs, from its settings here and those of the repository that offers it.
fn command(hook: &Value, base: &Value) -> Vec<String> {
    let of = |key: &str| hook.get(key).or_else(|| base.get(key));
    let mut line = of("entry").map(text).unwrap_or_default();
    for arg in of("args").and_then(Value::as_array).into_iter().flatten() {
        let _ = write!(line, " {}", text(arg));
    }
    let mut out = vec![format!("runs: {}", safe(&line))];
    if let Some(language) = of("language") {
        out.push(format!("as: {}", safe(&text(language))));
    }
    let more =
        of("additional_dependencies").filter(|m| m.as_array().is_some_and(|m| !m.is_empty()));
    if let Some(more) = more {
        out.push(format!("installs also: {}", safe(&text(more))));
    }
    out
}

/// The hooks that a repository uses, and what of them cannot be taken over. Most hooks are only
/// named there, and what they run is in yet another repository.
fn offered(there: &Snapshot, here: &Snapshot, online: bool) -> Result<(Vec<Offer>, Vec<String>)> {
    let (mut offers, mut left) = (Vec::new(), Vec::new());
    let found = hooks::SETTINGS
        .iter()
        .find_map(|p| Some((*p, there.text(p)?)));
    let Some((path, raw)) = found else {
        left.push(format!(
            "{} has no settings of prek or pre-commit",
            there.name
        ));
        return Ok((offers, left));
    };
    let all = hooks::parse(path, raw)?;
    for key in ["files", "exclude", "default_language_version", "ci"] {
        if all.get(key).is_some() {
            left.push(format!(
                "{key} at the top of {path}, which applies to every hook there"
            ));
        }
    }
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    for repo in list(&all["repos"]) {
        let from = repo["repo"].as_str().unwrap_or_default();
        let used = list(&repo["hooks"]);
        let names: Vec<_> = used.iter().map(|h| safe(&text(&h["id"]))).collect();
        let names = names.join(", ");
        let (pinned, manifest) = match from {
            "local" | "builtin" => (None, Value::Null),
            "meta" => {
                left.push(format!(
                    "{names}, which only checks the settings themselves"
                ));
                continue;
            }
            url => {
                let rev = repo["rev"].as_str().unwrap_or_default();
                if !online {
                    left.push(format!(
                        "{names} from {} at {}, because it is fetched only when a person runs this",
                        safe(url),
                        safe(rev)
                    ));
                    continue;
                }
                let fetched = connect::borrow(url, Some(rev)).and_then(|copy| {
                    let raw = copy.files.text(".pre-commit-hooks.yaml");
                    let raw = raw.ok_or("it offers no hooks at that version")?;
                    let commit = copy.files.commit.to_string();
                    Ok((commit, serde_saphyr::from_str::<Value>(raw)?))
                });
                match fetched {
                    Ok((commit, manifest)) => {
                        (Some((url.to_owned(), commit, rev.to_owned())), manifest)
                    }
                    Err(e) => {
                        let why = safe(&e.to_string());
                        left.push(format!("{names} from {}: {why}", safe(url)));
                        continue;
                    }
                }
            }
        };
        for hook in used {
            let id = text(&hook["id"]);
            let base = list(&manifest).into_iter().find(|h| h["id"] == hook["id"]);
            if pinned.is_some() && base.is_none() {
                left.push(format!(
                    "{}, which {} does not offer",
                    safe(&id),
                    safe(from)
                ));
                continue;
            }
            let base = base.unwrap_or_default();
            let mut about = match from {
                "builtin" => vec!["runs: a check that is part of prek".to_owned()],
                _ => command(&hook, &base),
            };
            // A script of the other repository is not copied, so its hook could not run.
            let words = [text(&hook["entry"]), text(&hook["args"])].join(" ");
            let words = words.split(|c: char| c.is_whitespace() || "\"'[],;&|()".contains(c));
            let words = words.map(|w| w.trim_start_matches("./"));
            let needs = |w: &&str| there.files.contains_key(*w) && !here.files.contains_key(*w);
            let missing: Vec<_> = words.filter(needs).map(safe).collect();
            if from == "local" && !missing.is_empty() {
                left.push(format!(
                    "{}, which needs {} from {}",
                    safe(&id),
                    missing.join(" and "),
                    there.name
                ));
                continue;
            }
            let mut kept = BTreeMap::new();
            let mut dropped = Vec::new();
            for (key, value) in hook.as_object().into_iter().flatten() {
                match KNOWN.contains(&key.as_str()) {
                    true => _ = kept.insert(key.clone(), value.clone()),
                    false => dropped.push(safe(key)),
                }
            }
            let stages = [&hook["stages"], &base["stages"], &all["default_stages"]];
            let stages = stages.into_iter().find(|s| s.is_array());
            if let Some(stages) = stages {
                kept.insert("stages".into(), stages.clone());
            }
            about.push(format!(
                "when: {}",
                match stages {
                    Some(stages) => {
                        let all: Vec<_> = list(stages).iter().map(|s| safe(&text(s))).collect();
                        all.join(", ")
                    }
                    None => "at every Git hook that is installed".into(),
                }
            ));
            if let Some((url, commit, rev)) = &pinned {
                let now = match rev == commit {
                    true => String::new(),
                    false => format!(", which is {} now", safe(rev)),
                };
                about.push(format!("from: {} at {commit}{now}", safe(url)));
            }
            if !dropped.is_empty() {
                about.push(format!("left out: {}", dropped.join(", ")));
            }
            offers.push(Offer {
                title: format!("hook {}", safe(&id)),
                about,
                part: Part::Hook(Entry {
                    what: format!(
                        "from {} @ {}",
                        safe(&there.name),
                        &there.commit.to_string()[..7]
                    ),
                    from: pinned.clone(),
                    own: from.to_owned(),
                    command: id,
                    hook: kept,
                }),
            });
        }
    }
    Ok((offers, left))
}

fn tools_of(there: &Snapshot, here: &Snapshot) -> (Vec<Offer>, Vec<String>) {
    let (mut offers, mut left) = (Vec::new(), Vec::new());
    let theirs = there.config.iter().flat_map(|c| &c.tools);
    for (name, entries) in theirs {
        let title = format!("tool {}", safe(name));
        let Some(tool) = tools::find(name) else {
            left.push(format!("{title}, which this Undercar does not know"));
            continue;
        };
        if here
            .config
            .as_ref()
            .is_some_and(|c| tool.chosen(c).is_some())
        {
            left.push(format!("{title}, which is set up here already"));
            continue;
        }
        let about = entries.iter().map(|e| format!("tells agents: {}", safe(e)));
        offers.push(Offer {
            about: about.collect(),
            part: Part::Tool(tool.name, entries.clone()),
            title,
        });
    }
    if offers.is_empty() && left.is_empty() {
        left.push(format!("{} has no tools set up with Undercar", there.name));
    }
    (offers, left)
}

/// A person at a terminal.
pub struct Person {
    answers: BufReader<fs::File>,
    screen: fs::File,
}

/// Whether an agent runs this command.
pub fn agent() -> bool {
    AGENTS.iter().any(|key| std::env::var_os(key).is_some())
}

impl Person {
    /// The person, or why there is none to ask.
    pub fn new() -> std::result::Result<Self, &'static str> {
        if agent() {
            return Err(
                "An agent runs this, and only a person can agree to other people's commands",
            );
        }
        let open = || {
            Ok::<_, std::io::Error>(Self {
                answers: BufReader::new(fs::File::open("/dev/tty")?),
                screen: fs::OpenOptions::new().write(true).open("/dev/tty")?,
            })
        };
        open().map_err(|_| "Nobody can answer here, because this is not a terminal")
    }

    pub fn show(&mut self, text: &str) -> Result<()> {
        Ok(writeln!(self.screen, "{text}")?)
    }

    pub fn agrees(&mut self, question: &str) -> Result<bool> {
        let answer = self.asks(&format!("{question} [y/N] "))?;
        Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
    }

    /// What the person types until the end of the line.
    pub fn asks(&mut self, question: &str) -> Result<String> {
        write!(self.screen, "{question}")?;
        self.screen.flush()?;
        let mut answer = String::new();
        self.answers.read_line(&mut answer)?;
        Ok(answer)
    }
}

/// Shows what another repository offers, asks about each part, and adds what a person agreed to.
pub fn run(here: &Snapshot, kind: &str, from: &str) -> Result<String> {
    if here.config.is_none() {
        return Err("Undercar is not set up here. Run undercar init".into());
    }
    // Undercar never uses the network for an agent.
    let person = Person::new();
    let there = connect::lend(here, from, person.is_ok())?;
    let there = &there.files;
    let (mut offers, mut left) = (Vec::new(), Vec::new());
    if kind != "hooks" {
        let (more, not) = tools_of(there, here);
        offers.extend(more);
        left.extend(not);
    }
    if kind != "tools" {
        let (more, not) = offered(there, here, person.is_ok())?;
        offers.extend(more);
        left.extend(not);
    }
    // What is already here needs no answer.
    let (path, now) = hooks::settings(&Plan::new(here.root()))?;
    let now = now.map(|raw| hooks::parse(path, &raw)).transpose()?;
    offers.retain(|o| {
        let Part::Hook(e) = &o.part else { return true };
        let known = now.as_ref().is_some_and(|all| hooks::has(all, e));
        if known {
            left.push(format!("{}, which is here already", o.title));
        }
        !known
    });

    let mut out = format!(
        "{} @ {} offers {}\n",
        there.name,
        &there.commit.to_string()[..7],
        offers.len()
    );
    for offer in &offers {
        let _ = writeln!(out, "\n{}", offer.title);
        for line in &offer.about {
            let _ = writeln!(out, "  {line}");
        }
    }
    if !left.is_empty() {
        out += "\nnot offered:\n";
        for line in &left {
            let _ = writeln!(out, "  {line}");
        }
    }
    if offers.is_empty() && person.is_ok() {
        return Ok(out);
    }
    let mut person = match person {
        Ok(person) => person,
        Err(why) => {
            let _ = write!(
                out,
                "\nNothing was added. {why}. A person can run this in a terminal: undercar import {kind} {}\n",
                safe(from)
            );
            return Ok(out);
        }
    };
    person.show(&out)?;
    let (mut hooks, mut tools) = (Vec::new(), BTreeMap::new());
    for offer in offers {
        if !person.agrees(&format!("Add {}?", offer.title))? {
            continue;
        }
        match offer.part {
            Part::Hook(entry) => hooks.push(entry),
            Part::Tool(name, entries) => _ = tools.insert(name.to_owned(), entries),
        }
    }
    if hooks.is_empty() && tools.is_empty() {
        return Ok("Nothing was added.\n".into());
    }
    let mut done = String::new();
    if !tools.is_empty() {
        done += &setup::adopt(here, tools)?.apply()?;
    }
    if !hooks.is_empty() {
        done += &hooks::adopt(here, &hooks)?.apply()?;
    }
    Ok(done + "\nReview it with git diff. Nothing is committed\n")
}

/// The stages that a person has to install for these entries.
pub fn stages(entries: &[Entry]) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for e in entries {
        let own = e
            .hook
            .get("stages")
            .cloned()
            .unwrap_or(json!(["pre-commit"]));
        for stage in own.as_array().into_iter().flatten().map(text) {
            // Old settings use the short names.
            let stage = match stage.as_str() {
                "commit" => "pre-commit".to_owned(),
                "push" => "pre-push".to_owned(),
                _ => stage,
            };
            let plain = stage.chars().all(|c| c.is_ascii_lowercase() || c == '-');
            if plain && stage != "manual" && !all.contains(&stage) {
                all.push(stage);
            }
        }
    }
    all
}
