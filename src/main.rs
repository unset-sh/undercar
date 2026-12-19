mod passages;

use clap::{ArgAction, Command, arg};
use passages::{BUDGET, Passage};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    process::Command as Git,
};
use tantivy::{
    Index, TantivyDocument, Term,
    collector::TopDocs,
    doc,
    query::{BooleanQuery, Query, TermQuery},
    schema::{IndexRecordOption, STORED, Schema, TEXT, Value},
    tokenizer::TokenStream,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn git(args: &[&str]) -> Result<String> {
    let output = Git::new("git")
        .args([
            "--no-lazy-fetch",
            "--no-replace-objects",
            "--literal-pathspecs",
        ])
        .args(args)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn read_blob(commit: &str, path: &str) -> Result<String> {
    if !path.ends_with(".md")
        || path.chars().any(char::is_control)
        || path.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return Err(format!("expected a repository-relative Markdown file: {path:?}").into());
    }
    let entry = git(&["ls-tree", "--full-tree", "-z", commit, "--", path])?;
    let (meta, name) = entry
        .split_once('\t')
        .ok_or_else(|| format!("missing path: {path}"))?;
    let oid = meta
        .strip_prefix("100644 blob ")
        .or_else(|| meta.strip_prefix("100755 blob "))
        .ok_or_else(|| format!("expected a regular file: {path}"))?;
    if name.strip_suffix('\0') != Some(path) {
        return Err(format!("expected a regular file: {path}").into());
    }
    git(&["cat-file", "blob", oid])
}

// The pinned notes use simple scalar front matter. Unknown metadata stays unknown.
fn header<'a>(source: &'a str, key: &str) -> Option<&'a str> {
    let mut lines = source.lines();
    if lines.next()? != "---" {
        return None;
    }
    lines
        .take_while(|line| *line != "---")
        .find_map(|line| line.strip_prefix(key).map(str::trim))
}

fn main() -> Result<()> {
    let args = Command::new("undercar")
        .about("Search explicitly selected Markdown at a local Git commit")
        .arg(arg!(--repo <NAME> "Repository label for citations").required(true))
        .arg(arg!(--commit <SHA> "Full local Git commit").required(true))
        .arg(
            arg!(--path <FILE> "Approved Markdown path, repeat per file")
                .required(true)
                .action(ArgAction::Append),
        )
        .arg(arg!(<QUESTION> ... "One or more quoted questions"))
        .get_matches();
    let repo = args.get_one::<String>("repo").unwrap();
    let commit = args.get_one::<String>("commit").unwrap();
    if commit.len() != 40
        || !commit.bytes().all(|c| c.is_ascii_hexdigit())
        || git(&["cat-file", "-t", commit])?.trim() != "commit"
    {
        return Err("expected a full 40-digit commit ID".into());
    }

    let mut notes = BTreeMap::new();
    let mut passages = Vec::new();
    for path in args
        .get_many::<String>("path")
        .unwrap()
        .collect::<BTreeSet<_>>()
    {
        let source = read_blob(commit, path)?;
        passages.extend(passages::split(path, &source));
        notes.insert(path.as_str(), source);
    }
    let mut schema = Schema::builder();
    let body = schema.add_text_field("body", TEXT);
    let ordinal = schema.add_u64_field("ordinal", STORED);
    let index = Index::create_in_ram(schema.build());
    let mut writer = index.writer_with_num_threads(1, 20_000_000)?;
    for (i, p) in passages.iter().enumerate() {
        writer.add_document(
            doc!(ordinal => i as u64, body => format!("{}\n{}", p.heading, p.text)),
        )?;
    }
    writer.commit()?;
    let searcher = index.reader()?.searcher();
    let mut analyzer = index.tokenizer_for_field(body)?;

    for question in args.get_many::<String>("QUESTION").unwrap() {
        let question = question.trim();
        if question.is_empty() {
            return Err("empty question".into());
        }
        let mut terms = BTreeSet::new();
        analyzer.token_stream(question).process(&mut |t| {
            terms.insert(t.text.clone());
        });
        let query = BooleanQuery::union(
            terms
                .iter()
                .map(|s| {
                    Box::new(TermQuery::new(
                        Term::from_field_text(body, s),
                        IndexRecordOption::WithFreqs,
                    )) as Box<dyn Query>
                })
                .collect(),
        );
        let mut ranked: Vec<(f32, &Passage)> = Vec::new();
        // A literal path or record identifier selects that note in source order.
        let exact = question.ends_with(".md")
            || question.split_once('-').is_some_and(|(kind, number)| {
                !kind.is_empty()
                    && kind.bytes().all(|c| c.is_ascii_uppercase())
                    && !number.is_empty()
                    && number.bytes().all(|c| c.is_ascii_digit())
            });
        for p in &passages {
            let id = header(&notes[p.path.as_str()], "id: ");
            if p.path == question
                || id == Some(question)
                || id.is_some_and(|id| {
                    question
                        .split_whitespace()
                        .any(|w| w.trim_matches(|c: char| !c.is_alphanumeric()) == id)
                })
            {
                ranked.push((1.0, p));
            }
        }
        if !exact && ranked.is_empty() && !terms.is_empty() && !passages.is_empty() {
            // Keep all matches in this small snapshot so ties at the cutoff use source order.
            for (score, addr) in searcher.search(
                &query,
                &TopDocs::with_limit(passages.len()).order_by_score(),
            )? {
                let doc: TantivyDocument = searcher.doc(addr)?;
                let i = doc
                    .get_first(ordinal)
                    .and_then(|v| v.as_u64())
                    .ok_or("missing ordinal")?;
                ranked.push((score, &passages[i as usize]));
            }
            ranked.sort_by(|(a, x), (b, y)| {
                b.total_cmp(a)
                    .then_with(|| (&x.path, x.start).cmp(&(&y.path, y.start)))
            });
        }
        let mut remaining = BUDGET;
        let mut hits = Vec::new();
        for (_, p) in ranked {
            if p.bytes > remaining {
                continue;
            }
            let note = &notes[p.path.as_str()];
            hits.push(
                json!({"path":p.path, "start":p.start, "end":p.end, "text":p.text,
                "id":header(note,"id: "), "status":header(note,"status: ")}),
            );
            remaining -= p.bytes;
            if hits.len() == 3 {
                break;
            }
        }
        println!(
            "{}",
            json!({"repository":repo, "commit":commit, "question":question,
            "source_bytes":BUDGET-remaining,"hits":hits})
        );
    }
    Ok(())
}
