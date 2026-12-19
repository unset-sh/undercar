use crate::{Result, is_id, passages::BUDGET};
use pulldown_cmark::{Event, Options, Parser, Tag};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub struct Header {
    pub id: String,
    kind: String,
    title: String,
    scope: String,
    status: String,
    #[serde(default)]
    related: Vec<String>,
    #[serde(default)]
    relations: BTreeMap<String, String>,
}

pub struct Note<'a> {
    pub header: Header,
    path: &'a str,
    text: String,
}

impl<'a> Note<'a> {
    pub fn parse(path: &'a str, text: String) -> Result<Self> {
        let mut events =
            Parser::new_ext(&text, Options::ENABLE_YAML_STYLE_METADATA_BLOCKS).into_offset_iter();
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
        let header: Header = serde_saphyr::from_str(raw).map_err(|_| "invalid note YAML")?;
        if !is_id(&header.id)
            || header.kind.trim().is_empty()
            || header.title.trim().is_empty()
            || header.scope.trim().is_empty()
            || !matches!(
                header.status.as_str(),
                "current" | "proposed" | "historical" | "superseded"
            )
            || !header.related.iter().all(|id| is_id(id))
        {
            return Err("invalid note metadata".into());
        }
        for (target, label) in &header.relations {
            if !header.related.contains(target)
                || !matches!(
                    label.as_str(),
                    "supports" | "implements" | "checks" | "constrained-by" | "informed-by"
                )
            {
                return Err("invalid or undeclared relationship label".into());
            }
        }
        Ok(Self { header, path, text })
    }
}

pub fn lookup(
    notes: &BTreeMap<String, Note>,
    repo: &str,
    commit: &str,
    id: &str,
    statuses: &[&str],
) -> Value {
    let eligible = |id: &str| {
        notes.get(id).filter(|n| {
            n.header.scope == repo
                && (n.header.status == "current" || statuses.contains(&n.header.status.as_str()))
        })
    };
    let mut hits = Vec::new();
    let mut seen = BTreeSet::new();
    let mut bytes = 0;
    let mut incomplete = false;
    let root = eligible(id);
    let links = root
        .into_iter()
        .flat_map(|n| n.header.related.iter().map(String::as_str));
    for target in std::iter::once(id).chain(links) {
        if !seen.insert(target) {
            continue;
        }
        if hits.len() == crate::MAX_HITS {
            incomplete = true;
            break;
        }
        // Whole headers are visible. Never print a note naming an unavailable target.
        let Some(note) =
            eligible(target).filter(|n| n.header.related.iter().all(|r| eligible(r).is_some()))
        else {
            incomplete = true;
            if target == id {
                break;
            }
            continue;
        };
        let size = note.text.lines().map(str::len).sum::<usize>();
        if bytes + size > BUDGET {
            incomplete = true;
            if target == id {
                break;
            }
            continue;
        }
        bytes += size;
        let h = &note.header;
        let mut hit = json!({"id":h.id,"kind":h.kind,"title":h.title,"scope":h.scope,"status":h.status,
            "path":note.path,"start":1,"end":note.text.lines().count(),"text":note.text});
        if target != id {
            hit["relation"] = json!(root.and_then(|r| r.header.relations.get(target)));
        }
        hits.push(hit);
    }
    json!({"repository":repo,"commit":commit,"question":id,"source_bytes":bytes,"hits":hits,"incomplete":incomplete})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: &str, extra: &str) -> String {
        format!(
            "---\nid: {id}\nkind: specification\ntitle: Test\nscope: org/repo\nstatus: current\n{extra}---\nBody"
        )
    }

    #[test]
    fn rejects_invalid_headers_and_labels() {
        for extra in [
            "id: SPEC-002\n",
            "related: [\n",
            "relations: {SPEC-002: supports}\n",
            "related: [SPEC-002]\nrelations: {SPEC-002: invented}\n",
        ] {
            assert!(Note::parse("a.md", note("SPEC-001", extra)).is_err());
        }
        assert!(Note::parse("a.md", note("SPEC-001", "").replace("---\nBody", "")).is_err());
    }

    #[test]
    fn enforces_hit_and_utf8_limits_without_splitting_notes() {
        let mut records = BTreeMap::new();
        for id in ["SPEC-001", "SPEC-002", "SPEC-003", "SPEC-004"] {
            let links = if id == "SPEC-001" {
                "related: [SPEC-002, SPEC-003, SPEC-004]\n"
            } else {
                ""
            };
            records.insert(
                id.to_owned(),
                Note::parse("note.md", note(id, links)).unwrap(),
            );
        }
        let run =
            |records: &BTreeMap<String, Note>| lookup(records, "org/repo", "sha", "SPEC-001", &[]);
        let hidden = lookup(&records, "other/repo", "sha", "SPEC-001", &[]);
        assert_eq!(hidden["hits"], json!([]));
        assert_eq!(hidden["incomplete"], true);
        let row = run(&records);
        assert_eq!(row["hits"].as_array().unwrap().len(), 3);
        assert_eq!(row["incomplete"], true);
        let root = &mut records.get_mut("SPEC-001").unwrap().text;
        let size = root.lines().map(str::len).sum::<usize>();
        root.push_str(&"a".repeat(4096 - size - 2));
        root.push('é');
        let row = run(&records);
        assert_eq!(row["source_bytes"], 4096);
        assert_eq!(row["hits"].as_array().unwrap().len(), 1);
        assert_eq!(row["incomplete"], true);
        records.get_mut("SPEC-001").unwrap().text.push('x');
        assert_eq!(run(&records)["hits"], json!([]));
    }
}
