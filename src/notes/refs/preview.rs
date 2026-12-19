use super::{References, bounds, parse_range, split_note};
use crate::{
    Result, git,
    notes::{Note, visible},
    read_blob, valid_commit,
};
use clap::ArgMatches;
use std::{collections::BTreeMap, fs, process::Command};

pub fn diff(args: &ArgMatches, target: &str, input: &str) -> Result<String> {
    let repo = args.get_one::<String>("repo").unwrap();
    let commit = args.get_one::<String>("commit").unwrap();
    let pin = args.get_one::<String>("code-commit").unwrap();
    let dir = args.get_one::<String>("notes-dir").unwrap();
    let mut paths = args.get_many::<String>("code").unwrap();
    let code = paths.next().unwrap();
    let lines = args.get_one::<String>("lines");
    let tag = args.get_one::<String>("tag");
    let related = args.get_one::<String>("related");
    if target != "new" && (tag.is_some() || related.is_some()) {
        return Err("--tag and --related are only available for new REFs".into());
    }
    if paths.next().is_some()
        || !valid_commit(pin)
        || input.trim().is_empty()
        || input.contains('\0')
    {
        return Err("expected one pinned code file and nonempty Markdown".into());
    }
    if dir
        .split('/')
        .any(|s| matches!(s, "" | "." | ".." | ".git"))
        || dir.chars().any(char::is_control)
    {
        return Err("expected a repository-relative notes directory".into());
    }
    let count = read_blob(pin, code, true)?.lines().count();
    let tree = git(&[
        "ls-tree",
        "--full-tree",
        "--name-only",
        "-z",
        commit,
        "--",
        &format!("{dir}/"),
    ])?;
    if tree.is_empty() {
        return Err("missing notes directory".into());
    }
    let mut notes = BTreeMap::new();
    for path in tree.split_terminator('\0').filter(|p| p.ends_with(".md")) {
        let note = Note::parse(path, read_blob(commit, path, false)?)?;
        if notes.insert(note.header.id.clone(), note).is_some() {
            return Err("duplicate note ID".into());
        }
    }

    if target == "new" {
        let raw = lines.ok_or("new REF requires --lines START-END")?;
        let range = bounds(parse_range(raw)?, count)?;
        let (heading, body) = input
            .split_once('\n')
            .ok_or("expected a heading and body")?;
        let title = heading.strip_prefix("# ").ok_or("expected # Title")?.trim();
        if title.is_empty() || body.trim().is_empty() {
            return Err("expected a heading and body".into());
        }
        let next = notes
            .keys()
            .filter_map(|id| id.strip_prefix("REF-"))
            .map(str::parse::<u64>)
            .try_fold(0, |n, v| v.map(|v| n.max(v)))?
            .checked_add(1)
            .ok_or("REF IDs exhausted")?;
        let id = format!("REF-{next:03}");
        let slug = title
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-")
            .to_lowercase();
        let path = format!("{dir}/{id}-{slug}.md");
        if slug.is_empty() || tree.split_terminator('\0').any(|p| p == path) {
            return Err("invalid or occupied REF destination".into());
        }
        // JSON strings are quoted YAML scalars, including titles with punctuation.
        let title = serde_json::to_string(title)?;
        let scope = serde_json::to_string(repo)?;
        let source = serde_json::to_string(code)?;
        let mut extra = String::new();
        if let Some(tag) = tag {
            if tag.trim().is_empty() || tag.chars().any(char::is_control) {
                return Err("expected one nonblank, single-line tag".into());
            }
            extra.push_str(&format!("tags: {}\n", serde_json::to_string(&[tag])?));
        }
        if let Some(other) = related {
            if !visible(&notes, repo, other, &[]) {
                return Err("expected a visible current note in the approved directory".into());
            }
            extra.push_str(&format!("related: {}\n", serde_json::to_string(&[other])?));
        }
        let text = format!(
            r#"---
id: {id}
kind: code-reference
title: {title}
status: proposed
scope: {scope}
{extra}code_refs:
  - id: S1
    repository: {scope}
    revision: "{pin}"
    path: {source}
    lines: {range:?}
---

{input}"#
        );
        let draft = Note::parse(&path, text)?;
        patch(&path, None, &draft.text)
    } else {
        if lines.is_some()
            || !target.starts_with("REF-")
            || !visible(&notes, repo, target, &["proposed"])
        {
            return Err(
                "expected an approved current or proposed REF with unchanged citations".into(),
            );
        }
        let note = &notes[target];
        let refs: References = serde_saphyr::from_str(&note.text[..note.yaml_len])?;
        if refs.code_refs.is_empty() {
            return Err("missing code citation".into());
        }
        for r in refs.code_refs {
            if r.repository != *repo || r.revision != *pin || r.path != *code {
                return Err("citation outside approved code scope".into());
            }
            bounds(r.lines, count)?;
        }
        let (header, _) = split_note(note)?;
        let text = format!("{header}{input}");
        patch(note.path, Some(&note.text), &text)
    }
}

// Let Git handle quoting, context lines and missing final newlines outside the checkout.
fn patch(path: &str, before: Option<&str>, after: &str) -> Result<String> {
    let tmp = tempfile::tempdir()?;
    let write = |side: &str, text: &str| -> Result<String> {
        let name = format!("{side}/{path}");
        let file = tmp.path().join(&name);
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(file, text)?;
        Ok(name)
    };
    let old = match before {
        Some(text) => write("a", text)?,
        None => "/dev/null".to_owned(),
    };
    let new = write("b", after)?;
    let out = Command::new("git")
        .current_dir(tmp.path())
        .args([
            "-c",
            "core.autocrlf=false",
            "diff",
            "--no-index",
            "--unified=3",
            "--no-prefix",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--",
            &old,
            &new,
        ])
        .output()?;
    if !matches!(out.status.code(), Some(0 | 1)) {
        return Err("could not produce REF preview".into());
    }
    Ok(String::from_utf8(out.stdout)?)
}
