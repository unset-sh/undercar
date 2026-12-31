//! Guides: one short text for each kind of task, such as Git. The general ones are part of the
//! program. A file in `guides/` of the notes folder adds to one, replaces it or is a new one, and
//! a person can add lines for themselves. A guide advises and never blocks.
use crate::{
    Result,
    codes::Config,
    header::{STATUSES, yaml},
    links::{Source, matching},
    need::{self, Scope},
    report::{count, short},
    shell::commands,
    snapshot::{self, Snapshot},
};
use serde::{Deserialize, de::IgnoredAny};
use std::{
    cell::OnceCell,
    collections::BTreeMap,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

/// Stands above a text that no person has agreed to yet.
const SUGGESTED: &str = "(Suggested, not confirmed by a person.)\n";

const GENERAL: [(&str, &str); 5] = [
    ("code", include_str!("templates/guides/code.txt")),
    ("git", include_str!("templates/guides/git.txt")),
    ("research", include_str!("templates/guides/research.txt")),
    ("start", include_str!("templates/guides/start.txt")),
    ("writing", include_str!("templates/guides/writing.txt")),
];
/// What an agent gets of one guide by itself. The general texts take about half of it.
pub const MAX: usize = 3_500;
/// Under `files`, this stands for every file of code, also in a language that Undercar can't read.
pub(crate) const CODE: &str = "code";
const ENDINGS: &str = "astro bash bat c cc cjs clj cljs cpp cs css cts cxx dart erl ex exs fs fsx go \
    gradle groovy h hh hpp hrl hs htm html hxx java jl js jsx kt kts less lua m mjs ml mli mm mts nim \
    php pl pm proto ps1 py pyi r rb rs sass scala scss sh sol sql svelte swift tf ts tsx vb vue zig zsh";
const FIELDS: [&str; 10] = [
    "title", "status", "by", "scope", "when", "at", "files", "commands", "tags", "replaces",
];

/// The header of one layer. Each field that it has goes before that of the layer below.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Head {
    #[serde(rename = "title")]
    _title: Option<String>,
    status: Option<String>,
    /// The organization or repository that it is for, in a file of the person. Without it, all.
    scope: Option<String>,
    when: Option<String>,
    files: Option<Vec<String>>,
    commands: Option<Vec<String>>,
    /// `task` if it comes with the first task of a session.
    at: Option<String>,
    #[serde(rename = "tags")]
    _tags: Vec<String>,
    /// Whether the general text is left out.
    replaces: bool,
}

pub(crate) fn is_code(path: &str) -> bool {
    let ending = Path::new(path).extension().and_then(|e| e.to_str());
    ending.is_some_and(|e| {
        ENDINGS
            .split_whitespace()
            .any(|x| x.eq_ignore_ascii_case(e))
    })
}

/// The header, which a layer can leave out, and the text without its heading.
fn split(text: &str) -> Result<(Head, &str)> {
    let (head, body) = match text.starts_with("---") {
        false => (Head::default(), text),
        true => {
            let raw = yaml(text)?;
            let head: Head = serde_saphyr::from_str(raw).map_err(
                |_| "the header is not valid. files, commands and tags take lists, and replaces takes true or false",
            )?;
            let known = |s: &str| STATUSES.contains(&s);
            if let Some(scope) = &head.scope
                && Scope::parse(scope)?.branch.is_some()
            {
                return Err(
                    "only a task can be about a branch. Make one with undercar new --branch".into(),
                );
            }
            if !head.status.as_deref().is_none_or(known) {
                return Err("status must be proposed, current or archived".into());
            }
            if head.at.as_deref().is_some_and(|at| at != "task") {
                return Err("at must be task".into());
            }
            (head, text[raw.len()..].trim_start_matches("---"))
        }
    };
    Ok((head, below_title(body)))
}

/// The text below its heading, because an answer already says what it is.
pub(crate) fn below_title(body: &str) -> &str {
    let body = body.trim();
    match body.strip_prefix("# ") {
        Some(rest) => rest.split_once('\n').map_or("", |(_, rest)| rest.trim()),
        None => body,
    }
}

/// Who wrote a layer. A later one goes on top.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum From {
    Program,
    Repository,
    Person,
}

/// A guide as it holds here, joined from its layers.
pub struct Guide {
    pub name: String,
    /// Where the repository keeps its part, whether or not it has one.
    pub path: String,
    /// The task that it is for. The words follow "when", such as "you write or change code".
    pub when: String,
    files: Vec<String>,
    commands: Vec<String>,
    /// Whether it comes with the first task of a session.
    pub at_task: bool,
    pub(crate) on: bool,
    pub(crate) parts: Vec<(From, String)>,
}

impl Guide {
    /// Whether nothing brings it up, so that an agent has to ask for it.
    pub fn quiet(&self) -> bool {
        !self.at_task && self.files.is_empty() && self.commands.is_empty()
    }

    /// Its place where not all fit: first what the repository wrote or added to, then what the
    /// person did, then a text of the program alone.
    pub(crate) fn place(&self) -> usize {
        let has = |from| self.parts.iter().any(|(f, _)| *f == from);
        let order = [From::Repository, From::Person];
        order.into_iter().position(has).unwrap_or(order.len())
    }

    /// The first of its commands that a shell command runs.
    pub fn called(&self, command: &str) -> Option<&str> {
        let mut all = self.commands.iter().map(String::as_str);
        all.find(|want| runs(command, want))
    }

    /// Whether it is for this file.
    pub fn about(&self, path: &str) -> bool {
        let mut all = self.files.iter();
        all.any(|entry| {
            entry == CODE && is_code(path) || !matching(entry, std::iter::once(path)).is_empty()
        })
    }

    /// Stands behind its line in a list if a part of it still waits for a yes.
    pub fn mark(&self) -> &str {
        match self.parts.iter().any(|(_, t)| t.starts_with(SUGGESTED)) {
            true => " (suggested, not confirmed)",
            false => "",
        }
    }

    /// What an agent gets without asking: of each layer only what stands above its first section,
    /// because a long text that nobody asked for is not read.
    pub fn brief(&self, files: &Snapshot) -> String {
        let first = |text: &str| {
            let end = match text.starts_with("## ") {
                true => 0,
                false => text.find("\n## ").unwrap_or(text.len()),
            };
            text[..end].trim_end().to_owned()
        };
        let parts = self.parts.iter().map(|(from, text)| (*from, first(text)));
        let parts: Vec<_> = parts.filter(|(_, text)| !text.is_empty()).collect();
        let cut = |(from, text): &(From, String)| !parts.contains(&(*from, text.clone()));
        let mut out = self.print(files, &parts, Some(MAX));
        if self.parts.iter().any(cut) {
            let _ = writeln!(out, "More: undercar guide {}", self.name);
        }
        out
    }

    /// The whole guide, with where each part comes from.
    pub fn text(&self, files: &Snapshot) -> String {
        self.print(files, &self.parts, None)
    }

    fn print(&self, files: &Snapshot, parts: &[(From, String)], max: Option<usize>) -> String {
        let mut out = format!(
            "Undercar guide {}, for when {}. It is advice, and a rule goes before it.\n",
            self.name, self.when
        );
        let own = format!("{}.md", self.name);
        let more = format!("undercar guide {}", self.name);
        out += &layered(files, parts, &self.path, &own, max, &more);
        out
    }

    /// What it says to everyone here, without the lines of a person.
    pub fn shared(&self) -> String {
        let parts = self.parts.iter().filter(|(from, _)| *from != From::Person);
        let parts: Vec<_> = parts.map(|(_, text)| text.as_str()).collect();
        parts.join("\n\n")
    }

    /// Puts a layer on top. An error says why it is left out.
    fn add(&mut self, from: From, text: &str) -> Result<()> {
        let (head, body) = split(text)?;
        // A shared text waits for its yes in a pull request, so its status can't say it.
        if from != From::Person && head.status.as_deref() == Some("proposed") {
            return Err("status must be current or archived".into());
        }
        let first = self.when.is_empty();
        if first && head.when.as_ref().is_none_or(|w| w.trim().is_empty()) {
            return Err("no general text has this name, so its header needs when".into());
        }
        if let Some(status) = &head.status {
            self.on = self.on && status != "archived";
        }
        if let Some(when) = head.when.filter(|w| !w.trim().is_empty()) {
            self.when = when;
        }
        self.files = head.files.unwrap_or(std::mem::take(&mut self.files));
        self.commands = head.commands.unwrap_or(std::mem::take(&mut self.commands));
        self.at_task |= head.at.is_some();
        // What the repository says stays, also for a person who replaces the general text.
        if head.replaces {
            self.parts.retain(|(from, _)| *from != From::Program);
        }
        if !body.is_empty() {
            self.parts.push(match head.status.as_deref() {
                Some("proposed") => (from, format!("{SUGGESTED}{body}")),
                _ => (from, body.to_owned()),
            });
        }
        Ok(())
    }
}

/// The texts of all layers, with where each comes from. `max` limits all of it, and `more` is the
/// command that prints the rest.
pub(crate) fn layered(
    files: &Snapshot,
    parts: &[(From, String)],
    path: &str,
    own: &str,
    max: Option<usize>,
    more: &str,
) -> String {
    let mut out = String::new();
    let below = |from| parts.iter().any(|(f, _)| *f == from);
    let mut left = max.unwrap_or(usize::MAX);
    for (from, text) in parts {
        match from {
            From::Program => {}
            From::Repository => {
                let approved = files.notes.as_ref().and_then(|n| n.proposed.get(path));
                let state = match approved {
                    Some(true) => ", changed here and not approved yet",
                    Some(false) => ", not approved yet",
                    None => "",
                };
                let goes = match below(From::Program) {
                    true => ". Where it differs from the text above, this counts",
                    false => "",
                };
                let _ = writeln!(out, "\nFrom this repository ({path}{state}){goes}:");
            }
            From::Person => {
                let goes = match (below(From::Program), below(From::Repository)) {
                    (_, true) => ". Where it differs from the repository, the repository counts",
                    (true, false) => ". Where it differs from the text above, this counts",
                    (false, false) => "",
                };
                let _ = writeln!(out, "\nFrom the person you work for ({own}){goes}:");
            }
        }
        let start = &text[..text.floor_char_boundary(left)];
        left -= start.len();
        if start.len() == text.len() {
            let _ = writeln!(out, "{text}");
        } else {
            let start = start.rfind('\n').map_or(start, |end| &start[..end]);
            let _ = writeln!(out, "{start}\n[The rest: {more}]");
        }
    }
    out
}

/// The name of a guide, which is its file name.
fn name(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".md").unwrap_or(file)
}

/// Whether a shell command runs `want`, such as `git commit`. Options may stand between its words.
pub(crate) fn runs(command: &str, want: &str) -> bool {
    /// Words that can stand before a command.
    const BEFORE: [&str; 11] = [
        "if", "then", "elif", "else", "while", "until", "do", "!", "{", "time", "env",
    ];
    commands(command).iter().any(|part| {
        // Variables can come first, as in A=1 git commit.
        let mut words = part.split_whitespace();
        let program = words.find(|w| !w.contains('=') && !BEFORE.contains(w));
        let mut want = want.split_whitespace();
        let program = program.and_then(|w| w.rsplit('/').next());
        if program.is_none() || program != want.next() {
            return false;
        }
        for next in want {
            loop {
                match words.next() {
                    Some(word) if word == next => break,
                    // Git takes a value after these two.
                    Some("-C" | "-c") => _ = words.next(),
                    Some(word) if word.starts_with('-') => {}
                    _ => return false,
                }
            }
        }
        true
    })
}

/// Where a person keeps lines of their own, for every repository on this machine.
pub(crate) fn own_folder(what: &str) -> Option<PathBuf> {
    let set = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty());
    // Its specification says to ignore a relative one. It would mean another folder everywhere.
    let config = set.map(PathBuf::from).filter(|p| p.is_absolute());
    let config = config.or_else(|| Some(std::env::home_dir()?.join(".config")))?;
    Some(config.join("undercar").join(what))
}

/// The guides in a folder, by their file names.
fn in_folder(folder: &Path) -> Vec<(String, String)> {
    let all = fs::read_dir(folder).into_iter().flatten().flatten();
    let all = all.filter_map(|f| {
        let name = f.file_name().to_str()?.strip_suffix(".md")?.to_owned();
        Some((name, fs::read_to_string(f.path()).ok()?))
    });
    let mut all: Vec<_> = all.collect();
    all.sort();
    all
}

/// Joins the layers of all texts in one folder, such as `guides`. Returns them by name, and which
/// file was left out for what reason.
pub(crate) fn join(
    config: &Config,
    folder: &str,
    general: &[(&str, &str)],
    here: Vec<(String, String)>,
    holds: impl Fn(&str) -> bool,
) -> (Vec<Guide>, Vec<String>) {
    let general = general.iter();
    let general = general.map(|(name, text)| ((*name).to_owned(), (*text).to_owned()));
    let own = own_folder(folder).map(|f| in_folder(&f));
    let own = own.unwrap_or_default();
    let mut all = BTreeMap::<String, Guide>::new();
    let mut bad = Vec::new();
    for (from, layer) in [
        (From::Program, general.collect()),
        (From::Repository, here),
        (From::Person, own),
    ] {
        for (name, text) in layer {
            // It is for other repositories, so it is no mistake here.
            let elsewhere = |head: Head| head.scope.is_some_and(|s| !holds(&s));
            if from == From::Person && split(&text).is_ok_and(|(head, _)| elsewhere(head)) {
                continue;
            }
            let mut guide = all.remove(&name).unwrap_or_else(|| Guide {
                path: format!("{}/{folder}/{name}.md", config.notes),
                name: name.clone(),
                when: String::new(),
                files: Vec::new(),
                commands: Vec::new(),
                at_task: false,
                on: true,
                parts: Vec::new(),
            });
            if let Err(e) = guide.add(from, &text) {
                let place = match from {
                    From::Person => format!("your own {name}.md"),
                    _ => guide.path.clone(),
                };
                bad.push(format!("{place}: {e}"));
            }
            if !guide.when.is_empty() {
                all.insert(name, guide);
            }
        }
    }
    (all.into_values().collect(), bad)
}

fn load(files: &Snapshot) -> (Vec<Guide>, Vec<String>) {
    let Some(config) = &files.config else {
        return Default::default();
    };
    let here = files.texts().filter(|(p, _)| config.is_guide(p));
    let here = here.map(|(p, text)| (name(p).to_owned(), text.to_owned()));
    // Only the person's own Git settings say where a checkout came from. Few guides ask for it.
    let origin = OnceCell::new();
    let holds = |scope: &str| {
        let origin = origin.get_or_init(|| snapshot::origin(files.root()));
        fits(scope, origin.as_deref())
    };
    join(config, "guides", &GENERAL, here.collect(), holds)
}

/// Whether a guide with this scope counts in a checkout from this address. One that nobody can
/// read counts here, so that it is left out with a reason.
fn fits(scope: &str, origin: Option<&str>) -> bool {
    Scope::parse(scope).map_or(true, |s| {
        s.branch.is_some() || origin.is_some_and(|o| s.holds(o))
    })
}

/// The guides that count in these files, without those that are switched off.
pub fn all(files: &Snapshot) -> Vec<Guide> {
    let (mut all, _) = load(files);
    all.retain(|g| g.on && !g.parts.is_empty());
    all
}

/// The paths of the guides that name a command. Reads only the guides, because most commands
/// bring up nothing. The text has to come from a snapshot, which knows what a person approved.
pub fn called(root: &Path, command: &str) -> Vec<String> {
    let raw = fs::read_to_string(root.join(".undercar.toml")).unwrap_or_default();
    let Ok(config) = Config::parse(&raw) else {
        return Vec::new();
    };
    let here = in_folder(&root.join(&config.notes).join("guides"));
    let (all, _) = join(&config, "guides", &GENERAL, here, |_| true);
    let named = all.into_iter().filter(|g| g.called(command).is_some());
    named.map(|g| g.path).collect()
}

/// The answer of `undercar guide`: one guide, or the list of them.
pub fn read(files: &Snapshot, wanted: Option<&str>) -> Result<String> {
    if files.config.is_none() {
        return Err("Undercar is not set up here. Run undercar init".into());
    }
    let (all, bad) = load(files);
    if let Some(wanted) = wanted {
        let found = all.iter().find(|g| g.name == wanted);
        let found = found.ok_or_else(|| {
            let names: Vec<_> = all.iter().map(|g| g.name.as_str()).collect();
            format!("no guide {wanted:?}. There are {}", names.join(", "))
        })?;
        let off = if found.on {
            ""
        } else {
            "This guide is switched off, so no agent gets it.\n"
        };
        return Ok(format!("{off}{}", found.text(files)));
    }
    let mut out = String::new();
    for guide in &all {
        let _ = writeln!(
            out,
            "{}: when {}{}",
            guide.name,
            short(&guide.when, 240),
            guide.mark()
        );
        let mut comes = Vec::new();
        if guide.at_task {
            comes.push("the first task".to_owned());
        }
        for (what, list) in [("files", &guide.files), ("commands", &guide.commands)] {
            if !list.is_empty() {
                comes.push(format!("{what} {}", list.join(", ")));
            }
        }
        let comes = match comes.is_empty() {
            _ if !guide.on => "switched off".to_owned(),
            true => "named at the start, and read with undercar guide".to_owned(),
            false => format!("comes with {}", comes.join(" and ")),
        };
        let parts = guide.parts.iter().map(|(from, _)| match from {
            From::Program => "general text".to_owned(),
            From::Repository => guide.path.clone(),
            From::Person => "your own lines".to_owned(),
        });
        let parts: Vec<_> = parts.collect();
        let _ = writeln!(out, "  {comes}\n  from: {}", parts.join(", "));
    }
    for why in &bad {
        let _ = writeln!(out, "left out: {why}");
    }
    let origin = snapshot::origin(files.root());
    let own = own_folder("guides").map(|f| in_folder(&f));
    for (name, text) in own.unwrap_or_default() {
        for field in unknown(&text) {
            let _ = writeln!(out, "your own {name}.md: a guide has no field {field:?}");
        }
        let scope = split(&text).ok().and_then(|(head, _)| head.scope);
        if let Some(scope) = scope.filter(|s| !fits(s, origin.as_deref())) {
            let from = origin
                .as_deref()
                .unwrap_or("nowhere that Git names as origin");
            let _ = writeln!(
                out,
                "your own {name}.md is not for this repository: its scope is {scope}, and this one comes from {from}"
            );
        }
    }
    let folder = own_folder("guides").map_or(String::new(), |f| {
        format!(" Lines only for you go in {}.", f.display())
    });
    let notes = files.config.as_ref().map_or("", |c| c.notes.as_str());
    let _ = writeln!(
        out,
        "\n{}. undercar guide NAME prints one. A file with the same name in {notes}/guides/ adds to it for everyone here.{folder}",
        count(all.len(), "guide")
    );
    Ok(out)
}

/// The fields of a header that no guide has, such as one with a slip of the pen.
fn unknown(text: &str) -> Vec<String> {
    let raw = yaml(text).unwrap_or_default();
    let all: BTreeMap<String, IgnoredAny> = serde_saphyr::from_str(raw).unwrap_or_default();
    let all = all.into_keys();
    all.filter(|f| !FIELDS.contains(&f.as_str())).collect()
}

/// What is wrong with the guides of this repository.
pub fn problems(files: &Snapshot) -> Vec<String> {
    let Some(config) = &files.config else {
        return Vec::new();
    };
    let (_, bad) = load(files);
    let inside = format!("{}/", config.notes);
    // What a person keeps for themselves is not for others to fix.
    let mut out: Vec<_> = bad.into_iter().filter(|b| b.starts_with(&inside)).collect();
    for (path, text) in files.texts().filter(|(p, _)| config.is_guide(p)) {
        for field in unknown(text) {
            out.push(format!("{path}: a guide has no field {field:?}"));
        }
        let scope = split(text).ok().and_then(|(head, _)| head.scope);
        let wrong = scope.and_then(|s| need::misplaced(&s, &config.name));
        out.extend(wrong.map(|w| format!("{path}: {w}")));
        let general = GENERAL.iter().any(|(general, _)| *general == name(path));
        if !general && split(text).is_ok_and(|(head, _)| head.replaces) {
            out.push(format!(
                "{path}: replaces is set, and no general guide has this name"
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_recognized_with_options_and_never_from_other_words() {
        for (command, want, yes) in [
            ("git commit -m x", "git commit", true),
            (
                "cd a && A=1 /usr/bin/git -C b --no-pager add .",
                "git add",
                true,
            ),
            ("git -c user.name=x commit", "git commit", true),
            ("git log --grep add", "git add", false),
            ("git commit -m 'git add'", "git add", false),
            ("echo git add", "git add", false),
            ("git", "git add", false),
            ("cat <<E\ngit add\nE", "git add", false),
            ("cat > m <<'E'\nfix\nE\ngit add a", "git add", true),
            (
                "git commit -m \"$(cat <<'E'\nit's\nE\n)\"",
                "git commit",
                true,
            ),
            ("if true; then git add a; fi", "git add", true),
            ("echo \"do; git add x\"", "git add", false),
            ("python -m pytest -q", "python -m pytest", true),
            ("git checkout main", "git checkout -b", false),
            ("cargo test", "cargo", true),
        ] {
            assert_eq!(runs(command, want), yes, "{command}");
        }
    }

    #[test]
    fn the_general_guides_are_complete_short_and_fit_any_repository() {
        for (name, text) in GENERAL {
            let (head, body) = split(text).unwrap();
            assert!(head.when.is_some(), "{name}");
            assert!(body.len() <= MAX, "{name}");
            // The start guide also says how to read a request, where the costliest mistakes begin.
            let words = if name == "start" { 350 } else { 300 };
            assert!(body.split_whitespace().count() <= words, "{name}");
            // Only the one that says how to use Undercar names it.
            let named = body.to_lowercase().contains("undercar");
            assert_eq!(named, name == "start", "{name}");
        }
    }
}
