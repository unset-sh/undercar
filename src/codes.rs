//! The naming standard in code: note types, common components and the code grammar.
//! CODES.md in the notes folder is generated from here and `.undercar.toml`.
use crate::{Result, sync::Mode};
use std::{collections::BTreeMap, fmt};

/// A note type. The number is what a code carries, the name is what people say.
pub struct Type {
    pub number: &'static str,
    pub name: &'static str,
    /// What belongs in it.
    pub holds: &'static str,
    /// What `undercar init` puts in the repository, where people can change it.
    pub template: &'static str,
}

macro_rules! types {
    ($($number:literal $name:literal $holds:literal,)*) => {
        &[$(Type {
            number: $number,
            name: $name,
            holds: $holds,
            template: include_str!(concat!("templates/", $number, "-", $name, ".txt")),
        }),*]
    };
}

pub const TYPES: &[Type] = types! {
    "010" "concept" "What something is and how its parts work together, where no single file shows it.",
    "030" "code-note" "Why one piece of code is the way it is, when a short comment cannot hold it.",
    "040" "design" "How something that is not built yet will work.",
    "110" "runbook" "The steps to do or check something, and what to do when one fails.",
    "120" "task" "Planned work that is not finished, for whoever opens the files it will change.",
    "140" "handoff" "Unfinished work that the next agent should continue.",
    "220" "invariant" "Something that must always or never be true of the program, whatever changes.",
    "230" "standard" "How people and agents must do something in this repository.",
    "330" "research" "What was found out by reading, measuring or watching, and what follows from it.",
    "410" "finding" "A known problem, an attempt that was dropped, or what a tool reports and whether it is real.",
    "430" "situations" "What to try before a change of these files is done, because it broke earlier ones.",
    "520" "decision" "A choice that was made and carried out, with its reason.",
    "530" "guidance" "What a person corrected, and in which situation it applies. It never binds anyone.",
    "540" "question" "What only a person can decide and nobody has decided yet, and what waits for it.",
};

/// Types that take no new notes, and what replaced them. Archived notes and old commits still
/// use their numbers.
const RETIRED: [(&str, &str, Option<&str>); 9] = [
    ("020", "concept-map", None),
    ("130", "checklist", Some("runbook")),
    ("210", "specification", None),
    ("240", "pattern", Some("runbook")),
    ("310", "test-scenario", Some("runbook")),
    ("320", "evaluation", Some("research")),
    ("340", "evidence", Some("research")),
    ("420", "warning", Some("finding")),
    ("510", "architecture-decision", Some("decision")),
];

/// Used when a note is not sorted into an exact type yet.
pub const GROUPS: [(&str, &str); 6] = [
    ("000", "what it is"),
    ("100", "how to do it"),
    ("200", "what must hold"),
    ("300", "tests and results"),
    ("400", "problems"),
    ("500", "decisions"),
];

/// System 00 means the same in every repository.
const COMMON: [(&str, &str, &str); 7] = [
    (
        "00-00-00",
        "Whole project",
        "what the project is for, its goals and its plan",
    ),
    (
        "00-01-00",
        "Names and codes",
        "how notes and code are identified, and how that changes",
    ),
    (
        "00-02-00",
        "How agents work here",
        "instructions, workflows and skills",
    ),
    (
        "00-03-00",
        "Build, test and CI",
        "how to build the project and prove that a change works",
    ),
    (
        "00-04-00",
        "Security and access",
        "what must stay private, and who may do what",
    ),
    (
        "00-05-00",
        "Releases and deployment",
        "how a version is shipped and run",
    ),
    (
        "00-06-00",
        "Outside tools",
        "comparing, choosing and upgrading other software",
    ),
];

/// Accepts a type number, a group number or a type name.
pub fn type_number(raw: &str) -> Option<&'static str> {
    TYPES
        .iter()
        .find(|t| t.number == raw || t.name == raw)
        .map(|t| t.number)
        .or_else(|| {
            RETIRED
                .iter()
                .find(|t| t.0 == raw || t.1 == raw)
                .map(|t| t.0)
        })
        .or_else(|| GROUPS.iter().find(|g| g.0 == raw).map(|g| g.0))
}

/// Why a type takes no new notes, if it does not.
pub fn retired(number: &str) -> Option<String> {
    let (_, name, new) = RETIRED.iter().find(|t| t.0 == number)?;
    let new = new.map_or("Pick another type".to_owned(), |n| format!("Use {n}"));
    Some(format!("the type {name} is retired. {new}"))
}

pub fn type_name(number: &str) -> Option<&'static str> {
    TYPES
        .iter()
        .find(|t| t.number == number)
        .map(|t| t.name)
        .or_else(|| RETIRED.iter().find(|t| t.0 == number).map(|t| t.1))
        .or_else(|| GROUPS.iter().find(|g| g.0 == number).map(|_| "unsorted"))
}

fn digits(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|c| c.is_ascii_digit())
}

pub fn is_component(s: &str) -> bool {
    let mut parts = s.split('-');
    parts.by_ref().take(3).filter(|p| digits(p, 2)).count() == 3 && parts.next().is_none()
}

fn is_product(s: &str) -> bool {
    s.len() == 2 && s.bytes().all(|c| c.is_ascii_uppercase())
}

/// One note name, such as `UN-02-04-01-040-002`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Code {
    pub product: String,
    pub component: String,
    pub kind: &'static str,
    pub number: u16,
}

impl Code {
    pub const LEN: usize = 19;

    pub fn parse(raw: &str) -> Option<Self> {
        // The length check first makes the slices below safe on ASCII input.
        if raw.len() != Self::LEN || !raw.is_ascii() {
            return None;
        }
        let (product, component) = (&raw[..2], &raw[3..11]);
        let (kind, number) = (&raw[12..15], &raw[16..]);
        let dashes = [2, 11, 15].iter().all(|&i| raw.as_bytes()[i] == b'-');
        if !dashes || !is_product(product) || !is_component(component) || !digits(number, 3) {
            return None;
        }
        Some(Self {
            product: product.into(),
            component: component.into(),
            kind: type_number(kind)?,
            number: number.parse().ok().filter(|&n| n > 0)?,
        })
    }

    /// The code a file is named after, for `UN-01-02-01-040-001-topic.md` and its data files.
    pub fn of_file(path: &str) -> Option<Self> {
        let name = path.rsplit('/').next().unwrap_or(path);
        let first = find(name).next().filter(|(at, _)| *at == 0);
        first.map(|(_, code)| code)
    }

    pub fn series(&self) -> String {
        format!("{}-{}-{}", self.product, self.component, self.kind)
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}-{:03}", self.series(), self.number)
    }
}

/// Every valid code in a text, with its byte offset. A longer run of letters or digits is no code.
pub fn find(text: &str) -> impl Iterator<Item = (usize, Code)> + '_ {
    let bytes = text.as_bytes();
    let word = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_alphanumeric);
    (0..(text.len() + 1).saturating_sub(Code::LEN)).filter_map(move |i| {
        if (i > 0 && word(i - 1)) || word(i + Code::LEN) {
            return None;
        }
        let code = Code::parse(text.get(i..i + Code::LEN)?)?;
        Some((i, code))
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Component {
    pub name: String,
    pub holds: String,
    /// `proposed` until a person approves it, `retired` once it takes no new notes.
    pub status: Option<String>,
}

/// The part of `.undercar.toml` that names things.
#[derive(Clone)]
pub struct Config {
    pub name: String,
    pub product: String,
    /// The folder that holds every note, such as `undercar`.
    pub notes: String,
    /// The folder name of each system in it, by number.
    systems: BTreeMap<String, String>,
    /// Repositories worth connecting. This only suggests, because Git is shared.
    pub related: Vec<String>,
    pub components: BTreeMap<String, Component>,
    /// Subjects that cut across the components, and what each covers.
    pub tags: BTreeMap<String, String>,
    /// Existing tools that agents are told about, and what each uses here.
    pub tools: BTreeMap<String, Vec<String>>,
    /// The skills that are listed for a kind of task, best first, where this repository chose.
    pub skills: BTreeMap<String, Vec<String>>,
    /// Whether an agent is told about unfinished work and rules when it gets a task.
    pub task: bool,
    /// Whether an agent sees the notes about a file when it opens it.
    pub file_open: bool,
    /// Whether the tests of touched rules run when an agent finishes.
    pub finish: bool,
    /// Where the logs of agents' sessions are collected: `origin` or an address.
    pub share: Option<String>,
    /// What `undercar sync` and the hook send and fetch, for parts that are named here.
    pub sync: BTreeMap<String, Mode>,
    /// Reports of tests and other tools that lie elsewhere than usual.
    pub reports: Vec<String>,
    /// What the names of the notes' own branches start with. `None` keeps notes with the code.
    pub branch: Option<String>,
    /// Types that change only with a person's yes, if notes have their own branches.
    approve: Vec<String>,
    /// Names that Undercar does not know, such as `aprove`. They set nothing, which `check` and
    /// `status` say. Reading goes on, because a newer Undercar can know more names.
    pub unknown: Vec<String>,
}

/// Every name that `.undercar.toml` can have at the top.
const NAMES: [&str; 15] = [
    "name",
    "product",
    "notes",
    "branch",
    "approve",
    "related",
    "reports",
    "systems",
    "components",
    "tags",
    "tools",
    "skills",
    "hooks",
    "log",
    "sync",
];

/// Rules, decisions and designs. A wrong one would mislead every agent.
const APPROVE: [&str; 6] = ["040", "210", "220", "230", "510", "520"];

impl Config {
    pub fn parse(raw: &str) -> Result<Self> {
        let doc = raw.parse::<toml_edit::DocumentMut>().map_err(|e| {
            let line = e.span().map(|s| raw[..s.start].matches('\n').count() + 1);
            let line = line.map(|l| format!(" in line {l}")).unwrap_or_default();
            format!("invalid TOML{line}: {}", e.message().replace('\n', ", "))
        })?;
        let names = doc.iter().map(|(name, _)| name);
        let names = names.filter(|n| !NAMES.contains(n));
        let mut unknown: Vec<_> = names.map(str::to_owned).collect();
        let text = |key: &str| {
            doc.get(key)
                .and_then(|v| v.as_str())
                .map(str::to_owned)
                .ok_or_else(|| format!(".undercar.toml needs {key} = \"...\""))
        };
        let product = text("product")?;
        if !is_product(&product) {
            return Err("product must be two capital letters".into());
        }
        let mut components: BTreeMap<_, _> = COMMON
            .iter()
            .map(|(code, name, holds)| {
                let (name, holds) = ((*name).into(), (*holds).into());
                let status = None;
                (
                    (*code).to_owned(),
                    Component {
                        name,
                        holds,
                        status,
                    },
                )
            })
            .collect();
        let own = match doc.get("components") {
            Some(item) => item.as_table_like().ok_or("components must be a table")?,
            None => &toml_edit::Table::new(),
        };
        for (code, item) in own.iter() {
            if !is_component(code) || code.starts_with("00-") {
                return Err(format!(
                    "component {code:?} must look like 01-02-03, and system 00 is built in"
                )
                .into());
            }
            let fields = item.as_table_like().into_iter().flat_map(|t| t.iter());
            let fields = fields.filter(|(name, _)| !["name", "holds", "status"].contains(name));
            unknown.extend(fields.map(|(name, _)| format!("components.{code}.{name}")));
            let field = |key: &str| {
                let value = item.get(key).and_then(|v| v.as_str()).map(str::trim);
                value.filter(|v| !v.is_empty()).map(str::to_owned)
            };
            let status = field("status");
            let known = matches!(status.as_deref(), None | Some("proposed" | "retired"));
            if !known || item.get("status").is_some() && status.is_none() {
                return Err(
                    format!("component {code}: status can only be proposed or retired").into(),
                );
            }
            let (Some(name), Some(holds)) = (field("name"), field("holds")) else {
                return Err(format!("component {code} needs a name and a holds sentence").into());
            };
            let component = Component {
                name,
                holds,
                status,
            };
            components.insert(code.into(), component);
        }
        let mut systems = BTreeMap::from([("00".to_owned(), "common".to_owned())]);
        if let Some(item) = doc.get("systems") {
            let table = item.as_table_like().ok_or("systems must be a table")?;
            for (number, item) in table.iter() {
                let name = item.as_str().unwrap_or_default();
                let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
                if !is_component(&format!("{number}-00-00"))
                    || number == "00"
                    || name.is_empty()
                    || !name.chars().all(plain)
                {
                    return Err(format!(
                        "system {number:?} must look like 01 = \"short-name\", and 00 is built in"
                    )
                    .into());
                }
                systems.insert(number.into(), name.into());
            }
        }
        if let Some(code) = components.keys().find(|c| !systems.contains_key(&c[..2])) {
            let system = &code[..2];
            return Err(format!(
                "component {code} needs a folder name for its system. Add {system} = \"short-name\" under [systems]"
            )
            .into());
        }
        let mut tags = BTreeMap::new();
        if let Some(item) = doc.get("tags") {
            let table = item.as_table_like().ok_or("tags must be a table")?;
            for (tag, item) in table.iter() {
                let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
                let holds = item.as_str().map(str::trim).filter(|h| !h.is_empty());
                let holds = holds.filter(|_| tag.chars().all(plain)).ok_or_else(|| {
                    format!(
                        "tag {tag:?} must look like security = \"what it covers, in one sentence\""
                    )
                })?;
                tags.insert(tag.to_owned(), holds.to_owned());
            }
        }
        let related = match doc.get("related") {
            Some(item) => {
                let names = item.as_array().ok_or("related must be a list of names")?;
                let names = names.iter().map(|v| v.as_str().map(str::to_owned));
                let names = names.collect::<Option<Vec<_>>>();
                let plain =
                    |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/');
                names
                    .filter(|n| {
                        n.iter()
                            .all(|n| n.split('/').count() == 2 && n.chars().all(plain))
                    })
                    .ok_or("related needs names such as \"owner/repository\"")?
            }
            None => Vec::new(),
        };
        let reports = match doc.get("reports") {
            Some(item) => {
                let paths = item.as_array().ok_or("reports must be a list of paths")?;
                let paths = paths.iter().map(|v| v.as_str().map(str::to_owned));
                let inside = |p: &String| {
                    let mut parts = p.split(['/', '\\']);
                    !p.contains(['\n', '\r', ':']) && parts.all(|p| !p.is_empty() && p != "..")
                };
                let paths = paths.collect::<Option<Vec<_>>>();
                paths.filter(|p| p.iter().all(inside)).ok_or(
                    "reports needs paths in this repository, such as \"build/coverage.lcov\"",
                )?
            }
            None => Vec::new(),
        };
        let mut tools = BTreeMap::new();
        if let Some(item) = doc.get("tools") {
            let table = item.as_table_like().ok_or("tools must be a table")?;
            for (name, item) in table.iter() {
                let list = item.as_array().map(|a| a.iter().map(|v| v.as_str()));
                let list = list.and_then(|a| a.map(|v| v.map(str::to_owned)).collect());
                // They become code in AGENTS.md, one line each.
                let plain = |v: &String| !v.contains(['`', '\n', '\r']) && !v.trim().is_empty();
                let list = list.filter(|l: &Vec<_>| !l.is_empty() && l.iter().all(plain));
                let list = list.ok_or_else(|| format!("tool {name} needs a list of texts"))?;
                if crate::tools::find(name).is_none() {
                    unknown.push(format!("tools.{name}"));
                }
                tools.insert(name.to_owned(), list);
            }
        }
        let mut skills = BTreeMap::new();
        if let Some(item) = doc.get("skills") {
            let table = item.as_table_like().ok_or("skills must be a table")?;
            for (kind, item) in table.iter() {
                let list = item.as_array().map(|a| a.iter().map(|v| v.as_str()));
                let list = list.and_then(|a| a.map(|v| v.map(str::to_owned)).collect());
                let list =
                    list.ok_or_else(|| format!("skills {kind} needs a list of names of skills"))?;
                skills.insert(kind.to_owned(), list);
            }
        }
        let (mut task, mut file_open, mut finish) = (true, true, true);
        if let Some(item) = doc.get("hooks") {
            let table = item.as_table_like().ok_or("hooks must be a table")?;
            for (name, item) in table.iter() {
                match (name, item.as_bool()) {
                    ("task", Some(on)) => task = on,
                    ("file_open", Some(on)) => file_open = on,
                    ("finish", Some(on)) => finish = on,
                    _ => return Err("hooks takes only task, file_open and finish, each true or false. undercar hooks says where the others are".into()),
                }
            }
        }
        let mut share = None;
        if let Some(item) = doc.get("log") {
            let table = item.as_table_like().ok_or("log must be a table")?;
            for (name, item) in table.iter() {
                let place = item.as_str().filter(|_| name == "share");
                let good = |p: &&str| *p == "origin" || crate::connect::address(p).is_some();
                let place = place.filter(good).ok_or(
                    "log takes only share = \"origin\" or share = \"github.com/OWNER/NAME\"",
                )?;
                share = Some(place.to_owned());
            }
        }
        let mut sync = BTreeMap::new();
        if let Some(item) = doc.get("sync") {
            let table = item.as_table_like().ok_or("sync must be a table")?;
            for (part, item) in table.iter() {
                let most = match part {
                    "notes" | "logs" => Some(Mode::Both),
                    "repos" | "github" => Some(Mode::Fetch),
                    _ => None,
                };
                let mode = item.as_str().and_then(Mode::parse);
                let mode = mode.filter(|m| most.is_some_and(|most| *m <= most)).ok_or(
                    "sync takes notes and logs, each \"both\", \"fetch\" or \"off\", and repos and github, each \"fetch\" or \"off\"",
                )?;
                sync.insert(part.to_owned(), mode);
            }
        }
        let branch = match doc.get("branch") {
            Some(item) => {
                let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
                let name = item
                    .as_str()
                    .filter(|n| !n.is_empty() && n.chars().all(plain));
                let name = name.filter(|n| !n.starts_with('-'));
                Some(
                    name.ok_or("branch must be one word, such as \"undercar\"")?
                        .to_owned(),
                )
            }
            None => None,
        };
        let approve = match doc.get("approve") {
            Some(item) => {
                let list = item.as_array().ok_or("approve must be a list of types")?;
                let list = list.iter().map(|v| v.as_str().and_then(type_number));
                let list = list
                    .map(|t| t.map(str::to_owned))
                    .collect::<Option<Vec<_>>>();
                list.ok_or("approve needs numbers or names of types, such as \"230\"")?
            }
            None => APPROVE.map(str::to_owned).to_vec(),
        };
        let notes = match doc.get("notes") {
            Some(item) => item.as_str().ok_or("notes must be the name of a folder")?,
            None => "undercar",
        };
        Ok(Self {
            name: text("name")?,
            product,
            notes: notes.trim_matches('/').into(),
            systems,
            related,
            components,
            tags,
            tools,
            skills,
            task,
            file_open,
            finish,
            share,
            sync,
            reports,
            branch,
            approve,
            unknown,
        })
    }

    /// Whether a note, by its file name, changes only with a person's yes.
    pub fn needs_yes(&self, path: &str) -> bool {
        // A template shapes every later note of its type, and a guide or skill every task of its
        // kind. The scripts of a skill also run on the machines of others.
        path.starts_with("templates/")
            || path.starts_with("guides/")
            || path.starts_with("skills/")
            || Code::of_file(path).is_some_and(|c| self.approve.iter().any(|t| t == c.kind))
    }

    /// The path inside the notes folder, if the notes have branches of their own.
    pub fn on_branch<'p>(&self, path: &'p str) -> Option<&'p str> {
        self.branch.as_ref()?;
        path.strip_prefix(&self.notes)?.strip_prefix('/')
    }

    /// The folder for notes of a component. Only an unknown system has none.
    pub fn folder(&self, component: &str) -> Option<String> {
        let system = component.get(..2)?;
        let name = self.systems.get(system)?;
        Some(format!("{}/{system}-{name}", self.notes))
    }

    /// The folder for archived notes of every system.
    pub fn archive(&self) -> String {
        format!("{}/archive", self.notes)
    }

    /// Where people can change what `undercar new` writes for a type.
    pub fn template_path(&self, kind: &Type) -> String {
        format!("{}/templates/{}-{}.md", self.notes, kind.number, kind.name)
    }

    /// Whether a file is a template, which says nothing about the code.
    pub fn is_template(&self, path: &str) -> bool {
        let inside = path.strip_prefix(&self.notes);
        inside.is_some_and(|p| p.starts_with("/templates/"))
    }

    /// Whether a file is a guide for a kind of task.
    pub fn is_guide(&self, path: &str) -> bool {
        let inside = path.strip_prefix(&self.notes);
        let file = inside.and_then(|p| p.strip_prefix("/guides/")?.strip_suffix(".md"));
        file.is_some_and(|name| !name.is_empty() && !name.contains('/'))
    }

    /// Whether a file belongs to a skill, or says what a good result is.
    pub fn is_skill(&self, path: &str) -> bool {
        let inside = path.strip_prefix(&self.notes);
        inside.is_some_and(|p| p.starts_with("/skills/"))
    }

    /// Where the generated list is.
    pub fn codes_path(&self) -> String {
        format!("{}/CODES.md", self.notes)
    }

    /// The short list an agent keeps in context, also committed as CODES.md in the notes folder.
    pub fn list(&self) -> String {
        let p = &self.product;
        let mut out = format!(
            "# Codes\n\n\
             Generated by `undercar codes --write` from `.undercar.toml`. Do not edit.\n\n\
             {p}-SS-SS-CC-TTT-NNN = product, component, type, number. Use 00 at any level, or type 000, when unsure. \
             `undercar new COMPONENT TYPE TITLE --name WORDS` creates a note with the next number.\n"
        );
        for common in [true, false] {
            let title = if common {
                "Common to every repository"
            } else {
                &self.name
            };
            out += &format!("\n## {title}\n");
            let own = self.components.iter();
            let own = own.filter(|(code, _)| code.starts_with("00-") == common);
            for (at, (code, c)) in own.enumerate() {
                if at == 0 {
                    out.push('\n');
                }
                let status = c.status.as_ref().map(|s| format!(" ({s})"));
                let status = status.unwrap_or_default();
                out += &format!("- {code} {}{status}: {}\n", c.name, c.holds);
            }
        }
        out += "\n## Types\n\n";
        for (group, meaning) in GROUPS {
            out += &format!("- {group} {meaning}\n");
            for t in TYPES.iter().filter(|t| t.number[..1] == group[..1]) {
                out += &format!("  - {} {}: {}\n", t.number, t.name, t.holds);
            }
        }
        if !self.tags.is_empty() {
            out += "\n## Tags\n\n";
            for (tag, holds) in &self.tags {
                out += &format!("- {tag}: {holds}\n");
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_and_reject_other_shapes() {
        let code = Code::parse("UN-02-04-01-040-002").unwrap();
        assert_eq!(code.to_string(), "UN-02-04-01-040-002");
        assert_eq!(code.series(), "UN-02-04-01-040");
        for bad in [
            "UN-02-04-01-040-000",
            "UN-02-04-01-045-002",
            "UN-02-04-040-002",
            "un-02-04-01-040-002",
            "UN-02-04-01-040-0021",
            "UN-02-04-01-040-02",
            "UN_02-04-01-040-002",
            "UN-02-04-01-040-00é",
            "DSG-001",
        ] {
            assert_eq!(Code::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn finds_codes_only_at_word_edges() {
        let text = "é [UN-01-01-01-040-001](UN-01-01-01-040-002-topic.md) XUN-01-01-01-040-003 UN-01-01-01-040-0045";
        let found: Vec<_> = find(text).map(|(i, c)| (i, c.number)).collect();
        assert_eq!(found, [(4, 1), (25, 2)]);
        assert_eq!(find("short").count(), 0);
    }

    #[test]
    fn groups_and_names_select_types() {
        assert_eq!(type_number("design"), Some("040"));
        assert_eq!(type_number("300"), Some("300"));
        assert_eq!(type_number("999"), None);
        assert_eq!(type_name("320"), Some("evaluation"));
        assert!(retired("320").unwrap().ends_with("Use research"));
        assert_eq!(retired("330"), None);
        assert_eq!(type_name("300"), Some("unsorted"));
        assert!(
            TYPES
                .iter()
                .all(|t| GROUPS.iter().any(|g| g.0[..1] == t.number[..1]))
        );
    }

    #[test]
    fn config_needs_a_sentence_for_every_component() {
        let config = |components: &str| {
            Config::parse(&format!(
                "name = \"org/repo\"\nproduct = \"AB\"\n[systems]\n01 = \"shop\"\n[components]\n{components}"
            ))
        };
        let good = config("\"01-02-00\" = { name = \"Pay\", holds = \"cards\" }\n").unwrap();
        assert_eq!(good.components.len(), COMMON.len() + 1);
        assert!(good.list().contains("- 01-02-00 Pay: cards\n"));
        assert_eq!(good.folder("01-02-00").unwrap(), "undercar/01-shop");
        assert_eq!(good.folder("00-00-00").unwrap(), "undercar/00-common");
        for bad in [
            "\"01-02-00\" = { name = \"Pay\" }",
            "\"02-02-00\" = { name = \"Pay\", holds = \"cards\" }",
            "\"1-2\" = { name = \"Pay\", holds = \"cards\" }",
            "\"00-09-00\" = { name = \"Pay\", holds = \"cards\" }",
            "\"01-02-00\" = { name = \"Pay\", holds = \"cards\", status = \"maybe\" }",
        ] {
            assert!(config(bad).is_err(), "{bad}");
        }
    }
}
