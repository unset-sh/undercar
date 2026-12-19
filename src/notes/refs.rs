use super::{Evidence, Note, visible};
use crate::{Result, is_id, read_blob, valid_commit};
use clap::ArgMatches;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct References {
    #[serde(default)]
    code_refs: Vec<Reference>,
}

#[derive(Deserialize)]
struct Reference {
    repository: String,
    revision: String,
    path: String,
    lines: [usize; 2],
}

fn bounds([start, end]: [usize; 2], count: usize) -> Result<[usize; 2]> {
    if start == 0 || start > end || end > count {
        return Err("invalid line range".into());
    }
    Ok([start, end])
}

pub fn lookup(args: &ArgMatches) -> Result<Value> {
    let repo = args.get_one::<String>("repo").unwrap();
    let commit = args.get_one::<String>("commit").unwrap();
    let pin = args.get_one::<String>("code-commit").unwrap();
    let mut paths = args.get_many::<String>("code").unwrap();
    let path = paths.next().unwrap();
    let from = args.get_one::<String>("refs-from");
    if paths.next().is_some() || !valid_commit(pin) || from.is_some_and(|id| !is_id(id)) {
        return Err("invalid code scope".into());
    }

    // Only the caller selects Git inputs. Headers can narrow this scope, never extend it.
    let code = read_blob(pin, path, true)?;
    let lines: Vec<_> = code.split_inclusive('\n').collect();
    let at = if let Some(raw) = args.get_one::<String>("refs-at") {
        let (a, b) = raw.split_once('-').ok_or("expected START-END")?;
        Some(bounds([a.parse()?, b.parse()?], lines.len())?)
    } else {
        None
    };
    let mut notes = BTreeMap::new();
    for file in args
        .get_many::<String>("path")
        .unwrap()
        .collect::<BTreeSet<_>>()
    {
        let note = Note::parse(file, read_blob(commit, file, false)?)?;
        if notes.insert(note.header.id.clone(), note).is_some() {
            return Err("duplicate note ID".into());
        }
    }

    let mut out = Evidence::default();
    for (id, note) in &notes {
        if from.is_some_and(|wanted| wanted != id) || !visible(&notes, repo, id, &[]) {
            continue;
        }
        let yaml = &note.text[..note.yaml_len];
        let refs: References = serde_saphyr::from_str(yaml)?;
        let mut ranges = BTreeSet::new();
        for r in refs.code_refs {
            if r.repository != *repo || r.revision != *pin || r.path != *path {
                continue;
            }
            let [start, end] = bounds(r.lines, lines.len())?;
            if at.is_none_or(|[a, b]| start <= b && a <= end) {
                ranges.insert([start, end]);
            }
        }
        if ranges.is_empty() {
            continue;
        }

        // The YAML slice ends just before the closing delimiter. Skip its line.
        let body = note.text[note.yaml_len..]
            .split_once('\n')
            .map_or("", |(_, body)| body);
        if body.trim().is_empty() {
            return Err("missing note body".into());
        }
        let header_end = yaml.lines().count() + 1;
        if at.is_some() {
            let start = header_end + 1;
            let end = note.text.lines().count();
            if out.reserve_bytes(body.lines().map(str::len).sum()) {
                out.hits.push(
                    json!({"id":id,"note":{"path":note.path,"start":start,"end":end},
                    "code_ranges":ranges,"source_type":"note","text":body}),
                );
            }
        } else {
            for [start, end] in ranges {
                let text = lines[start - 1..end].concat();
                if out.reserve_bytes(text.lines().map(str::len).sum()) {
                    out.hits.push(
                        json!({"id":id,"note":{"path":note.path,"start":1,"end":header_end},
                        "code_ranges":[[start,end]],"source_type":"code","text":text}),
                    );
                }
            }
        }
    }
    Ok(
        json!({"repository":repo,"commit":commit,"code_commit":pin,"code_path":path,
        "hits":out.hits,"source_bytes":out.bytes,"incomplete":out.incomplete}),
    )
}
