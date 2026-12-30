//! What a note's header has to say, beyond being readable. Only `check` asks for it, so that an
//! unfinished note still shows what it has.
use crate::{
    codes::{Code, Config},
    header::{FIELDS, Header},
    need::{self, Scope},
};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use serde::de::IgnoredAny;
use std::collections::{BTreeMap, BTreeSet};

/// Types that are about certain files, so that an agent sees them there.
const PLACED: [&str; 7] = ["030", "220", "230", "410", "430", "520", "530"];
/// Words of a note that answers one question. Few that are longer do.
pub(crate) const LONG: usize = 600;

/// The sources that a text cites, such as `1` for `[S1]`. An example in code cites nothing.
fn cited(body: &str) -> BTreeSet<String> {
    let (mut text, mut code) = (String::new(), false);
    for event in Parser::new_ext(body, Options::ENABLE_TABLES) {
        match event {
            Event::Start(Tag::CodeBlock(_)) => code = true,
            Event::End(TagEnd::CodeBlock) => code = false,
            Event::Text(t) if !code => text += &t,
            _ => text.push(' '),
        }
    }
    let parts = text.split("[S").skip(1);
    let ends = parts.filter_map(|p| Some(p.split_once(']')?.0));
    let ends = ends.filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()));
    ends.map(str::to_owned).collect()
}

/// Whether a text is a day such as `2026-12-23`.
fn day(text: &str) -> bool {
    text.parse::<jiff::civil::Date>().is_ok() && text.len() == 10
}

/// What is wrong with the header of a note in this repository. `yaml` is the length of the header.
pub fn problems(header: &Header, text: &str, yaml: usize) -> Vec<String> {
    let mut out = Vec::new();
    let raw = text[..yaml].trim_start_matches("---");
    let all: BTreeMap<String, IgnoredAny> = serde_saphyr::from_str(raw).unwrap_or_default();
    for field in all.keys().filter(|f| !FIELDS.contains(&f.as_str())) {
        out.push(format!("the header has no field {field:?}"));
    }
    if header.by().is_empty() {
        out.push("by is empty. It takes a person's name, agent, or a list of both".into());
    }
    let body = text[yaml..].strip_prefix("---").unwrap_or_default();
    let heading = body.lines().find(|l| !l.trim().is_empty());
    if heading.and_then(|l| l.strip_prefix("# ")) != Some(header.title.as_str()) {
        out.push("the text must start with the title as its heading".into());
    }
    let mut known = BTreeSet::new();
    for source in &header.sources {
        let id = source.id.as_deref().and_then(|id| id.strip_prefix('S'));
        let Some(id) = id else {
            out.push("a source needs an id such as S1".into());
            continue;
        };
        if !known.insert(id.to_owned()) {
            out.push(format!("two sources have the id S{id}"));
        }
        if source.url.as_deref().is_none_or(|u| u.trim().is_empty()) {
            out.push(format!("source S{id} needs a url"));
        }
        if !source.read.as_deref().is_some_and(day) {
            out.push(format!(
                "source S{id} needs the day it was read, such as read: 2026-12-23"
            ));
        }
    }
    let cited = cited(body);
    for id in cited.difference(&known) {
        out.push(format!(
            "the text cites [S{id}], which sources does not have"
        ));
    }
    for id in known.difference(&cited) {
        out.push(format!("nothing in the text cites source [S{id}]"));
    }
    if let Some(verified) = &header.verified {
        let good = verified.split_once(" at ").is_some_and(|(date, commit)| {
            let hex = commit.bytes().all(|b| b.is_ascii_hexdigit());
            day(date) && hex && (7..=40).contains(&commit.len())
        });
        if !good {
            out.push("verified takes a day and a commit, such as 2026-12-23 at e8a1d0a".into());
        }
    }
    if header.is_archived() {
        return out;
    }
    let kind = Code::parse(&header.code).map_or("", |c| c.kind);
    let branch = header.scope.as_deref().map(Scope::parse);
    let branch = branch.is_some_and(|s| s.is_ok_and(|s| s.branch.is_some()));
    if header.scope.is_some() && (kind != need::KIND || !branch) {
        out.push("scope takes OWNER/NAME@BRANCH, and only in a task, for the branch that it is worked on. A text for the whole repository is a guide".into());
    }
    if PLACED.contains(&kind) && header.files.is_empty() {
        out.push(format!(
            "type {} needs files, so that agents see it there",
            header.kind()
        ));
    }
    if kind == "330" && header.sources.is_empty() && header.verified.is_none() {
        out.push("research needs sources or verified, or nobody can check it".into());
    }
    out
}

/// How many words a note has, if it has so many that it hardly answers only one question.
pub(crate) fn long(header: &Header, text: &str) -> Option<usize> {
    let body = text.split_once("\n---\n").map_or(text, |(_, body)| body);
    let words = body.split_whitespace().count();
    (words > LONG && !header.is_archived()).then_some(words)
}

/// What a reader should look at, though it stops nothing.
pub fn hints(config: &Config, header: &Header, text: &str, template: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    for tag in header.tags.iter().filter(|t| !config.tags.contains_key(*t)) {
        let all: Vec<_> = config.tags.keys().map(String::as_str).collect();
        out.push(format!(
            "the tag {tag:?} is not under [tags] in .undercar.toml. {}",
            match all.is_empty() {
                true => "Add it there, or take it out".to_owned(),
                false => format!("Use {}, or add it there", all.join(", ")),
            }
        ));
    }
    let template = match header.scope {
        Some(_) => Some(need::TEMPLATE),
        None => template,
    };
    let asks = template.is_some_and(|t| prompts(t).any(|p| text.contains(p)));
    if asks && !header.is_archived() {
        out.push("a question of the template is still in it. Answer it or take it out".into());
    }
    if let Some(words) = long(header, text) {
        out.push(format!(
            "it has {words} words, and an agent that needs one part reads all of them. If it answers more than one question, give each a note of its own that names its files or functions"
        ));
    }
    out
}

/// The comments in which a template says what to write, with their marks.
fn prompts(template: &str) -> impl Iterator<Item = &str> {
    let (head, body) = template.split_once("\n---\n").unwrap_or(("", template));
    let head = head.lines().filter_map(|l| Some(&l[l.find(" # ")?..]));
    let starts = body.match_indices("<!--").map(|(at, _)| &body[at..]);
    head.chain(starts.filter_map(|p| Some(&p[..p.find("-->")? + 3])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(kind: &str, extra: &str, body: &str) -> Vec<String> {
        let text = format!(
            "---\nid: 01a28b06-1b78-7707-8f3c-74f5967f2faa\ncode: AB-01-01-01-{kind}-001\ntitle: Why?\nstatus: current\n{extra}---\n\n# Why?\n\n{body}\n"
        );
        let (header, yaml) = Header::parse(&text).unwrap();
        problems(&header, &text, yaml)
    }

    #[test]
    fn a_complete_header_has_no_problems() {
        let files = "by: agent\nfiles: [src/a.rs]\n";
        assert!(look("520", files, "Because.").is_empty());
        let source = "by: [Kim, agent]\nsources:\n  - {id: S1, url: \"https://a.example\", read: 2026-12-19, version: 3}\n";
        assert!(look("330", source, "It is so [S1].").is_empty());
        let measured = "by: agent\nverified: 2026-12-23 at e8a1d0a\n";
        assert!(look("330", measured, "It took 3 s.").is_empty());
    }

    #[test]
    fn every_gap_is_named() {
        for (kind, extra, body, want) in [
            ("010", "", "Text", "by is empty"),
            (
                "010",
                "by: agent\nsource: []\n",
                "Text",
                "no field \"source\"",
            ),
            ("520", "by: agent\n", "Text", "needs files"),
            ("330", "by: agent\n", "Text", "needs sources or verified"),
            ("010", "by: agent\n", "So it is [S2].", "cites [S2]"),
            (
                "010",
                "by: agent\nsources: [{id: S1, url: a, read: 2026-12-19}]\n",
                "Text",
                "nothing in the text cites source [S1]",
            ),
            (
                "010",
                "by: agent\nsources: [{id: S1, url: a, read: soon}]\n",
                "Text [S1]",
                "needs the day",
            ),
            ("010", "by: agent\n", "Not `[S1]`, but [S3].", "cites [S3]"),
            (
                "010",
                "by: agent\nverified: today\n",
                "Text",
                "a day and a commit",
            ),
        ] {
            let found = look(kind, extra, body);
            assert!(found.iter().any(|p| p.contains(want)), "{want}: {found:?}");
        }
    }

    #[test]
    fn a_note_with_many_words_is_named_until_it_is_archived() {
        let note = |status: &str, words: usize| {
            let text = format!(
                "---\nid: 01a28b06-1b78-7707-8f3c-74f5967f2faa\ncode: AB-01-01-01-010-001\ntitle: Why?\nstatus: {status}\n---\n\n{}\n",
                "word ".repeat(words)
            );
            long(&Header::parse(&text).unwrap().0, &text)
        };
        assert_eq!(note("current", LONG), None);
        assert_eq!(note("current", LONG + 1), Some(LONG + 1));
        assert_eq!(note("archived", LONG + 1), None);
    }

    #[test]
    fn only_a_whole_question_counts_as_left_over() {
        let template = "---\nby: # who\n---\n\n# \n\n**Not this:** <!-- why -->\n";
        let all: Vec<_> = prompts(template).collect();
        assert_eq!(all, [" # who", "<!-- why -->"]);
    }
}
