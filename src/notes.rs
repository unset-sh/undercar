pub mod refs;
use crate::{Result, is_id, passages::BUDGET};
use pulldown_cmark::{Event, Options, Parser, Tag};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub struct Header {
    pub id: String,
    pub kind: String,
    title: String,
    scope: String,
    status: String,
    #[serde(default)]
    related: Vec<String>,
    #[serde(default)]
    relations: BTreeMap<String, String>,
}

// Keep authored categories aligned with docs/design.md. Local prefixes are allowed.
fn valid_kind(id: &str, kind: &str) -> bool {
    let Some((prefix, _)) = id.split_once('-') else {
        return false;
    };
    let expected = match prefix {
        "CON" => "concept",
        "RES" => "research",
        "SPEC" => "specification",
        "INV" => "invariant",
        "DSG" => "design",
        "TSK" => "task",
        "STD" => "standard",
        "CHK" => "checklist",
        "RUN" => "runbook",
        "ADR" => "architecture-decision",
        "DDR" => "design-decision",
        "REF" => "code-reference",
        "PAT" => "pattern",
        "TEST" => "test-scenario",
        "EVI" => "evidence",
        "EVAL" => "evaluation",
        "FND" => "finding",
        "HND" => "handoff",
        "GRAPH" => "concept-map",
        "STRUCT" => return false, // Derived graph, never an authored note.
        _ => return !kind.trim().is_empty(),
    };
    kind == expected
}

pub struct Note<'a> {
    pub header: Header,
    pub path: &'a str,
    pub text: String,
    yaml_len: usize,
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
            || !valid_kind(&header.id, &header.kind)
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
        Ok(Self {
            header,
            path,
            yaml_len: raw.len(),
            text,
        })
    }
}

pub fn visible(notes: &BTreeMap<String, Note>, repo: &str, id: &str, statuses: &[&str]) -> bool {
    // A raw header names its targets. Check visibility before emitting any text,
    // including cycles and references beyond the one-hop output boundary.
    let mut pending = vec![id];
    let mut checked = BTreeSet::new();
    while let Some(target) = pending.pop() {
        if !checked.insert(target) {
            continue;
        }
        let Some(note) = notes.get(target).filter(|n| {
            n.header.scope == repo
                && (n.header.status == "current" || statuses.contains(&n.header.status.as_str()))
        }) else {
            return false;
        };
        pending.extend(note.header.related.iter().map(String::as_str));
    }
    true
}

pub fn lookup(
    notes: &BTreeMap<String, Note>,
    repo: &str,
    commit: &str,
    id: &str,
    statuses: &[&str],
) -> Value {
    let mut evidence = Evidence::default();
    if visible(notes, repo, id, statuses) {
        evidence.expand(notes, id);
    } else {
        evidence.incomplete = true;
    }
    evidence.response(repo, commit, id)
}

#[derive(Default)]
pub struct Evidence {
    hits: Vec<Value>,
    bytes: usize,
    incomplete: bool,
}

impl Evidence {
    fn reserve(&mut self, size: usize) -> bool {
        if self.hits.len() == crate::MAX_HITS {
            self.incomplete = true;
            return false;
        }
        self.reserve_bytes(size)
    }

    fn reserve_bytes(&mut self, size: usize) -> bool {
        if self.bytes + size > BUDGET {
            self.incomplete = true;
            return false;
        }
        self.bytes += size;
        true
    }

    pub fn document(&mut self, p: &crate::passages::Passage) {
        if self.reserve(p.bytes) {
            self.hits
                .push(json!({"path": p.path, "start": p.start, "end": p.end, "text": p.text}));
        }
    }

    pub fn add_code(&mut self, ranges: Vec<&crate::passages::Passage>) {
        for p in ranges {
            if self.reserve(p.bytes) {
                self.hits.push(json!({"source_type":"code","path":p.path,"start":p.start,"end":p.end,"text":p.text}));
            }
        }
    }

    // Only call with a visible root. Never follow a target's own links.
    pub fn expand(&mut self, notes: &BTreeMap<String, Note>, id: &str) {
        let mut seen = BTreeSet::new();
        let root = &notes[id].header;
        let links = root.related.iter().map(String::as_str);
        for target in std::iter::once(id).chain(links) {
            if !seen.insert(target) {
                continue;
            }
            let note = &notes[target];
            let size = note.text.lines().map(str::len).sum::<usize>();
            if !self.reserve(size) {
                if target == id || self.hits.len() == crate::MAX_HITS {
                    break;
                }
                continue;
            }
            let h = &note.header;
            let mut hit = json!({"id":h.id,"kind":h.kind,"title":h.title,"scope":h.scope,"status":h.status,
            "path":note.path,"start":1,"end":note.text.lines().count(),"text":note.text});
            if target != id {
                hit["relation"] = json!(root.relations.get(target));
            }
            self.hits.push(hit);
        }
    }

    pub fn label_sources(&mut self) {
        for hit in &mut self.hits {
            if hit.get("source_type").is_some() {
                continue;
            }
            hit["source_type"] = json!(if hit.get("id").is_some() {
                "note"
            } else {
                "document"
            });
        }
    }

    pub fn response(self, repo: &str, commit: &str, question: &str) -> Value {
        json!({"repository":repo,"commit":commit,"question":question,"source_bytes":self.bytes,"hits":self.hits,"incomplete":self.incomplete})
    }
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
    fn known_prefix_requires_its_document_kind() {
        let spec = note("SPEC-004", "");
        let map = spec.replace("specification", "concept-map");
        assert!(Note::parse("a.md", map.clone()).is_err());
        assert!(Note::parse("a.md", spec.replace("SPEC-", "GRAPH-")).is_err());
        assert!(Note::parse("a.md", map.replace("SPEC-", "GRAPH-")).is_ok());
        assert!(Note::parse("a.md", spec.replace("SPEC-", "LOCAL-")).is_ok());
        assert!(Note::parse("a.md", spec.replace("SPEC-", "STRUCT-")).is_err());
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
        root.push_str(&"a".repeat(8192 - size - 2));
        root.push('é');
        let row = run(&records);
        assert_eq!(row["source_bytes"], 8192);
        assert_eq!(row["hits"].as_array().unwrap().len(), 1);
        assert_eq!(row["incomplete"], true);
        records.get_mut("SPEC-001").unwrap().text.push('x');
        assert_eq!(run(&records)["hits"], json!([]));
    }
}
