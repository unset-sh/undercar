#[cfg(feature = "mcp")]
mod mcp;
mod notes;
mod passages;
mod task;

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

const MAX_HITS: usize = 3;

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

fn read_blob(commit: &str, path: &str, code: bool) -> Result<String> {
    let allowed = if code {
        matches!(path.rsplit_once('.'), Some((_, "rs" | "py" | "ts")))
    } else {
        path.ends_with(".md")
    };
    if !allowed
        || path.chars().any(char::is_control)
        || path.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return Err(format!("expected an approved repository-relative file: {path:?}").into());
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

// Only the simple scalar fields used by the pinned notes are supported.
fn header<'a>(front_matter: &'a str, key: &str) -> Option<&'a str> {
    let mut fields = front_matter
        .lines()
        .filter_map(|line| line.strip_prefix(key).map(str::trim));
    let value = fields.next()?;
    (!value.is_empty() && fields.next().is_none()).then_some(value)
}

fn is_id(id: &str) -> bool {
    id.split_once('-').is_some_and(|(kind, number)| {
        !kind.is_empty()
            && kind.bytes().all(|c| c.is_ascii_uppercase())
            && !number.is_empty()
            && number.bytes().all(|c| c.is_ascii_digit())
    })
}

fn valid_commit(commit: &str) -> bool {
    commit.len() == 40
        && commit.bytes().all(|c| c.is_ascii_hexdigit())
        && git(&["cat-file", "-t", commit]).is_ok_and(|kind| kind.trim() == "commit")
}

fn main() -> Result<()> {
    let command = Command::new("undercar")
        .about("Search explicitly selected Markdown at a local Git commit")
        .arg(arg!(--repo <NAME> "Repository label for citations").required(true))
        .arg(arg!(--commit <SHA> "Full local Git commit").required(true))
        .arg(
            arg!(--path <FILE> "Approved Markdown path, repeat per file")
                .required_unless_present("preview-ref")
                .action(ArgAction::Append),
        )
        .arg(
            arg!(--note <ID> "Return one complete note and its direct links")
                .conflicts_with("QUESTION"),
        )
        .arg(
            arg!(--"include-status" <STATUS> "Also admit this note status")
                .requires("note-mode")
                .action(ArgAction::Append)
                .value_parser(["proposed", "historical", "superseded"]),
        )
        .arg(
            arg!(--"preview-ref" <TARGET> "Preview new or edit REF-ID from stdin")
                .groups(["code-mode", "ref-input"])
                .requires_all(["notes-dir", "code", "code-commit"])
                .conflicts_with_all(["path", "QUESTION", "note-mode", "include-status"]),
        )
        .arg(
            arg!(--"notes-dir" <DIR> "Approved flat collection of structured notes")
                .requires("preview-ref"),
        )
        .arg(
            arg!(--lines <RANGE> "Inclusive START-END citation for a new REF")
                .requires("preview-ref"),
        )
        .arg(arg!(--tag <TAG> "One approved tag for a new REF").requires("preview-ref"))
        .arg(arg!(--related <ID> "One visible current note for a new REF").requires("preview-ref"))
        .arg(arg!(--structured "Rank eligible notes and return the best note and its direct links"))
        .arg(arg!(--unified "Rank headerless Markdown and eligible structured notes together"))
        .arg(arg!(--task "Prefer complementary development evidence").group("code-mode"))
        .arg(
            arg!(--"refs-from" <ID> "Read code spans cited by one note")
                .groups(["code-mode", "ref-input"]),
        )
        .arg(
            arg!(--"refs-at" <RANGE> "Find notes overlapping START-END")
                .groups(["code-mode", "ref-input"]),
        )
        .arg(
            arg!(--"code-commit" <SHA> "Full local commit for code references")
                .requires("ref-input"),
        )
        .group(
            clap::ArgGroup::new("refs")
                .args(["refs-from", "refs-at"])
                .requires_all(["code", "code-commit"])
                .conflicts_with_all(["QUESTION", "note-mode", "include-status"]),
        )
        .arg(
            arg!(--code <FILE> "Approved code path (repeatable for task search)")
                .requires("code-mode")
                .conflicts_with_all(["unified", "structured", "note"])
                .action(ArgAction::Append),
        )
        .group(clap::ArgGroup::new("note-mode").args(["note", "structured", "unified", "task"]))
        .arg(
            arg!([QUESTION] ... "One or more quoted questions").required_unless_present_any([
                "note",
                "refs",
                "preview-ref",
            ]),
        );
    #[cfg(feature = "mcp")]
    let command = command
        .arg(
            arg!(--mcp "Serve read-only task search and note lookup on stdio")
                .group("code-mode")
                .conflicts_with_all(["QUESTION", "note-mode", "include-status"]),
        )
        .arg(
            arg!(--"refs-code" <FILE> "Approve one file for MCP references only")
                .group("ref-input")
                .requires_all(["mcp", "code-commit"]),
        )
        .mut_arg("QUESTION", |q| q.required_unless_present("mcp"));
    let args = command.get_matches();
    let commit = args.get_one::<String>("commit").unwrap();
    if !valid_commit(commit) {
        return Err("expected a full 40-digit commit ID".into());
    }

    #[cfg(feature = "mcp")]
    if args.get_flag("mcp") {
        return mcp::serve(args);
    }

    if let Some(target) = args.get_one::<String>("preview-ref") {
        let input = std::io::read_to_string(std::io::stdin())?;
        print!("{}", notes::refs::preview::diff(&args, target, &input)?);
        return Ok(());
    }

    if args.contains_id("refs") {
        let row = notes::refs::cli(&args).map_err(|_| "invalid code reference input")?;
        println!("{row}");
        return Ok(());
    }

    retrieve(
        &args,
        args.get_one::<String>("note").map(String::as_str),
        args.get_many::<String>("QUESTION")
            .into_iter()
            .flatten()
            .map(String::as_str),
        |row| println!("{row}"),
    )
}

// A CLI batch can reuse the index. Each MCP request asks for one result.
fn retrieve<'a>(
    args: &clap::ArgMatches,
    note_id: Option<&str>,
    questions: impl Iterator<Item = &'a str>,
    mut emit: impl FnMut(serde_json::Value),
) -> Result<()> {
    let repo = args.get_one::<String>("repo").unwrap();
    let commit = args.get_one::<String>("commit").unwrap();
    let paths = args
        .get_many::<String>("path")
        .unwrap()
        .collect::<BTreeSet<_>>();
    let task_mode = args.contains_id("code-mode");
    let unified = args.get_flag("unified") || task_mode;
    let structured = args.get_flag("structured");
    let ordinary = !structured && !unified;
    let statuses = args
        .get_many::<String>("include-status")
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let mut records = BTreeMap::new();
    let mut ids_by_path = BTreeMap::new();
    let mut notes = BTreeMap::new();
    let mut passages = Vec::new();
    for path in paths {
        let source = read_blob(commit, path, false)?;
        if unified
            && source
                .trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
                .lines()
                .next()
                .map(str::trim_end)
                != Some("---")
        {
            if note_id.is_none() {
                passages.extend(passages::for_ranking(path, &source));
            }
        } else if structured || unified || note_id.is_some() {
            let note = notes::Note::parse(path, source)?;
            if records.insert(note.header.id.clone(), note).is_some() {
                return Err("duplicate note ID".into());
            }
        } else {
            let (chunks, front_matter) = passages::split(path, &source);
            passages.extend(chunks);
            notes.insert(path.as_str(), front_matter.to_owned());
        }
    }
    if let Some(id) = note_id {
        emit(notes::lookup(&records, repo, commit, id, &statuses));
        return Ok(());
    }
    for (id, note) in &records {
        if notes::visible(&records, repo, id, &statuses) {
            ids_by_path.insert(note.path, id);
            passages.extend(passages::for_ranking(note.path, &note.text));
        }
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

    let code_paths = args
        .get_many::<String>("code")
        .into_iter()
        .flatten()
        .collect::<BTreeSet<_>>();
    let mut code = Vec::new();
    let mut loaded = false;
    for original in questions {
        let question = original.trim();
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
        let exact = ordinary
            && ((!question.contains(char::is_whitespace) && question.ends_with(".md"))
                || is_id(question));
        if ordinary {
            for p in &passages {
                let id = header(&notes[p.path.as_str()], "id: ");
                if p.path == question || id == Some(question) {
                    ranked.push((1.0, p));
                }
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
        if !ordinary {
            let mut evidence = notes::Evidence::default();
            if task_mode {
                let task = task::Task::new(question);
                task.complement(&mut ranked, |path| {
                    ids_by_path.get(path).is_some_and(|id| {
                        matches!(
                            records[*id].header.kind.as_str(),
                            "evaluation" | "architecture-decision" | "design-decision" | "research"
                        )
                    })
                });
                if task.locate {
                    if !loaded {
                        for path in &code_paths {
                            code.extend(task::code_passages(path, &read_blob(commit, path, true)?));
                        }
                        loaded = true;
                    }
                    evidence.add_code(task.code(&code));
                }
            }
            let mut expanded = false;
            for (_, p) in ranked {
                if let Some(id) = ids_by_path.get(p.path.as_str()) {
                    if !expanded {
                        evidence.expand(&records, id);
                        expanded = true;
                    }
                } else {
                    evidence.document(p);
                }
                if structured {
                    break;
                }
            }
            if unified {
                evidence.label_sources();
            }
            emit(evidence.response(repo, commit, original));
            continue;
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
            if hits.len() == MAX_HITS {
                break;
            }
        }
        emit(
            json!({"repository":repo, "commit":commit, "question":question,
            "source_bytes":BUDGET-remaining,"hits":hits}),
        );
    }
    Ok(())
}

#[test]
fn unclosed_front_matter_cannot_supply_metadata() {
    let source = "---\nid: DSG-555\nstatus: accepted\n# Body\n";
    let (_, metadata) = passages::split("note.md", source);
    assert_eq!(header(metadata, "id: "), None);
    assert_eq!(header(metadata, "status: "), None);
    let (_, metadata) = passages::split("note.md", "---\nid: DSG-001\n---\nstatus: accepted\n");
    assert_eq!(header(metadata, "id: "), Some("DSG-001"));
    assert_eq!(header(metadata, "status: "), None);
}
