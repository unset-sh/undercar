pub mod refs;
use crate::{Result, passages::BUDGET};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use undercar::header::Header;

pub struct Note<'a> {
    pub header: Header,
    pub path: &'a str,
    pub text: String,
    yaml_len: usize,
}

impl<'a> Note<'a> {
    pub fn parse(path: &'a str, text: String) -> Result<Self> {
        let (header, yaml_len) = Header::parse(&text)?;
        Ok(Self {
            header,
            path,
            yaml_len,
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
            let mut hit = json!({"id":h.ata,"uuid":h.id.to_string(),"kind":h.kind(),"title":h.title,"scope":h.scope,"status":h.status,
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
            "---\nid: 01a28b06-1b78-7707-8f3c-74f5967f2faa\nata: {id}\ntitle: Test\nscope: org/repo\nstatus: current\n{extra}---\nBody"
        )
    }

    #[test]
    fn a_note_needs_both_names_and_no_kind() {
        let good = note("UN-01-02-03-210-004", "");
        assert_eq!(
            Note::parse("a.md", good.clone()).unwrap().header.kind(),
            "specification"
        );
        for (from, to) in [
            ("ata: UN-01-02-03-210-004\n", ""),
            ("UN-01-02-03-210-004", "SPEC-004"),
            ("UN-01-02-03-210-004", "UN-01-02-03-211-004"),
            ("1b78-7707", "1b78-4707"),
            ("status:", "kind: specification\nstatus:"),
            ("status:", "also: [1-2-3]\nstatus:"),
        ] {
            assert!(Note::parse("a.md", good.replace(from, to)).is_err(), "{to}");
        }
    }

    #[test]
    fn rejects_invalid_headers_and_labels() {
        for extra in [
            "ata: UN-01-02-03-210-002\n",
            "related: [\n",
            "relations: {UN-01-02-03-210-002: supports}\n",
            "related: [UN-01-02-03-210-002]\nrelations: {UN-01-02-03-210-002: invented}\n",
        ] {
            assert!(Note::parse("a.md", note("UN-01-02-03-210-001", extra)).is_err());
        }
        assert!(
            Note::parse(
                "a.md",
                note("UN-01-02-03-210-001", "").replace("---\nBody", "")
            )
            .is_err()
        );
    }

    #[test]
    fn enforces_hit_and_utf8_limits_without_splitting_notes() {
        let mut records = BTreeMap::new();
        for id in [
            "UN-01-02-03-210-001",
            "UN-01-02-03-210-002",
            "UN-01-02-03-210-003",
            "UN-01-02-03-210-004",
        ] {
            let links = if id == "UN-01-02-03-210-001" {
                "related: [UN-01-02-03-210-002, UN-01-02-03-210-003, UN-01-02-03-210-004]\n"
            } else {
                ""
            };
            records.insert(
                id.to_owned(),
                Note::parse("note.md", note(id, links)).unwrap(),
            );
        }
        let run = |records: &BTreeMap<String, Note>| {
            lookup(records, "org/repo", "sha", "UN-01-02-03-210-001", &[])
        };
        let hidden = lookup(&records, "other/repo", "sha", "UN-01-02-03-210-001", &[]);
        assert_eq!(hidden["hits"], json!([]));
        assert_eq!(hidden["incomplete"], true);
        let row = run(&records);
        assert_eq!(row["hits"].as_array().unwrap().len(), 3);
        assert_eq!(row["incomplete"], true);
        let root = &mut records.get_mut("UN-01-02-03-210-001").unwrap().text;
        let size = root.lines().map(str::len).sum::<usize>();
        root.push_str(&"a".repeat(8192 - size - 2));
        root.push('é');
        let row = run(&records);
        assert_eq!(row["source_bytes"], 8192);
        assert_eq!(row["hits"].as_array().unwrap().len(), 1);
        assert_eq!(row["incomplete"], true);
        records
            .get_mut("UN-01-02-03-210-001")
            .unwrap()
            .text
            .push('x');
        assert_eq!(run(&records)["hits"], json!([]));
    }
}
