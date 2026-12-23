//! ast-grep rules that name the note they enforce. ast-grep finds where code breaks a rule and
//! shows its message, and the code of the note in it leads to the reason.
use crate::{
    codes::Code,
    header::Header,
    links::{Source, Target, extract},
    snapshot::Snapshot,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Settings {
    #[serde(rename = "ruleDirs", default)]
    folders: Vec<String>,
}

#[derive(Deserialize)]
struct Rule {
    id: String,
    #[serde(default)]
    message: String,
    severity: Option<String>,
}

/// Whether ast-grep reads this file as rules.
pub(crate) fn is_rule(files: &Snapshot, path: &str) -> bool {
    let yaml = path.ends_with(".yml") || path.ends_with(".yaml");
    let mut above = path.rsplit_once('/').map(|(folder, _)| folder);
    while let (true, Some(folder)) = (yaml, above) {
        above = match folder.rsplit_once('/') {
            Some((up, _)) => Some(up),
            None => (!folder.is_empty()).then_some(""),
        };
        let root = above.unwrap_or_default();
        let settings = match root {
            "" => files.text("sgconfig.yml"),
            root => files.text(&format!("{root}/sgconfig.yml")),
        };
        let settings = settings.and_then(|t| serde_saphyr::from_str::<Settings>(t).ok());
        let Some(settings) = settings else { continue };
        let rest = path[root.len()..].trim_start_matches('/');
        return settings.folders.iter().any(|folder| {
            let folder = folder.trim_start_matches("./").trim_end_matches('/');
            folder == "."
                || rest
                    .strip_prefix(folder)
                    .is_some_and(|r| r.starts_with('/'))
        });
    }
    false
}

/// One line for each rule in a file. `None` if ast-grep does not read rules from it.
pub fn describe(files: &Snapshot, path: &str) -> Option<String> {
    if !is_rule(files, path) {
        return None;
    }
    let all: Vec<Rule> = serde_saphyr::from_multiple(files.text(path)?).ok()?;
    let all = all.iter().map(|r| {
        let severity = r.severity.as_deref().unwrap_or("hint");
        let message = r.message.lines().next().unwrap_or_default();
        let line = format!("ast-grep rule {} [{severity}] {message}", r.id);
        line.trim_end().to_owned()
    });
    let all: Vec<_> = all.collect();
    (!all.is_empty()).then(|| all.join("\n  "))
}

/// Rules that name a note which does not exist or no longer holds.
pub fn problems(files: &Snapshot) -> Vec<String> {
    let Some(config) = &files.config else {
        return Vec::new();
    };
    let rules: Vec<_> = files.texts().filter(|(p, _)| is_rule(files, p)).collect();
    if rules.is_empty() {
        return Vec::new();
    }
    let mut notes = BTreeMap::new();
    for (path, text) in files.texts().filter(|(p, _)| p.ends_with(".md")) {
        if let Ok((h, _)) = Header::parse(text) {
            for code in h.was.into_iter().chain([h.ata]) {
                notes.insert(code, (path, h.status.clone()));
            }
        }
    }
    let mut out = BTreeSet::new();
    for (path, text) in rules {
        for reference in extract(path, text).0 {
            let Target::Note(code) = reference.target else {
                continue;
            };
            // Other codes belong to connected repositories.
            if Code::parse(&code).is_none_or(|c| c.product != config.product) {
                continue;
            }
            match notes.get(&code) {
                None => {
                    out.insert(format!("{path}: a rule names {code}, which no note has"));
                }
                Some((note, status)) if matches!(&status[..], "historical" | "superseded") => {
                    out.insert(format!(
                        "{path}: a rule enforces {code}, which is {status}. Change the rule, or remove it ({note})"
                    ));
                }
                Some(_) => {}
            }
        }
    }
    out.into_iter().collect()
}
