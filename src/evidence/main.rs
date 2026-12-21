mod clippy;
mod record;

use clap::{ArgMatches, Command, arg};
use prost::Message;
use record::{Anchor, Diagnostic, Finding, Links};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde_json::json;
use std::{path::Path, time::SystemTime};
use undercar::{BUDGET, Result, git, valid_commit};
use uuid::Uuid;

fn field<'a>(args: &'a ArgMatches, key: &str) -> &'a str {
    args.get_one::<String>(key).expect("required option")
}

fn latest(db: &Connection, a: &ArgMatches) -> Result<Option<Finding>> {
    let raw: Option<Vec<u8>> = db
        .query_row(
            "SELECT record FROM findings WHERE project=? AND repo=? AND location=? AND pin=?
         ORDER BY revision DESC LIMIT 1",
            params![
                field(a, "project"),
                field(a, "repo"),
                field(a, "at"),
                field(a, "commit")
            ],
            |r| r.get(0),
        )
        .optional()?;
    let Some(raw) = raw else { return Ok(None) };
    let f = Finding::decode(raw.as_slice())?;
    if f.project != field(a, "project")
        || f.repo != field(a, "repo")
        || f.commit != field(a, "commit")
        || f.links.references.location != field(a, "at")
        || f.diagnostic.rule != clippy::RULE
        || f.revision == 0
    {
        return Err("record disagrees with lookup key".into());
    }
    Ok(Some(f))
}

fn context(a: &ArgMatches) -> Result<serde_json::Value> {
    let db = Connection::open_with_flags(field(a, "db"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    if let Some(f) = latest(&db, a)? {
        let test = clippy::test_anchor(&f.commit, &f.links.tested_by.location)?;
        let (path, line) = clippy::location(&f.links.references.location)?;
        undercar::read_blob(&f.commit, path, true)?
            .lines()
            .nth(line - 1)
            .ok_or("missing source")?;
        return package(&f, &test);
    }
    let stale: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM findings WHERE project=? AND repo=? AND location=?)",
        params![field(a, "project"), field(a, "repo"), field(a, "at")],
        |r| r.get(0),
    )?;
    Ok(
        json!({"status":if stale {"stale"} else {"insufficient_evidence"},"uncertainty":"No verified diagnostic at this pin."}),
    )
}

fn package(f: &Finding, test: &str) -> Result<serde_json::Value> {
    let mut value = serde_json::to_value(f)?;
    value["links"]["tested_by"]["symbol"] = json!(test);
    value["uncertainty"] = json!(
        "Caller supplied the report, version, component and test association. The warning alone establishes neither a defect nor test coverage."
    );
    Ok(value)
}

fn ingest(a: &ArgMatches) -> Result<serde_json::Value> {
    let component = field(a, "component");
    let version = field(a, "clippy");
    if component.split('-').count() != 3
        || !component
            .split('-')
            .all(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit()))
        || version.split('.').count() != 3
        || !version
            .split('.')
            .all(|s| (1..=5).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("expected NN-NN-NN and numeric Clippy version".into());
    }
    let expected = a
        .get_one::<String>("supersede")
        .map(|s| s.parse::<u64>())
        .transpose()?;
    let test = clippy::test_anchor(field(a, "commit"), field(a, "test"))?;
    clippy::verify(field(a, "commit"), field(a, "at"), std::io::stdin().lock())?;
    let mut db = Connection::open_with_flags(
        field(a, "db"),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
    )?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS findings(
        project TEXT, repo TEXT, location TEXT, pin TEXT, revision INTEGER, record BLOB NOT NULL,
        PRIMARY KEY(project,repo,location,pin,revision)) WITHOUT ROWID",
    )?;
    let previous = latest(&tx, a)?;
    if expected.is_some() && expected != previous.as_ref().map(|p| p.revision) {
        return Err("revision conflict".into());
    }
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)?
        .as_secs();
    let diagnostic = Diagnostic {
        rule: clippy::RULE.into(),
        tool_version: version.into(),
        producer: concat!("undercar-evidence/", env!("CARGO_PKG_VERSION")).into(),
    };
    let mut f = if let Some(mut p) = previous {
        if p.links.tested_by.location == field(a, "test")
            && p.links.belongs_to.location == component
            && p.diagnostic.tool_version == version
        {
            return package(&p, &test);
        }
        if expected.is_none() {
            return Err("review changes and supply --supersede REV".into());
        }
        if p.links.belongs_to.location != component {
            p.links.belongs_to = Anchor::new(component, "declared");
            let (_, seq) = p.ata.rsplit_once('-').ok_or("invalid ATA")?;
            p.ata = format!("{}-{component}-232-{seq}", p.project);
        }
        if p.links.tested_by.location != field(a, "test") {
            p.links.tested_by = Anchor::new(field(a, "test"), "declared, test location checked");
        }
        p.supersedes = expected;
        p.revision += 1;
        p
    } else {
        let seq: i64 = tx.query_row(
            "SELECT count(*)+1 FROM findings WHERE project=? AND revision=1",
            [field(a, "project")],
            |r| r.get(0),
        )?;
        if seq > 999 {
            return Err("pilot sequence exhausted".into());
        }
        Finding {
            id: Uuid::now_v7().to_string(),
            ata: format!("{}-{component}-232-{seq:03}", field(a, "project")),
            revision: 1,
            project: field(a, "project").into(),
            repo: field(a, "repo").into(),
            commit: field(a, "commit").into(),
            created_unix: now,
            status: "source_line_verified".into(),
            links: Links {
                references: Anchor::new(field(a, "at"), "primary diagnostic span"),
                belongs_to: Anchor::new(component, "declared"),
                tested_by: Anchor::new(field(a, "test"), "declared, test location checked"),
            },
            ..Default::default()
        }
    };
    f.diagnostic = diagnostic;
    f.verified_unix = now;
    let output = package(&f, &test)?;
    tx.execute(
        "INSERT INTO findings VALUES (?,?,?,?,?,?)",
        params![
            f.project,
            f.repo,
            f.links.references.location,
            f.commit,
            i64::try_from(f.revision)?,
            f.encode_to_vec()
        ],
    )?;
    tx.commit()?;
    Ok(output)
}

fn main() -> Result<()> {
    let shared = |cmd: Command| {
        cmd.args(
            [
                arg!(--db <FILE> "External SQLite file"),
                arg!(--project <CODE> "Two uppercase letters"),
                arg!(--repo <NAME> "Repository label"),
                arg!(--commit <SHA> "Full Git pin"),
                arg!(--at <LOCATION> "Rust file:line"),
            ]
            .map(|arg| arg.required(true)),
        )
    };
    let cmd = Command::new("undercar-evidence")
        .subcommand_required(true)
        .subcommand(
            shared(
                Command::new("ingest")
                    .about("Read Cargo JSON with one selected clippy::unwrap_used warning"),
            )
            .arg(arg!(--component <CODE> "NN-NN-NN").required(true))
            .arg(arg!(--test <LOCATION> "Related #[test] function file:line").required(true))
            .arg(arg!(--clippy <VERSION> "Clippy version").required(true))
            .arg(arg!(--supersede <REV> "Correct this exact revision")),
        )
        .subcommand(shared(
            Command::new("context").about("Read the current finding at a pinned location"),
        ))
        .get_matches();
    let (mode, a) = cmd.subcommand().unwrap();
    clippy::location(field(a, "at"))?;
    let db = Path::new(field(a, "db"));
    let root = git(&["rev-parse", "--show-toplevel"])?;
    if !db.is_absolute()
        || db.file_name().is_none()
        || db.is_symlink()
        || db
            .parent()
            .ok_or("missing directory")?
            .canonicalize()?
            .starts_with(root.trim_end_matches('\n'))
    {
        return Err("use an absolute database path outside the repository".into());
    }
    if field(a, "project").len() != 2
        || !field(a, "project").bytes().all(|c| c.is_ascii_uppercase())
        || field(a, "repo").is_empty()
        || field(a, "repo").len() > 128
        || !field(a, "repo")
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_./".contains(&c))
        || !valid_commit(field(a, "commit"))
        || field(a, "commit").bytes().any(|c| c.is_ascii_uppercase())
    {
        return Err("invalid project, repository or lowercase commit".into());
    }
    let value = if mode == "ingest" {
        ingest(a)?
    } else {
        context(a)?
    };
    let output = serde_json::to_string(&value)?;
    if output.len() >= BUDGET {
        return Err("context exceeds byte budget".into());
    }
    println!("{output}");
    Ok(())
}
