//! The YAML header every note starts with.
use crate::{
    Result,
    codes::{self, Code},
};
use pulldown_cmark::{Event, Options, Parser, Tag};
use serde::Deserialize;
use std::collections::BTreeMap;

pub const STATUSES: [&str; 3] = ["proposed", "current", "archived"];

/// Every field that a note may have. Another one is a slip of the pen, which `check` reports.
pub const FIELDS: [&str; 16] = [
    "id",
    "code",
    "was",
    "title",
    "status",
    "archived",
    "replaced_by",
    "by",
    "files",
    "checked_by",
    "issue",
    "based_on",
    "sources",
    "verified",
    "tags",
    "scope",
];

#[derive(Deserialize)]
pub struct Archived {
    /// The status before.
    pub from: String,
    pub reason: Option<String>,
    /// Only for a task whose end was proven: the commit at which that was.
    pub done: Option<String>,
}

/// Outside evidence. The text cites it as `[S1]`.
#[derive(Deserialize)]
pub struct Evidence {
    pub id: Option<String>,
    pub url: Option<String>,
    /// The day someone read it.
    #[serde(alias = "accessed_at")]
    pub read: Option<String>,
    #[serde(alias = "revision")]
    pub version: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Names {
    One(String),
    Many(Vec<String>),
}

/// The names `ata`, `related`, `accessed_at` and `revision` are those of notes in old commits.
#[derive(Deserialize)]
pub struct Header {
    /// UUIDv7. It never changes, even when the note moves.
    pub id: uuid::Uuid,
    /// The readable name, which other notes link to.
    #[serde(alias = "ata")]
    pub code: String,
    /// Earlier codes, so that an old mention can still be found.
    #[serde(default)]
    pub was: Vec<String>,
    pub title: String,
    /// The branch that a task is worked on, as `OWNER/NAME@BRANCH`. In old commits it names
    /// the repository.
    pub scope: Option<String>,
    pub status: String,
    /// What `restore` brings back.
    pub archived: Option<Archived>,
    /// The note that took over all of this one.
    pub replaced_by: Option<String>,
    by: Option<Names>,
    /// Where the note applies: a path, a folder, a pattern or `PATH#function`.
    #[serde(default)]
    pub files: Vec<String>,
    /// The tests or rule files that guard what the note says.
    #[serde(default)]
    pub checked_by: Vec<String>,
    pub issue: Option<String>,
    /// Earlier notes that this one rests on.
    #[serde(default, alias = "related")]
    pub based_on: Vec<String>,
    #[serde(default)]
    pub sources: Vec<Evidence>,
    /// When someone last compared the note with the code, as `DATE at COMMIT`.
    pub verified: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub relations: BTreeMap<String, String>,
    kind: Option<String>,
}

/// Whether a file starts with the header of a note, readable or not.
pub fn declared(text: &str) -> bool {
    text.strip_prefix("---\n").is_some_and(|rest| {
        let mut header = rest.lines().take_while(|l| *l != "---");
        header.any(|l| l.starts_with("code:") || l.starts_with("ata:"))
    })
}

/// The YAML at the start of a note or guide, with the opening delimiter.
pub fn yaml(text: &str) -> Result<&str> {
    let mut events =
        Parser::new_ext(text, Options::ENABLE_YAML_STYLE_METADATA_BLOCKS).into_offset_iter();
    let Some((Event::Start(Tag::MetadataBlock(_)), span)) = events.next() else {
        return Err("expected note front matter".into());
    };
    if span.start != 0 {
        return Err("expected opening note header".into());
    }
    let raw = text[span].trim_end().strip_suffix("---");
    Ok(raw.ok_or("unclosed note header")?)
}

impl Header {
    /// Returns the header and the length of its YAML, which stops before the closing delimiter.
    pub fn parse(text: &str) -> Result<(Self, usize)> {
        let raw = yaml(text)?;
        // The parser quotes the note in its message, so keep only a fixed text.
        let mut header: Self = serde_saphyr::from_str(raw).map_err(|_| "invalid note YAML")?;
        // What old commits call it.
        if matches!(header.status.as_str(), "historical" | "superseded") {
            header.status = "archived".into();
        }
        header.validate()?;
        Ok((header, raw.len()))
    }

    fn validate(&self) -> Result<()> {
        let fail = |why: &str| Err(why.into());
        if self.id.get_version_num() != 7 || self.id.get_variant() != uuid::Variant::RFC4122 {
            return fail("id must be a UUIDv7");
        }
        if self.kind.is_some() {
            return fail("remove kind, the type is part of the code");
        }
        if Code::parse(&self.code).is_none() {
            return fail("code must look like UN-01-02-01-040-001");
        }
        if self.title.trim().is_empty() {
            return fail("title must not be empty");
        }
        if !STATUSES.contains(&self.status.as_str()) {
            return fail("status must be proposed, current or archived");
        }
        if !self
            .based_on
            .iter()
            .chain(&self.was)
            .chain(&self.replaced_by)
            .all(|c| Code::parse(c).is_some())
        {
            return fail("based_on, was and replaced_by take codes");
        }
        for (target, label) in &self.relations {
            if !self.based_on.contains(target)
                || !matches!(
                    label.as_str(),
                    "supports" | "implements" | "checks" | "constrained-by" | "informed-by"
                )
            {
                return fail("invalid or undeclared relationship label");
            }
        }
        Ok(())
    }

    /// The name of the note's type, such as `design`.
    pub fn kind(&self) -> &'static str {
        Code::parse(&self.code)
            .and_then(|c| codes::type_name(c.kind))
            .unwrap_or_default()
    }

    /// Who wrote, asked for or decided it.
    pub fn by(&self) -> Vec<&str> {
        let all = match &self.by {
            None => &[][..],
            Some(Names::One(name)) => std::slice::from_ref(name),
            Some(Names::Many(names)) => names,
        };
        let all = all.iter().map(|n| n.trim());
        all.filter(|n| !n.is_empty()).collect()
    }

    pub fn is_archived(&self) -> bool {
        self.status == "archived"
    }
}
