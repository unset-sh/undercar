//! `undercar list`: the records of this repository at a glance, or those that some words name.
use crate::{
    Result,
    codes::{Code, type_name},
    header::Header,
    links::{Index, Source, Trust},
    report::{Role, count, omission, role, stale},
    snapshot::Snapshot,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

struct Record<'a> {
    code: Code,
    header: Header,
    path: &'a str,
}

impl Record<'_> {
    fn is_old(&self) -> bool {
        matches!(self.header.status.as_str(), "historical" | "superseded")
    }

    /// A rule or a decision that no person has accepted yet.
    fn waits(&self) -> bool {
        self.header.status == "proposed" && self.code.kind.starts_with(['2', '5'])
    }

    fn is_open_work(&self) -> bool {
        !self.is_old() && matches!(self.code.kind, "120" | "130" | "140")
    }

    /// Whether a word is in its title, starts its code or component, or is its type or status.
    fn fits(&self, word: &str, component: &str) -> bool {
        let word = word.to_lowercase();
        let has = |text: &str| text.to_lowercase().contains(&word);
        let starts = |text: &str| text.to_lowercase().starts_with(&word);
        has(&self.header.title)
            || has(component)
            || starts(&self.header.ata)
            || (word.contains('-') && starts(&self.code.component))
            || word == self.code.kind
            || type_name(self.code.kind).is_some_and(has)
            || word == self.header.status
            || (word == "archived" && self.is_old())
    }
}

fn all(files: &Snapshot) -> Vec<Record<'_>> {
    let texts = files.texts().filter(|(p, _)| p.ends_with(".md"));
    let mut all: Vec<_> = texts
        .filter_map(|(path, text)| {
            let (header, _) = Header::parse(text).ok()?;
            let code = Code::parse(&header.ata)?;
            Some(Record { code, header, path })
        })
        .collect();
    all.sort_by(|a, b| a.code.cmp(&b.code));
    all
}

/// Without words, what waits for somebody and how many records each topic has. With words, the
/// records that fit all of them.
pub fn list(files: &Snapshot, words: &[String]) -> Result<String> {
    let config = files.config.as_ref();
    let config = config.ok_or("Undercar is not set up here. Run undercar init")?;
    let all = all(files);
    if all.is_empty() {
        return Ok("There are no records yet. undercar new makes one\n".into());
    }
    let topic = |r: &Record| {
        let topic = config.components.get(&r.code.component);
        topic.map(|c| c.name.clone()).unwrap_or_default()
    };
    let mut out = String::new();
    if !words.is_empty() {
        let fits = |r: &&Record| words.iter().all(|w| r.fits(w, &topic(r)));
        let found: Vec<_> = all.iter().filter(fits).collect();
        let asked = |w: &String| matches!(w.as_str(), "archived" | "historical" | "superseded");
        let old = words.iter().any(asked);
        for r in found.iter().filter(|r| old || !r.is_old()) {
            let h = &r.header;
            let _ = writeln!(out, "{} [{}] {}", h.ata, h.status, h.title);
        }
        if found.is_empty() {
            out += "No record fits. A word can be in the title, or be a topic, type, status or the start of a code\n";
        }
        let hidden = found.iter().filter(|r| !old && r.is_old()).count();
        let hidden = (hidden > 0).then(|| count(hidden, "archived record"));
        let _ = writeln!(out, "{}", omission(&Vec::from_iter(hidden)));
        return Ok(out);
    }

    let mut part = |title: &str, good: &dyn Fn(&Record) -> bool| {
        let found: Vec<_> = all.iter().filter(|r| good(r)).collect();
        if !found.is_empty() {
            let _ = writeln!(out, "{title} ({})", found.len());
            for r in found {
                let _ = writeln!(out, "  {} {}", r.header.ata, r.header.title);
            }
            out += "\n";
        }
    };
    part("OPEN WORK", &|r| r.is_open_work());
    part(
        "WAITS FOR A PERSON, who can run undercar approve CODE",
        &|r| r.waits(),
    );
    let mut topics: BTreeMap<&str, usize> = BTreeMap::new();
    for r in all.iter().filter(|r| !r.is_old()) {
        *topics.entry(&r.code.component).or_default() += 1;
    }
    let old = all.iter().filter(|r| r.is_old()).count();
    let _ = writeln!(
        out,
        "ALL RECORDS ({}), in {}/",
        all.len() - old,
        config.notes
    );
    for (component, n) in topics {
        let name = config.components.get(component);
        let name = name.map_or("not in .undercar.toml", |c| &c.name);
        let _ = writeln!(out, "  {component} {name}: {n}");
    }
    let index = Index::build(files);
    let own: BTreeSet<_> = all.iter().map(|r| r.path).collect();
    let changed = stale(&index).filter(|(l, _)| l.trust != Trust::Moved);
    let changed = changed.map(|(l, _)| l.from.as_str());
    let changed = changed.filter(|p| own.contains(p) && role(files, p) == Role::Note);
    let changed: BTreeSet<_> = changed.collect();
    if !changed.is_empty() {
        let _ = writeln!(
            out,
            "\n{} code that has changed since. undercar check names it",
            match changed.len() {
                1 => "1 record cites".to_owned(),
                n => format!("{n} records cite"),
            }
        );
    }
    let old = (old > 0).then(|| count(old, "archived record") + ", see undercar list archived");
    let _ = writeln!(out, "\n{}", omission(&Vec::from_iter(old)));
    Ok(out)
}
