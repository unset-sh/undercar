//! Skills: longer instructions for one way of working, such as finding the cause of a bug. An
//! agent names the kind of its task and gets a short list, so it reads only what it needs. The
//! general ones are part of the program. A repository and a person add to them, replace them or
//! write their own, like guides.
use crate::{
    Result,
    codes::{Code, Config},
    finish::changed,
    guides::{self, From, Guide, below_title, layered, own_folder},
    header::{Header, yaml},
    history, hook, interview,
    links::{Index, Source, matching},
    others::Others,
    report::{Role, address, count, role, short},
    reports::{self, Place},
    snapshot::Snapshot,
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    path::Path,
};

// The general skills, and the kinds of task with what a good result is. build.rs lists the files.
include!(concat!(env!("OUT_DIR"), "/texts.rs"));
/// How to do here what a general text leaves open, because it fits any repository.
const HERE: [(&str, &str); 5] = [
    (
        "collect-preferences",
        "Here, undercar collect FOLDER... reads the projects and names file and line, so step 2 is one command. It changes nothing. Words choose its lines, so read the place before you draft from one. The person's own file is work.yaml: undercar work prints what it says already, and undercar work --new makes it with instructions. What the command shows from GitHub is for new repositories: say what stands out, ask one thing at a time, and put only what they choose into github.yaml. undercar github --new makes it, and kinds: there tells projects with a live system from small tools. Both are private and lie outside of every repository. Never quote them in a commit, a note or a pull request.",
    ),
    (
        "explore-repository",
        "Here, undercar new 00-03-00 runbook \"Title as a question\" --name two-to-four-words starts the note on building and testing. If there is one already, improve it. Name the folders of the code, the test settings and the automatic checks under files, so that it appears when an agent opens one of them, but leave out the folder of the tests. Put the day and commit under verified. A pointer to a rule that stands elsewhere goes into guides/start.md in the folder of the notes, which appears with every first task. An answer is kept as undercar skill interview says. For a question that stays open, run undercar new COMPONENT question \"Title as a question\" --name two-to-four-words. Until the person has agreed, the notes stay files on this machine. Then commit them like the code, or run undercar save \"WHY\" if the notes have branches of their own. There, a person also has to approve start.md.",
    ),
    (
        "handoff",
        "Here, undercar new COMPONENT handoff \"What is left of ...?\" --name two-to-four-words starts the handoff, undercar save shares it, and undercar archive CODE retires an old one. The next agent sees it at the start.",
    ),
    (
        "interview",
        "Here, undercar interview CODE \"ANSWER\" --by WHO keeps an answer, and --later one that has to wait. Then write the decision into the note that covers it, or a new one, and run undercar archive CODE --replaced-by NOTE. For what is still open, run undercar new COMPONENT question \"Title as a question\" --name two-to-four-words. undercar save shares it all.",
    ),
    (
        "set-up-repository",
        "Here, undercar github OWNER/NAME prints what the person wrote down for a new repository on GitHub, as commands to show them and then run. If there is no file yet, undercar github --new makes one with instructions. Afterwards undercar init adds Undercar to the repository, if they want it there.",
    ),
];
/// What a skill can ask to see when it is printed. A fixed list, because a skill must not be
/// able to run anything.
const CONTEXT: [&str; 8] = [
    "rules",
    "unfinished",
    "changes",
    "findings",
    "failures",
    "others",
    "runbooks",
    "questions",
];
/// More to choose from than this is not a choice.
const LIST: usize = 6;
/// Files that the context is about.
const FILES: usize = 3;
/// Files whose rules are looked up. Leaving out a rule can do harm, so these are more.
const RULED: usize = 40;
const RUNBOOKS: usize = 3;
const FILE: &str = "SKILL.md";

/// The header that the clients know. What only Undercar reads is under `metadata`, where the
/// format allows it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Head {
    name: Option<String>,
    description: Option<String>,
    metadata: BTreeMap<String, Value>,
}

fn split(text: &str) -> Result<(Head, &str)> {
    if !text.starts_with("---") {
        return Ok((Head::default(), below_title(text)));
    }
    let raw = yaml(text)?;
    let head = serde_saphyr::from_str(raw)
        .map_err(|_| "the header is not valid. It takes name, description and metadata")?;
    let body = below_title(text[raw.len()..].trim_start_matches("---"));
    Ok((head, body))
}

/// A skill as it holds here, joined from its layers.
struct Skill {
    name: String,
    /// Where the repository keeps its part, whether or not it has one.
    path: String,
    description: String,
    fields: BTreeMap<String, String>,
    parts: Vec<(From, String)>,
    /// Whether the repository or person changed it, even if only its header.
    changed: bool,
}

impl Skill {
    fn list(&self, field: &str) -> Vec<&str> {
        let all = self.fields.get(field).map_or("", String::as_str).split(',');
        all.map(str::trim).filter(|w| !w.is_empty()).collect()
    }

    fn on(&self) -> bool {
        self.fields.get("status").is_none_or(|s| s != "archived") && !self.parts.is_empty()
    }

    /// Whether this repository has what the skill is for.
    fn fits(&self, files: &Snapshot) -> bool {
        let wanted = self.list("files");
        let any = |w: &&str| !matching(w, files.files.keys().map(String::as_str)).is_empty();
        wanted.is_empty() || wanted.iter().any(any)
    }

    fn general(&self) -> bool {
        !self.changed
    }

    fn add(&mut self, from: From, text: &str) -> Result<()> {
        let (head, body) = split(text)?;
        if head.name.is_some_and(|n| n != self.name) {
            return Err("its name must be that of its folder".into());
        }
        match head.description.filter(|d| !d.trim().is_empty()) {
            Some(text) => self.description = text.trim().to_owned(),
            None if self.description.is_empty() => {
                return Err(
                    "no general skill has this name, so its header needs a description".into(),
                );
            }
            None => {}
        }
        for (key, value) in head.metadata {
            let word = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
            let text = match &value {
                Value::Array(all) => all.iter().map(word).collect::<Vec<_>>().join(", "),
                one => word(one),
            };
            if key == "replaces" {
                if text == "true" {
                    self.parts.retain(|(from, _)| *from != From::Program);
                }
                continue;
            }
            // Whoever comes later cannot switch on what this repository switched off.
            if !(key == "status" && self.fields.get(&key).is_some_and(|s| s == "archived")) {
                self.fields.insert(key, text);
            }
        }
        if !body.is_empty() {
            self.parts.push((from, body.to_owned()));
        }
        self.changed |= from != From::Program;
        Ok(())
    }
}

/// Everything that `undercar skill` knows in these files.
struct All {
    skills: Vec<Skill>,
    kinds: Vec<Guide>,
    /// Which file was left out for what reason.
    bad: Vec<String>,
}

fn load(files: &Snapshot, config: &Config) -> All {
    let inside = format!("{}/skills/", config.notes);
    let (mut here, mut texts) = (Vec::new(), Vec::new());
    for (path, text) in files.texts() {
        let Some(rest) = path.strip_prefix(&inside) else {
            continue;
        };
        match rest.split_once('/') {
            Some((name, FILE)) => here.push((name.to_owned(), text.to_owned())),
            None if rest.ends_with(".md") => {
                texts.push((rest.trim_end_matches(".md").to_owned(), text.to_owned()));
            }
            _ => {}
        }
    }
    let (kinds, mut bad) = guides::join(config, "skills", KINDS, texts, |_| true);
    let own = own_folder("skills").and_then(|f| fs::read_dir(f).ok());
    let own = own.into_iter().flatten().flatten().filter_map(|f| {
        let text = fs::read_to_string(f.path().join(FILE)).ok()?;
        Some((f.file_name().to_str()?.to_owned(), text))
    });
    let kind = |name: &String| kinds.iter().any(|k| k.name == *name);
    let general = SKILLS.iter();
    let general = general.map(|(name, text)| ((*name).to_owned(), (*text).to_owned()));
    let mut skills = BTreeMap::<String, Skill>::new();
    for (from, layer) in [
        (From::Program, general.collect()),
        (From::Repository, here),
        (From::Person, own.collect()),
    ] {
        for (name, text) in layer {
            let mut skill = skills.remove(&name).unwrap_or_else(|| Skill {
                path: format!("{inside}{name}/{FILE}"),
                name: name.clone(),
                description: String::new(),
                fields: BTreeMap::new(),
                parts: Vec::new(),
                changed: false,
            });
            let added = match kind(&name) {
                true => Err("a kind of task has this name, so the skill needs another".into()),
                false => skill.add(from, &text),
            };
            if let Err(e) = added {
                bad.push(match from {
                    From::Person => format!("your own {name}/{FILE}: {e}"),
                    _ => format!("{}: {e}", skill.path),
                });
            }
            if !skill.description.is_empty() {
                skills.insert(name, skill);
            }
        }
    }
    All {
        skills: skills.into_values().collect(),
        kinds,
        bad,
    }
}

impl All {
    /// The skills for a kind of task, first those of which it is the main one, and how many of them are shown at first.
    fn of(&self, files: &Snapshot, config: &Config, kind: &str) -> (Vec<&Skill>, usize) {
        let mut all: Vec<_> = self.skills.iter().filter(|s| s.on()).collect();
        all.retain(|s| s.list("tasks").contains(&kind) && s.fits(files));
        // What this repository or person wrote knows more about the work here.
        all.sort_by_key(|s| (s.list("tasks").first() != Some(&kind), s.general()));
        let Some(chosen) = config.skills.get(kind) else {
            let shown = all.len().min(LIST);
            return (all, shown);
        };
        let by_name = |n: &String| self.skills.iter().find(|s| s.name == *n && s.on());
        let mut out: Vec<_> = chosen.iter().filter_map(by_name).collect();
        let shown = out.len().min(LIST);
        all.retain(|s| !chosen.contains(&s.name));
        out.extend(all);
        (out, shown)
    }
}

/// Whether there is a skill of this name here, switched off or not.
pub fn known(files: &Snapshot, name: &str) -> bool {
    let config = files.config.as_ref();
    config.is_some_and(|c| load(files, c).skills.iter().any(|s| s.name == name))
}

/// Name, path and text of each skill as everyone here has it. What only this person has stays out.
pub fn shared(files: &Snapshot) -> Vec<(String, String, String)> {
    let Some(config) = &files.config else {
        return Vec::new();
    };
    let of = |s: Skill| {
        let parts = s.parts.iter().filter(|(from, _)| *from != From::Person);
        let parts: Vec<_> = parts.map(|(_, text)| text.as_str()).collect();
        (!parts.is_empty()).then(|| (s.name.clone(), s.path.clone(), parts.join("\n\n")))
    };
    load(files, config)
        .skills
        .into_iter()
        .filter_map(of)
        .collect()
}

/// The names of the kinds of task for which there is a skill, for the text at the start.
pub fn kinds(files: &Snapshot) -> Vec<String> {
    let Some(config) = &files.config else {
        return Vec::new();
    };
    let all = load(files, config);
    let kinds = all.kinds.iter().filter(|k| k.on);
    let kinds = kinds.filter(|k| !all.of(files, config, &k.name).0.is_empty());
    kinds.map(|k| k.name.clone()).collect()
}

/// The answer of `undercar skill`: the kinds of task, the skills for one, or one skill.
pub fn read(files: &Snapshot, wanted: Option<&str>, paths: &[&str], whole: bool) -> Result<String> {
    let config = files.config.as_ref();
    let config = config.ok_or("Undercar is not set up here. Run undercar init")?;
    let all = load(files, config);
    let Some(wanted) = wanted else {
        return Ok(overview(files, config, &all, whole));
    };
    if let Some(skill) = all.skills.iter().find(|s| s.name == wanted) {
        return one(files, &all, skill, paths);
    }
    let kind = all.kinds.iter().find(|k| k.name == wanted && k.on);
    let kind = kind.ok_or_else(|| {
        let kinds: Vec<_> = all.kinds.iter().map(|k| k.name.as_str()).collect();
        format!(
            "no skill or kind of task {wanted:?}. The kinds are {}. undercar skill --all lists the skills",
            kinds.join(", ")
        )
    })?;
    if !paths.is_empty() {
        return Err(format!("{wanted} is a kind of task. Name files with a skill of it").into());
    }
    Ok(of_kind(files, config, &all, kind, whole))
}

/// The skills that come with the program are only counted, because an agent that sees all of them
/// reads about fifty lines to use none.
fn overview(files: &Snapshot, config: &Config, all: &All, whole: bool) -> String {
    let mut out = "Kinds of task. undercar skill KIND says what a good result is and lists the skills for it:\n".to_owned();
    for kind in all.kinds.iter().filter(|k| k.on) {
        let found = all.of(files, config, &kind.name).0.len();
        let found = match found {
            0 => String::new(),
            n => format!(" ({})", count(n, "skill")),
        };
        let _ = writeln!(out, "- {}: {}{found}", kind.name, kind.when);
    }
    let (shown, counted): (Vec<_>, Vec<_>) = all.skills.iter().partition(|s| whole || !s.general());
    if !shown.is_empty() {
        let which = if whole { "Skills" } else { "Skills from here" };
        let _ = writeln!(
            out,
            "\n{which}. undercar skill NAME PATH... prints one, with what is known about these files:"
        );
    }
    for skill in shown {
        let state = match (skill.on(), skill.fits(files)) {
            (false, _) => " (switched off)",
            (_, false) => " (not for the files here)",
            _ => "",
        };
        let _ = writeln!(
            out,
            "- {}{state}: {}",
            skill.name,
            short(&skill.description, 240)
        );
    }
    if !counted.is_empty() {
        let _ = writeln!(
            out,
            "\n{} not named here: undercar skill --all",
            count(counted.len(), "general skill")
        );
    }
    for why in &all.bad {
        let _ = writeln!(out, "left out: {why}");
    }
    let notes = &config.notes;
    let _ = write!(
        out,
        "\n{notes}/skills/NAME/{FILE} adds a skill or adds to one for everyone here, and {notes}/skills/KIND.md to what a good result is."
    );
    if let Some(folder) = own_folder("skills") {
        let _ = write!(out, " For you alone, do the same in {}.", folder.display());
    }
    out.push('\n');
    out
}

fn of_kind(files: &Snapshot, config: &Config, all: &All, kind: &Guide, whole: bool) -> String {
    let name = &kind.name;
    let mut out = format!("A good result for {name}, when {}:\n", kind.when);
    let more = format!("undercar skill {name}");
    out += &layered(
        files,
        &kind.parts,
        &kind.path,
        &format!("{name}.md"),
        None,
        &more,
    );
    let (found, shown) = all.of(files, config, name);
    if found.is_empty() {
        out += "\nThere is no skill for it here.\n";
        return out;
    }
    out += "\nSkills for it, first those that are made for it. Read one only if it fits, with undercar skill NAME PATH...\n";
    let shown = if whole { found.len() } else { shown };
    for skill in &found[..shown] {
        let _ = writeln!(out, "- {}: {}", skill.name, short(&skill.description, 240));
    }
    if found.len() > shown {
        let _ = writeln!(
            out,
            "{} more: undercar skill {name} --all",
            found.len() - shown
        );
    }
    out
}

fn one(files: &Snapshot, all: &All, skill: &Skill, paths: &[&str]) -> Result<String> {
    let name = &skill.name;
    let mut named = Vec::new();
    if !paths.is_empty() {
        let root = fs::canonicalize(files.root())?;
        let index = Index::build(files);
        for path in paths {
            let inside = Path::new(path).strip_prefix(&root).ok();
            let inside = inside.and_then(Path::to_str).unwrap_or(path);
            named.push(address(files, &index, inside)?.path);
        }
    }
    let mut out = String::new();
    if !skill.on() {
        out += "This skill is switched off, so no list names it.\n";
    }
    let _ = writeln!(
        out,
        "Undercar skill {name}: {} It is advice, and a rule goes before it.",
        skill.description
    );
    // Scripts and longer texts lie beside it, and its links start there.
    let beside = skill.path.trim_end_matches(FILE);
    if files
        .files
        .keys()
        .any(|p| p.starts_with(beside) && *p != skill.path)
    {
        let _ = writeln!(out, "Its other files are in {beside}");
    }
    let own = own_folder("skills").map(|f| f.join(name));
    let own = own.map_or(String::new(), |f| f.join(FILE).display().to_string());
    let more = format!("undercar skill {name}");
    out.push('\n');
    out += &layered(files, &skill.parts, &skill.path, &own, None, &more);
    out += &context(files, &skill.list("context"), named);
    if let Some((_, how)) = HERE.iter().find(|(general, _)| general == name) {
        let _ = writeln!(out, "\n{how}");
    }
    let next = skill.list("next").into_iter();
    let next = next.filter(|n| all.skills.iter().any(|s| s.name == *n && s.on()));
    let next: Vec<_> = next.map(|n| format!("undercar skill {n}")).collect();
    if !next.is_empty() {
        let _ = writeln!(out, "\nOften next: {}", next.join(", "));
    }
    Ok(out)
}

/// The files that this work has changed so far, code before texts.
fn at_work(files: &Snapshot) -> Vec<String> {
    let base = files
        .base(None)
        .and_then(|b| Snapshot::at_in(files.root(), &b));
    let mut all: Vec<_> = match base {
        Ok(before) => changed(files, &before).into_iter().collect(),
        // Without a main branch, at least what is not committed.
        Err(_) => {
            let new = files.files.iter().filter(|(_, f)| f.uncommitted);
            new.map(|(p, _)| p.clone()).collect()
        }
    };
    all.retain(|p| files.exists(p) && Code::of_file(p).is_none());
    all.sort_by_key(|p| p.ends_with(".md"));
    all
}

/// What is true right now, as far as the skill asks for it. What has no news is left out.
fn context(files: &Snapshot, words: &[&str], named: Vec<String>) -> String {
    if words.is_empty() {
        return String::new();
    }
    let every = match named.is_empty() {
        true => at_work(files),
        false => named,
    };
    let every: Vec<_> = every.iter().map(String::as_str).collect();
    let paths = &every[..every.len().min(FILES)];
    let index = Index::build(files);
    let mut out = String::new();
    for word in CONTEXT.iter().filter(|w| words.contains(w)) {
        match *word {
            "unfinished" => {
                out += &hook::handoffs(files, &Index::build(files))
                    .map(|(text, _)| text)
                    .unwrap_or_default();
            }
            "others" => {
                for told in Others::new(files.root())
                    .iter()
                    .flat_map(|o| o.about(paths, BTreeSet::new()))
                {
                    out += &told.text;
                }
            }
            "questions" => out += &interview::list(files, false),
            "runbooks" => out += &runbooks(files, &index, paths),
            "rules" => {
                let mut told = BTreeSet::new();
                for path in every.iter().take(RULED) {
                    let seen = |note: &str| told.contains(note);
                    if let Some((text, new)) =
                        hook::about(files, &index, path, &BTreeSet::new(), seen)
                    {
                        out += &text;
                        told.extend(new.into_iter().map(|(note, _)| note));
                    }
                }
            }
            _ => {
                for path in paths {
                    out += &of_file(files, &index, word, path);
                }
            }
        }
    }
    let of_files = words
        .iter()
        .any(|w| !["unfinished", "runbooks", "questions"].contains(w));
    let rest = every.len().saturating_sub(FILES);
    if of_files && rest > 0 {
        let but = match words.contains(&"rules") {
            true if every.len() > RULED => format!(", except for the rules of the first {RULED}"),
            true => ", except for their rules".to_owned(),
            false => String::new(),
        };
        let _ = writeln!(
            out,
            "Not looked up{but}: {}. Name those that matter: undercar skill NAME PATH...",
            count(rest, "more file")
        );
    }
    if out.is_empty() {
        return out;
    }
    let about = match paths.is_empty() {
        true => String::new(),
        false => format!(" about {}", paths.join(", ")),
    };
    format!("\nWhat is true right now{about}:\n{out}")
}

fn of_file(files: &Snapshot, index: &Index, word: &str, path: &str) -> String {
    let all = |_: &str| false;
    match word {
        "findings" => {
            let found = hook::finding(files, index, path, all).map(|(text, _)| text);
            Some(found.unwrap_or_default() + &hook::situations(files, index, path))
        }
        "changes" => {
            let found = history::about(files, path, None).ok();
            let found = found.filter(|(lines, _)| lines.len() > 1);
            found.map(|(lines, _)| format!("{path} {}\n", lines.join("\n")))
        }
        _ => {
            let place = Place {
                path,
                lines: None,
                name: None,
            };
            let lines = reports::about(files, &place);
            (!lines.is_empty()).then(|| format!("Reports about {path}:\n{}\n", lines.join("\n")))
        }
    }
    .unwrap_or_default()
}

/// The runbooks, first those that name one of these files.
fn runbooks(files: &Snapshot, index: &Index, paths: &[&str]) -> String {
    let near: BTreeSet<_> = paths
        .iter()
        .flat_map(|p| index.about(p))
        .map(|l| &l.from)
        .collect();
    let all = files.texts().filter(|(path, _)| {
        Code::of_file(path).is_some_and(|c| c.kind == "110") && role(files, path) == Role::Note
    });
    let mut all: Vec<_> = all
        .filter_map(|(path, text)| Some((path, Header::parse(text).ok()?.0)))
        .collect();
    all.sort_by_key(|(path, _)| !near.contains(&(*path).to_owned()));
    let mut out = String::new();
    for (_, h) in all.iter().take(RUNBOOKS) {
        let _ = writeln!(
            out,
            "- {} {} Read it: undercar read {}",
            h.code, h.title, h.code
        );
    }
    match all.len() {
        0 => return out,
        n if n > RUNBOOKS => {
            let _ = writeln!(out, "{} more: undercar list --type runbook", n - RUNBOOKS);
        }
        _ => {}
    }
    format!("Runbooks:\n{out}")
}

/// What is wrong with the skills of this repository.
pub fn problems(files: &Snapshot) -> Vec<String> {
    let Some(config) = &files.config else {
        return Vec::new();
    };
    let all = load(files, config);
    let inside = format!("{}/skills/", config.notes);
    // What a person keeps for themselves is not for others to fix.
    let mut out: Vec<_> = all
        .bad
        .iter()
        .filter(|b| b.starts_with(&inside))
        .cloned()
        .collect();
    let kinds: BTreeSet<_> = all.kinds.iter().map(|k| k.name.as_str()).collect();
    let names: BTreeSet<_> = all.skills.iter().map(|s| s.name.as_str()).collect();
    for (path, text) in files.texts() {
        let Some((name, FILE)) = path.strip_prefix(&inside).and_then(|p| p.split_once('/')) else {
            continue;
        };
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        if name.len() > 64 || !name.chars().all(plain) {
            out.push(format!(
                "{path}: a skill has a name of small letters, digits and hyphens, at most 64"
            ));
        }
        let Ok((head, _)) = split(text) else { continue };
        let mut own = Skill {
            name: name.to_owned(),
            path: path.to_owned(),
            description: "-".into(),
            fields: BTreeMap::new(),
            parts: Vec::new(),
            changed: false,
        };
        let replaces = head.metadata.contains_key("replaces");
        if replaces && !SKILLS.iter().any(|(general, _)| *general == name) {
            out.push(format!(
                "{path}: replaces is set, and no general skill has this name"
            ));
        }
        let _ = own.add(From::Repository, text);
        let context: BTreeSet<_> = CONTEXT.into();
        for (field, known) in [("tasks", &kinds), ("context", &context), ("next", &names)] {
            for word in own.list(field).iter().filter(|w| !known.contains(*w)) {
                out.push(format!("{path}: {field} has {word}, which does not exist"));
            }
        }
        let status = own.fields.get("status").map_or("current", String::as_str);
        if !["current", "archived"].contains(&status) {
            out.push(format!("{path}: status must be current or archived"));
        }
        // A general skill that this only adds to has its tasks already.
        let whole = all.skills.iter().find(|s| s.name == name);
        let chosen = config.skills.values().flatten().any(|n| n == name);
        if !chosen && whole.is_some_and(|s| s.on() && s.list("tasks").is_empty()) {
            out.push(format!(
                "{path}: metadata needs tasks, or no list names this skill"
            ));
        }
    }
    for (kind, chosen) in &config.skills {
        if !kinds.contains(kind.as_str()) {
            out.push(format!(
                ".undercar.toml: skills has {kind}, which is no kind of task"
            ));
        }
        for name in chosen.iter().filter(|n| !names.contains(n.as_str())) {
            out.push(format!(
                ".undercar.toml: skills names {name}, which does not exist"
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_general_texts_are_complete_short_and_fit_any_repository() {
        let kinds: Vec<_> = KINDS.iter().map(|(name, _)| *name).collect();
        for (name, text) in KINDS {
            let words = text.rsplit("---").next().unwrap().split_whitespace();
            assert!(words.count() <= 50, "{name}");
        }
        for (name, text) in SKILLS {
            let (head, body) = split(text).unwrap();
            assert!(!body.is_empty() && !kinds.contains(name), "{name}");
            for (field, known) in [("tasks", &kinds[..]), ("context", &CONTEXT)] {
                let words = head.metadata.get(field).and_then(Value::as_str);
                let mut words = words.into_iter().flat_map(|w| w.split(", "));
                assert!(words.all(|w| known.contains(&w)), "{name}: {field}");
            }
        }
    }
}
