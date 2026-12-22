//! The YAML header every note starts with.
use crate::{
    Result,
    codes::{self, Code},
};
use pulldown_cmark::{Event, Options, Parser, Tag};
use serde::Deserialize;
use std::collections::BTreeMap;

pub const STATUSES: [&str; 4] = ["proposed", "current", "historical", "superseded"];

#[derive(Deserialize)]
pub struct Archived {
    /// The status before.
    pub from: String,
}

#[derive(Deserialize)]
pub struct Header {
    /// UUIDv7. It never changes, even when the note moves.
    pub id: uuid::Uuid,
    /// The readable name, which other notes link to.
    pub ata: String,
    /// Earlier names, so that an old mention can still be found.
    #[serde(default)]
    pub was: Vec<String>,
    /// Other components this note is about.
    #[serde(default)]
    pub also: Vec<String>,
    pub title: String,
    pub scope: String,
    pub status: String,
    /// What `restore` brings back.
    pub archived: Option<Archived>,
    #[serde(default)]
    pub related: Vec<String>,
    #[serde(default)]
    pub relations: BTreeMap<String, String>,
    kind: Option<String>,
}

impl Header {
    /// Returns the header and the length of its YAML, which stops before the closing delimiter.
    pub fn parse(text: &str) -> Result<(Self, usize)> {
        let mut events =
            Parser::new_ext(text, Options::ENABLE_YAML_STYLE_METADATA_BLOCKS).into_offset_iter();
        let Some((Event::Start(Tag::MetadataBlock(_)), span)) = events.next() else {
            return Err("expected note front matter".into());
        };
        if span.start != 0 {
            return Err("expected opening note header".into());
        }
        let raw = text[span]
            .trim_end()
            .strip_suffix("---")
            .ok_or("unclosed note header")?;
        // The parser quotes the note in its message, so keep only a fixed text.
        let header: Self = serde_saphyr::from_str(raw).map_err(|_| "invalid note YAML")?;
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
        if Code::parse(&self.ata).is_none() {
            return fail("ata must be a code such as UN-01-02-01-040-001");
        }
        if self.title.trim().is_empty() || self.scope.trim().is_empty() {
            return fail("title and scope must not be empty");
        }
        if !STATUSES.contains(&self.status.as_str()) {
            return fail("status must be proposed, current, historical or superseded");
        }
        if !self
            .related
            .iter()
            .chain(&self.was)
            .all(|c| Code::parse(c).is_some())
        {
            return fail("related and was must list codes");
        }
        if !self.also.iter().all(|c| codes::is_component(c)) {
            return fail("also must list components such as 01-02-01");
        }
        for (target, label) in &self.relations {
            if !self.related.contains(target)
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
        Code::parse(&self.ata)
            .and_then(|c| codes::type_name(c.kind))
            .unwrap_or_default()
    }
}
